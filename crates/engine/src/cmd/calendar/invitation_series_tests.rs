// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! #2088: a request for a series says at how many of its times something else is on.

use mailcraft_model::ShowAs;

use super::tests::{mail, run, session};
use super::*;

#[test]
fn a_series_says_how_many_of_its_times_are_taken() {
    let (mut s, account) = session();
    // (The sample's own calendar has something on the first day.)
    s.mailbox.events.clear();
    let new = |s: &mut Session, title: &str, start: &str, end: &str| {
        run(s, "calendar.new", json!({"title": title, "start": start, "end": end}))["id"].as_u64().unwrap()
    };
    // Four Thursdays from the 15th, two to three.
    let request = mail(&mut s, account, "REQUEST", "uid-1", "RRULE:FREQ=WEEKLY;COUNT=4\r\n");
    let series = |s: &mut Session| run(s, "calendar.invitation", json!({"message": request}))["series"].clone();
    assert_eq!(series(&mut s), json!({"times": 4, "taken": 0}));
    // Two things at one of its times are one time; what is only beside it, or free, takes none.
    new(&mut s, "Dentist", "2026-10-22T14:30", "2026-10-22T14:45");
    new(&mut s, "Call", "2026-10-22T14:00", "2026-10-22T14:30");
    new(&mut s, "Lunch", "2026-10-29T15:00", "2026-10-29T16:00");
    let free = new(&mut s, "Fair", "2026-10-29T14:00", "2026-10-29T15:00");
    s.mailbox.event_mut(free).unwrap().show_as = ShowAs::Free;
    assert_eq!(series(&mut s), json!({"times": 4, "taken": 1}));
    // One that began before today is still on.
    let trip = new(&mut s, "Trip", "2026-10-13T09:00", "2026-10-15T18:00");
    assert_eq!(series(&mut s), json!({"times": 4, "taken": 2}));
    run(&mut s, "calendar.delete", json!({"id": trip}));
    new(&mut s, "Trip", "2026-11-04T09:00", "2026-11-05T18:00");
    assert_eq!(series(&mut s), json!({"times": 4, "taken": 2}));
    // Another meeting whose own UID has a `#` in it is no occurrence of the series.
    let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:uid-1#dentist\r\nSUMMARY:Dentist\r\n\
               DTSTART:20261029T140000Z\r\nDTEND:20261029T150000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let other = mailcraft_ical::parse(ics, &|_| 0).events.remove(0);
    let calendar = s.mailbox.event(free).unwrap().calendar;
    let other = s.mailbox.add_event(Event { calendar, ..other }).unwrap();
    assert_eq!(series(&mut s), json!({"times": 4, "taken": 3}));
    run(&mut s, "calendar.delete", json!({"id": other}));
    // On the calendar it is not in its own way.
    run(&mut s, "calendar.respond", json!({"message": request, "response": "accept"}));
    assert_eq!(series(&mut s), json!({"times": 4, "taken": 2}));
    // One of its days moved by the organizer, onto another of its days, is an event of its own
    // here, and still the meeting itself.
    let moved = "RECURRENCE-ID:20261029T140000Z\r\nDTSTART:20261015T143000Z\r\nDTEND:20261015T153000Z\r\n";
    let update = mail(&mut s, account, "REQUEST", "uid-1", moved);
    run(&mut s, "calendar.respond", json!({"message": update, "response": "accept"}));
    assert!(s.mailbox.events.iter().any(|(_, e)| e.uid.starts_with("uid-1#")), "a day of its own");
    assert_eq!(series(&mut s), json!({"times": 3, "taken": 2}));
    // Called off, it has none to look at; neither has a single meeting.
    let off = mail(&mut s, account, "CANCEL", "uid-1", "RRULE:FREQ=WEEKLY;COUNT=4\r\n");
    assert_eq!(run(&mut s, "calendar.invitation", json!({"message": off}))["series"], Value::Null);
    let single = mail(&mut s, account, "REQUEST", "uid-2", "");
    assert_eq!(run(&mut s, "calendar.invitation", json!({"message": single}))["series"], Value::Null);
}

/// A day answered on its own, the series not on the calendar: moved, its first time is none of the
/// series' any more; at its own time it is one still.
#[test]
fn a_day_moved_without_its_series_leaves_its_time() {
    for (starts, said) in [("20261030T140000Z", json!({"times": 3, "taken": 0})), ("20261029T140000Z", json!({"times": 4, "taken": 1}))] {
        let (mut s, account) = session();
        s.mailbox.events.clear();
        let ends = starts.replace("T14", "T15");
        let day = mail(&mut s, account, "REQUEST", "uid-1", &format!("RECURRENCE-ID:20261029T140000Z\r\nDTSTART:{starts}\r\nDTEND:{ends}\r\n"));
        run(&mut s, "calendar.respond", json!({"message": day, "response": "accept"}));
        assert!(s.mailbox.events.len() == 1 && s.mailbox.events.values().all(|e| e.uid.starts_with("uid-1#")), "the day alone");
        run(&mut s, "calendar.new", json!({"title": "Dentist", "start": "2026-10-29T14:00", "end": "2026-10-29T15:00"}));
        let request = mail(&mut s, account, "REQUEST", "uid-1", "RRULE:FREQ=WEEKLY;COUNT=4\r\n");
        assert_eq!(run(&mut s, "calendar.invitation", json!({"message": request}))["series"], said, "{starts}");
        // A calendar that isn't shown keeps nobody busy, but the day moved in it is moved still.
        s.mailbox.calendars.iter_mut().for_each(|c| c.visible = false);
        let hidden = run(&mut s, "calendar.invitation", json!({"message": request}))["series"].clone();
        assert_eq!(hidden, json!({"times": said["times"], "taken": 0}), "{starts}");
    }
}

/// A day answered on its own at its own time, its `RECURRENCE-ID` by a clock that shows the next
/// day then, is the day the series has at that instant.
#[test]
fn a_day_named_by_another_zones_clock_is_the_day_of_that_instant() {
    let (mut s, account) = session();
    s.mailbox.events.clear();
    let times = "DTSTART:20261015T230000Z\r\nDTEND:20261016T000000Z\r\n";
    let day = mail(&mut s, account, "REQUEST", "uid-1", &format!("RECURRENCE-ID;TZID=Asia/Tokyo:20261016T080000\r\n{times}"));
    run(&mut s, "calendar.respond", json!({"message": day, "response": "accept"}));
    assert!(s.mailbox.events.values().any(|e| e.uid == "uid-1#20261016T080000" && e.origin.original.is_some()), "the day alone");
    run(&mut s, "calendar.new", json!({"title": "Call", "start": "2026-10-16T23:30", "end": "2026-10-16T23:45"}));
    let request = mail(&mut s, account, "REQUEST", "uid-1", &format!("{times}RRULE:FREQ=DAILY;COUNT=4\r\n"));
    assert_eq!(run(&mut s, "calendar.invitation", json!({"message": request}))["series"], json!({"times": 4, "taken": 1}));
}

/// Twelve months are up to the same day and time a year on, and a time that begins in them counts
/// to its end.
#[test]
fn a_series_is_looked_at_for_twelve_months() {
    let (mut s, account) = session();
    s.mailbox.events.clear();
    let now = s.local_now();
    let (first, end) = (now.date.add_days(1), now.date.add_months(12));
    let day = |date: Date| date.iso().replace('-', "");
    let mut series = |start: &str, until: Date, uid: &str, taking: Option<(&str, &str)>| {
        let more = format!(
            "DTSTART:{}T{start}00Z\r\nDTEND:{}T020000Z\r\nRRULE:FREQ=DAILY;UNTIL={}T235959Z\r\n",
            day(first),
            day(first.add_days(1)),
            day(until)
        );
        if let Some((from, to)) = taking {
            let on = end.add_days(1).iso();
            run(&mut s, "calendar.new", json!({"title": "Night train", "start": format!("{on}T{from}"), "end": format!("{on}T{to}")}));
        }
        let request = mail(&mut s, account, "REQUEST", uid, &more);
        run(&mut s, "calendar.invitation", json!({"message": request}))["series"].clone()
    };
    let days = first.days_until(end) + 1;
    // An hour before the clock now, the last day still has one; an hour after it, no more.
    let at = |hours: i64| now.add_minutes(hours * 60).time_short(false).replace(':', "");
    assert_eq!(series(&at(-1), end.add_days(9), "uid-1", None), json!({"times": days, "taken": 0}));
    assert_eq!(series(&at(1), end.add_days(9), "uid-2", None), json!({"times": days - 1, "taken": 0}));
    // After midnight, on the day after the twelve months.
    assert_eq!(series(&at(-1), end.add_days(9), "uid-3", Some(("00:30", "01:00"))), json!({"times": days, "taken": 1}));
}

/// A day moved in a calendar that isn't shown takes nothing out of the count, like the rest of
/// what that calendar holds.
#[test]
fn a_moved_day_in_a_hidden_calendar_takes_no_time_out() {
    let (mut s, account) = session();
    s.mailbox.events.clear();
    let moved = "RECURRENCE-ID:20261029T140000Z\r\nDTSTART:20261030T140000Z\r\nDTEND:20261030T150000Z\r\n";
    let day = mail(&mut s, account, "REQUEST", "uid-1", moved);
    run(&mut s, "calendar.respond", json!({"message": day, "response": "accept"}));
    let calendar = s.mailbox.events.values().next().unwrap().calendar;
    let request = mail(&mut s, account, "REQUEST", "uid-1", "RRULE:FREQ=WEEKLY;COUNT=4\r\n");
    let times = |s: &mut Session| run(s, "calendar.invitation", json!({"message": request}))["series"]["times"].clone();
    assert_eq!(times(&mut s), 3);
    run(&mut s, "calendar.showCalendar", json!({"id": calendar, "value": false}));
    assert_eq!(times(&mut s), 4);
}

/// A day named by another zone's clock is told by its instant: at its own time it is one of the
/// series' still, and moved it isn't, also where that zone has another date by then.
#[test]
fn a_day_named_in_another_zone_is_compared_by_its_instant() {
    for (named, starts, times) in [
        ("Europe/Berlin:20261029T150000", "20261029T140000Z", 4),
        ("Pacific/Auckland:20261030T030000", "20261030T140000Z", 3),
        ("Europe/Berlin:20261029T150000", "20261030T140000Z", 3),
    ] {
        let (mut s, account) = session();
        s.mailbox.events.clear();
        let ends = starts.replace("T14", "T15");
        let one = format!("RECURRENCE-ID;TZID={named}\r\nDTSTART:{starts}\r\nDTEND:{ends}\r\n");
        let day = mail(&mut s, account, "REQUEST", "uid-1", &one);
        run(&mut s, "calendar.respond", json!({"message": day, "response": "accept"}));
        let request = mail(&mut s, account, "REQUEST", "uid-1", "RRULE:FREQ=WEEKLY;COUNT=4\r\n");
        let said = run(&mut s, "calendar.invitation", json!({"message": request}))["series"]["times"].clone();
        assert_eq!(said, times, "{named} {starts}");
    }
}

/// A day answered at its own time, and the series then sent at another hour: the day hasn't been
/// moved, and the series still has that time.
#[test]
fn a_series_sent_again_at_another_hour_keeps_the_day_answered_alone() {
    let (mut s, account) = session();
    s.mailbox.events.clear();
    let day = "RECURRENCE-ID:20261029T140000Z\r\nDTSTART:20261029T140000Z\r\nDTEND:20261029T150000Z\r\n";
    let day = mail(&mut s, account, "REQUEST", "uid-1", day);
    run(&mut s, "calendar.respond", json!({"message": day, "response": "accept"}));
    let later = "DTSTART:20261015T160000Z\r\nDTEND:20261015T170000Z\r\nRRULE:FREQ=WEEKLY;COUNT=4\r\n";
    let request = mail(&mut s, account, "REQUEST", "uid-1", later);
    assert_eq!(run(&mut s, "calendar.invitation", json!({"message": request}))["series"]["times"], 4);
}
