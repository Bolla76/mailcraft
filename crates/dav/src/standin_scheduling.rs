// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! The stand-in as a server that schedules (RFC 6638): it says so, takes nothing from an attendee
//! but the attendee's own answer, and counts the answers it would send to organizers.

use super::{DAV_HEADER, StandIn, State, error_body};
use crate::http::HttpResponse;

/// An answer the server would have sent to a meeting's organizer (an iTIP `REPLY`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    /// The resource it is about.
    pub name: String,
    /// `ACCEPTED`, `TENTATIVE` or `DECLINED`.
    pub partstat: String,
    /// The day of a series it is for (`RECURRENCE-ID`), or none.
    pub day: Option<String>,
}

impl StandIn {
    /// Says `calendar-auto-schedule` in its `DAV` header from now on, and acts on it; or not.
    pub fn set_scheduling(&self, on: bool) {
        self.lock().scheduling = on;
    }
    /// The mail addresses it schedules for (its `calendar-user-address-set`): the user name at first.
    pub fn set_addresses(&self, addresses: &[&str]) {
        self.lock().addresses = addresses.iter().map(|a| (*a).to_owned()).collect();
    }
    /// The calendar `name` belongs to a colleague from now on, who shares it with the user.
    pub fn set_colleagues(&self, name: &str) {
        self.lock().colleagues.push(name.to_owned());
    }
    /// What it writes on the `ORGANIZER` of a meeting once an answer went (`SCHEDULE-STATUS`, RFC 6638
    /// section 7.3): `5.1`, say, when it couldn't be delivered.
    pub fn set_schedule_status(&self, status: Option<&str>) {
        self.lock().schedule_status = status.map(str::to_owned);
    }
    /// The answers it would have sent, in order.
    pub fn replies(&self) -> Vec<Reply> {
        self.lock().replies.clone()
    }
}

/// The `DAV` header of an `OPTIONS` answer.
pub(super) fn classes(s: &State) -> String {
    if s.scheduling { format!("{DAV_HEADER}, calendar-schedule, calendar-auto-schedule") } else { DAV_HEADER.into() }
}

/// The principal of the colleague, and the address the server schedules for there.
const COLLEAGUE: &str = "/dav/principals/cy/";
const COLLEAGUES_ADDRESS: &str = "cy@example.org";

/// Whose the calendar `name` is, when it isn't the user's.
pub(super) fn owner(s: &State, name: &str) -> Option<String> {
    s.colleagues.iter().any(|c| c == name).then(|| COLLEAGUE.to_owned())
}

/// A `calendar-user-address-set`: the principal's own address first, as servers have it.
pub(super) fn address_set(s: &State) -> String {
    let mailto = s.addresses.iter().map(|a| format!("<d:href>mailto:{}</d:href>", super::escape(a)));
    std::iter::once("<d:href>/dav/principals/owner/</d:href>".to_owned()).chain(mailto).collect()
}

/// The answer to a `PROPFIND` of the colleague's principal; `None` for any other address.
pub(super) fn colleague(s: &State, path: &str) -> Option<HttpResponse> {
    (s.scheduling && path.trim_end_matches('/') == COLLEAGUE.trim_end_matches('/')).then(|| {
        let set = format!("<c:calendar-user-address-set><d:href>mailto:{COLLEAGUES_ADDRESS}</d:href></c:calendar-user-address-set>");
        let found = format!("<d:propstat><d:prop>{set}</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat>");
        super::multistatus(&format!("<d:response><d:href>{COLLEAGUE}</d:href>{found}</d:response>"), "")
    })
}

/// The document's lines without folds, each with how many events began before it.
fn lines(doc: &str) -> Vec<(usize, String)> {
    let mut event = 0;
    let flat = doc.replace("\r\n ", "").replace("\r\n\t", "");
    flat.split("\r\n")
        .map(|line| {
            event += usize::from(line == "BEGIN:VEVENT");
            (event, line.to_string())
        })
        .collect()
}

/// A line's answer, and the line without it.
fn partstat(line: &str) -> (String, String) {
    let Some((head, tail)) = line.split_once(";PARTSTAT=") else { return (String::new(), line.into()) };
    let end = tail.find([';', ':']).unwrap_or(tail.len());
    let (stat, rest) = (tail.get(..end).unwrap_or(""), tail.get(end..).unwrap_or(""));
    (stat.into(), format!("{head}{rest}"))
}

/// What a `PUT` over a meeting somebody else organizes comes to: `None` goes on, with the answers
/// it makes the server send noted (none when nobody invited is the calendar's owner: it is then a
/// document like any other, section 3.1); a change of anything but the owner's own answer is refused
/// (`allowed-attendee-scheduling-object-change`, RFC 6638 section 3.2.4.4).
pub(super) fn put(s: &mut State, index: usize, name: &str, data: &mut String) -> Option<HttpResponse> {
    if !s.scheduling {
        return None;
    }
    let old = s.colls.get(index)?.members.get(name)?.body.clone();
    let theirs = s.colls.get(index).is_some_and(|c| s.colleagues.contains(&c.name));
    let addresses = if theirs { vec![COLLEAGUES_ADDRESS.to_owned()] } else { s.addresses.clone() };
    let owners = |line: &str| {
        let line = line.to_ascii_lowercase();
        let is = |who: &String| {
            let who = who.to_ascii_lowercase();
            line.ends_with(&format!("mailto:{who}")) || line.contains(&format!(";email={who};")) || line.contains(&format!(";email={who}:"))
        };
        addresses.iter().any(is)
    };
    let (before, after) = (lines(&old), lines(data.as_str()));
    if !before.iter().any(|(_, l)| l.starts_with("ORGANIZER") && !owners(l)) {
        return None;
    }
    if !before.iter().any(|(_, l)| l.starts_with("ATTENDEE") && owners(l)) {
        return None;
    }
    let mut replies = Vec::new();
    for ((event, was), (_, is)) in before.iter().zip(&after) {
        if was == is {
            continue;
        }
        let ((_, was), (stat, rest)) = (partstat(was), partstat(is));
        if !was.starts_with("ATTENDEE") || !owners(&was) || was != rest {
            return Some(error_body(403, "c:allowed-attendee-scheduling-object-change"));
        }
        let day = after.iter().filter(|(e, _)| e == event).find_map(|(_, l)| l.strip_prefix("RECURRENCE-ID"));
        let day = day.and_then(|l| l.split_once(':')).map(|(_, v)| v.to_string());
        replies.push(Reply { name: name.into(), partstat: stat, day });
    }
    if before.len() != after.len() {
        return Some(error_body(403, "c:allowed-attendee-scheduling-object-change"));
    }
    let by_server = |l: &String| !l.contains("SCHEDULE-AGENT") || l.contains("SCHEDULE-AGENT=SERVER");
    if before.iter().filter(|(_, l)| l.starts_with("ORGANIZER")).all(|(_, l)| by_server(l)) {
        if let Some(status) = s.schedule_status.as_ref().filter(|_| !replies.is_empty()) {
            *data = data.replace("\r\nORGANIZER", &format!("\r\nORGANIZER;SCHEDULE-STATUS=\"{status}\""));
        }
        s.replies.extend(replies);
    }
    None
}
