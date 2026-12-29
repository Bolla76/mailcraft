// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! Snooze in the window (#949): the ribbon's and the right-click menu's choices, the date and time
//! dialog, Return Now, the mark in the list and the Snoozed folder's Returns column.
use egui::{Key, PointerButton};
use egui_kittest::kittest::Queryable;
use mailcraft_engine::columns::Column;
use mailcraft_model::{Id, Snooze};
use serde_json::json;

use crate::people_view::testing::{self, Window};

/// The mail window on the sample mailbox, with its first Inbox message selected.
fn window() -> (Window, Id) {
    let mut w = testing::window("view.mail");
    w.state_mut().execute("ui.dismissReminder", json!({"all": true})).unwrap();
    w.state_mut().execute("view.readingPane", json!({"value": "off"})).unwrap();
    w.run_steps(3);
    let id = w.state_mut().session.rows().first().unwrap().id;
    w.state_mut().execute("mail.select", json!({"id": id})).unwrap();
    w.run_steps(3);
    (w, id)
}

fn snooze_of(w: &Window, id: Id) -> Option<Snooze> {
    w.state().session.mailbox.message(id).and_then(|m| m.snooze)
}

fn snoozed_folder(w: &Window, id: Id) -> Id {
    let mb = &w.state().session.mailbox;
    mb.snoozed_folder(mb.message(id).unwrap().account).unwrap()
}

#[test]
fn the_ribbon_menu_snoozes_until_the_time_it_shows() {
    let (mut w, id) = window();
    let want = mailcraft_engine::cmd::snooze::choices(&w.state().session)[1].1;
    w.get_by_label("Snooze").click();
    w.run_steps(3);
    let time = super::when(w.state(), want);
    w.get_by_label(&format!("Tomorrow, {time}")).click();
    w.run_steps(3);
    assert_eq!(snooze_of(&w, id).map(|z| z.until), Some(want));
}

#[test]
fn the_right_click_menu_has_snooze_and_return_now() {
    let (mut w, id) = window();
    w.state_mut().run("mail.snooze", json!({"ids": [id], "until": testing::now() + 3600})).unwrap();
    let folder = snoozed_folder(&w, id);
    w.state_mut().run("folder.select", json!({"id": folder})).unwrap();
    w.run_steps(3);
    let row = w.state().hit.rect("message", id).unwrap().center();
    testing::click(&mut w, row, PointerButton::Secondary, 1);
    w.run_steps(2);
    // (A menu item's name has its shortcut after it, here none.)
    w.get_by_label_contains("Return Now").click();
    w.run_steps(3);
    assert!(snooze_of(&w, id).is_some_and(|z| !z.waiting()));
}

#[test]
fn a_command_without_a_time_asks_for_one() {
    let (mut w, id) = window();
    w.state_mut().run("mail.snooze", json!({})).unwrap();
    w.run_steps(3);
    assert_eq!(w.state().dialog.as_ref().map(|d| d.name()), Some("snooze"));
    testing::key(&mut w, Key::Enter);
    w.run_steps(3);
    assert!(w.state().dialog.is_none());
    let until = snooze_of(&w, id).unwrap().until;
    assert!(until > testing::now(), "tomorrow, at the start of working hours");
}

#[test]
fn a_time_from_now_is_counted_from_now() {
    let (mut w, id) = window();
    w.state_mut().run("ui.dialog", json!({"name": "snooze"})).unwrap();
    w.run_steps(3);
    w.get_by_label("After a time from now").click();
    w.run_steps(3);
    testing::key(&mut w, Key::Enter);
    w.run_steps(3);
    assert_eq!(snooze_of(&w, id).map(|z| z.until), Some(testing::now() + 86_400));
}

#[test]
fn a_snoozed_message_says_when_it_returns_and_the_folder_has_a_returns_column() {
    let (mut w, id) = window();
    w.state_mut().run("mail.snooze", json!({"ids": [id], "until": testing::now() + 3600})).unwrap();
    let folder = snoozed_folder(&w, id);
    // (Few columns, so that they fit with Returns added: where they don't, the rows say it.)
    let few = json!([{"column": "from", "width": 120}, {"column": "subject", "width": 200}, {"column": "date", "width": 120}]);
    w.state_mut().run("view.columns", json!({"enabled": true, "items": few})).unwrap();
    w.run_steps(3);
    assert!(w.state().hit.rect("columnHeader", Column::Returns as u64).is_none(), "not in the Inbox");
    w.state_mut().run("folder.select", json!({"id": folder})).unwrap();
    w.run_steps(3);
    assert!(w.state().hit.rect("columnHeader", Column::Returns as u64).is_some());
    assert!(w.state().hit.rect("messageColumn", id * 16 + Column::Returns as u64).is_some());
    assert!(!w.state().session.prefs.columns.items.iter().any(|c| c.column == Column::Returns), "not saved");
    // Without columns, the row's preview line says it.
    w.state_mut().run("view.columns", json!({"enabled": false})).unwrap();
    w.run_steps(3);
    assert!(w.state().hit.rect("messageSnoozed", id).is_some());
}
