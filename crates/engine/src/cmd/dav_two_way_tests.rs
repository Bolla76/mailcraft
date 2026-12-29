// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! Whether changes go to an account's calendar and contacts servers is the owner's word for that
//! account (#209), and what a server without versions of its events is changed with: nothing.

use mailcraft_model::Id;
use serde_json::json;

use super::dav_sync_tests::{COLLECTION, apply, change, listing, read};
use crate::Session;

const HOME: &str = "https://dav.example.org/cal/ada/";

fn session(agent: bool) -> (Session, Id) {
    let mut s = Session::empty();
    s.switch_dav(None);
    s.clock.offset = Some(0);
    let account = json!({"email": "ada@example.org", "incoming": {"host": "imap.example.org"}, "outgoing": {"host": "smtp.example.org"}});
    let id = s.run("account.add", &account).unwrap()["id"].as_u64().unwrap();
    s.agent = agent.then(Vec::new);
    s.run("account.davSet", &json!({"id": id, "calendarHomes": [HOME]})).unwrap();
    s.agent = None;
    (s, id)
}

fn said(s: &Session, id: Id) -> (Option<bool>, Option<bool>) {
    let d = s.mailbox.account(id).unwrap().dav.as_ref().unwrap();
    (d.send_calendars, d.send_contacts)
}

fn event(title: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTART:20261122T100000Z\r\nDTEND:20261122T110000Z\r\nSUMMARY:{title}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

#[test]
fn a_new_server_of_the_owners_has_them_on_an_agents_and_an_older_one_off() {
    let (s, id) = session(false);
    assert_eq!(said(&s, id), (Some(true), Some(true)));
    assert!(s.sends_calendar_changes(id) && s.sends_contact_changes(id));
    let (s, id) = session(true);
    assert_eq!(said(&s, id), (None, None));
    assert!(!s.sends_calendar_changes(id) && !s.sends_contact_changes(id));
    // As an earlier version's file has it, or one with something else there.
    for file in [json!({"calendar_homes": [HOME]}), json!({"calendar_homes": [HOME], "send_calendars": "yes", "send_contacts": 1})] {
        let d: mailcraft_model::DavServer = serde_json::from_value(file).unwrap();
        assert!(d.sending_unasked());
    }
    // An agent that names another server, in the old one's place or beside it, takes the owner's yes away.
    for homes in [json!(["https://other.example.org/cal/"]), json!([HOME, "https://other.example.org/cal/"])] {
        let (mut s, id) = session(false);
        s.agent = Some(Vec::new());
        s.run("account.davSet", &json!({"id": id, "calendarHomes": homes})).unwrap();
        assert_eq!(said(&s, id), (None, None));
    }
}

#[test]
fn an_agent_turns_nothing_on_without_the_owner_whatever_it_was_allowed() {
    use crate::agent::{Access, Class, classify};
    let (s, id) = session(true);
    for params in [json!({"id": id, "calendars": true}), json!({"id": id, "contacts": true}), json!({"id": id, "calendars": false})] {
        assert!(matches!(classify(&s, "account.davSend", &params), Access::Asked(Class::Accounts)));
        let what = crate::agent::describe(&s, "account.davSend", &params);
        assert!(what.contains("dav.example.org") && what.contains("ada@example.org"), "{what}");
    }
}

#[test]
fn undo_turns_nothing_on_or_off() {
    let (mut s, id) = session(false);
    s.run("account.edit", &json!({"id": id, "name": "Ada's"})).unwrap();
    s.run("account.davSend", &json!({"id": id, "calendars": false, "contacts": false})).unwrap();
    s.run("edit.undo", &json!({})).unwrap();
    assert_eq!(said(&s, id), (Some(false), Some(false)));
    s.run("edit.redo", &json!({})).unwrap();
    assert_eq!(said(&s, id), (Some(false), Some(false)));
}

/// An event whose version the server doesn't name can't be changed safely: refused before the owner
/// types a word, not after.
#[test]
fn an_event_without_a_strong_etag_is_refused_before_it_is_changed() {
    for etag in ["", "W/\"7\""] {
        let (mut s, id) = session(false);
        apply(&mut s, id, Some(listing()), vec![read(vec![change("a.ics", etag, &event("Theirs"))], true, true, "t")]);
        let e = s.mailbox.events.values().find(|e| e.title == "Theirs").unwrap().id;
        for (command, params) in [("calendar.edit", json!({"id": e, "title": "Mine"})), ("calendar.delete", json!({"id": e}))] {
            let why = s.run(command, &params).unwrap_err().to_string();
            assert!(why.contains("which version") && why.contains("on the server"), "{etag}: {why}");
        }
        assert!(s.mailbox.event_changes.is_empty() && s.mailbox.event(e).unwrap().title == "Theirs");
        // One made here goes, and may be changed before it was read back.
        let calendar = s.mailbox.event(e).unwrap().calendar;
        let mine =
            s.run("calendar.new", &json!({"title": "New", "start": "2026-11-23T12:00", "calendar": calendar})).unwrap()["id"].as_u64().unwrap();
        s.run("calendar.edit", &json!({"id": mine, "title": "Newer"})).unwrap();
    }
}

/// What an earlier version let wait on such an event is given up with a copy, not left for ever.
#[test]
fn a_change_that_waits_on_a_weak_etag_ends_with_a_copy() {
    let (mut s, id) = session(false);
    apply(&mut s, id, Some(listing()), vec![read(vec![change("a.ics", "\"7\"", &event("Theirs"))], true, true, "t")]);
    let e = s.mailbox.events.values().find(|e| e.title == "Theirs").unwrap().id;
    let mut base = (**s.mailbox.events.get(&e).unwrap()).clone();
    base.origin.change_key = "W/\"7\"".into();
    *s.mailbox.event_mut(e).unwrap() = mailcraft_model::Event { title: "Mine".into(), ..base.clone() };
    s.mailbox.event_changes.push(mailcraft_model::remote::EventChange {
        account: id,
        kind: mailcraft_model::remote::EventChangeKind::Update,
        event: e,
        remote: format!("{COLLECTION}a.ics"),
        base: Some(Box::new(base)),
        ..Default::default()
    });
    let answer = apply(&mut s, id, None, vec![read(vec![], false, true, "t2")]);
    assert_eq!(answer["kept"], json!(["Theirs"]));
    assert!(answer["copies"][0].is_string(), "{answer}");
    assert!(s.mailbox.event_changes.is_empty());
    assert!(s.mailbox.events.values().any(|e| e.title == "Mine" && e.origin.id.is_empty()));
}

#[test]
fn the_copy_has_room_where_every_calendar_is_a_servers() {
    let (mut s, id) = session(false);
    let dir = std::env::temp_dir().join(format!("mc-dav-room-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    s.path = Some(dir.join("box.mailcraft"));
    apply(&mut s, id, Some(listing()), vec![read(vec![change("a.ics", "\"7\"", &event("Theirs"))], true, true, "t")]);
    s.mailbox.calendars.retain(|c| !c.origin.id.is_empty());
    let e = s.mailbox.events.values().find(|e| e.title == "Theirs").unwrap().id;
    s.run("calendar.edit", &json!({"id": e, "title": "Mine"})).unwrap();
    s.run("account.davOff", &json!({"id": id, "discard": true})).unwrap();
    assert!(s.mailbox.events.values().any(|e| e.title == "Mine" && e.origin.id.is_empty() && s.mailbox.calendar(e.calendar).is_some()));
    let _ = std::fs::remove_dir_all(dir);
}
