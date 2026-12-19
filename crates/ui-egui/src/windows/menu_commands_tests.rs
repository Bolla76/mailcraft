// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! The menu bar's commands for a message in a window of its own run as that window's own buttons
//! do, on its message and not on the main window's selection (#2937).

use egui_kittest::Harness;
use mailcraft_engine::Session;
use mailcraft_model::FolderKind;
use serde_json::json;

use super::{actions, viewport_of};
use crate::menubar::{self, Action};
use crate::{MailApp, Services};

const NOW: i64 = 1_791_993_600;

/// The window `which` of the app, its toolbar laid out as a native window lays it out (the
/// headless window has no others), closed when an action asks it to.
fn harness(app: MailApp, which: u64) -> Harness<'static, MailApp> {
    Harness::builder()
        .with_accessibility_check(false)
        .allow_missing_glyphs()
        .with_size(egui::vec2(800.0, 400.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, app: &mut MailApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                let message = app.windows.open.iter().find(|w| w.id == which).and_then(|w| match &w.what {
                    super::What::Message { seen, .. } => Some(seen.clone()),
                    _ => None,
                });
                if let Some(m) = message
                    && actions(app, ui, &m, which, true, true)
                {
                    app.windows.open.retain(|w| w.id != which);
                }
            },
            app,
        )
}

/// Choose `id` from the menu bar while the window `window` has the keyboard.
fn choose(h: &mut Harness<'static, MailApp>, window: u64, id: &'static str) {
    let ctx = egui::Context::default();
    ctx.set_embed_viewports(false);
    let mut input = egui::RawInput::default();
    input.viewports.entry(egui::ViewportId::ROOT).or_default().focused = Some(false);
    input.viewports.entry(viewport_of(window)).or_default().focused = Some(true);
    let mut action = None;
    let app = h.state_mut();
    let _ = ctx.run_logic(&input, |ctx| action = menubar::for_focus(app, ctx, &Action::Command { id, params: "{}" }));
    let action = action.unwrap_or_else(|| panic!("{id} is greyed"));
    assert!(matches!(action, Action::WindowCommand { .. }), "{id}: {action:?}");
    assert!(menubar::enabled(app, &action));
    menubar::run(app, &action, String::new);
    h.run_steps(3);
}

fn start() -> (Harness<'static, MailApp>, u64, u64, u64) {
    let mut app = MailApp::new(Session::at(mailcraft_engine::sample::mailbox(NOW, 0), NOW, 0), Services::default());
    app.autosave = false;
    app.session.driver.set_auto_sync(false);
    let rows: Vec<u64> = app.session.rows().iter().map(|r| r.id).collect();
    let (selected, shown) = (rows[0], rows[1]);
    app.execute("mail.select", json!({"id": selected})).unwrap();
    app.execute("ui.openWindow", json!({"message": shown})).unwrap();
    let window = app.windows.of_message(shown).unwrap();
    let mut h = harness(app, window);
    h.run_steps(3);
    (h, window, selected, shown)
}

#[test]
fn flag_and_reply_act_on_the_message_of_the_window() {
    let (mut h, window, selected, shown) = start();
    let flag = |h: &Harness<'static, MailApp>, id| h.state().session.mailbox.message(id).unwrap().flag;
    let (was_selected, was_shown) = (flag(&h, selected), flag(&h, shown));
    choose(&mut h, window, "mail.toggleFlag");
    assert_eq!((flag(&h, selected), flag(&h, shown) != was_shown), (was_selected, true));
    choose(&mut h, window, "mail.reply");
    assert_eq!(h.state().session.compose.as_ref().and_then(|c| c.source), Some(shown));
    assert_eq!(h.state().session.sel.messages, [selected]);
}

#[test]
fn delete_deletes_the_message_of_the_window_and_closes_it() {
    let (mut h, window, selected, shown) = start();
    choose(&mut h, window, "mail.delete");
    let mailbox = &h.state().session.mailbox;
    assert_eq!(mailbox.message(shown).and_then(|m| mailbox.folder(m.folder)).map(|f| f.kind), Some(FolderKind::Deleted));
    assert!(mailbox.message(selected).is_some_and(|m| mailbox.folder(m.folder).is_some_and(|f| f.kind != FolderKind::Deleted)));
    assert!(!super::is_open(h.state(), window));
    assert_eq!(h.state().session.sel.messages, [selected]);
}

/// The menu bar can hand over more than one choice before the window is drawn again (#3051
/// review): each runs, in the order chosen.
#[test]
fn choices_made_before_the_window_is_drawn_all_run_in_order() {
    let (mut h, window, selected, shown) = start();
    let was_shown = h.state().session.mailbox.message(shown).unwrap().flag;
    let ctx = egui::Context::default();
    ctx.set_embed_viewports(false);
    let mut input = egui::RawInput::default();
    input.viewports.entry(egui::ViewportId::ROOT).or_default().focused = Some(false);
    input.viewports.entry(viewport_of(window)).or_default().focused = Some(true);
    for id in ["mail.toggleFlag", "mail.reply"] {
        let app = h.state_mut();
        let mut action = None;
        let _ = ctx.run_logic(&input, |ctx| action = menubar::for_focus(app, ctx, &Action::Command { id, params: "{}" }));
        menubar::run(app, &action.unwrap(), String::new);
    }
    h.run_steps(4);
    assert_ne!(h.state().session.mailbox.message(shown).unwrap().flag, was_shown);
    assert_eq!(h.state().session.compose.as_ref().and_then(|c| c.source), Some(shown));
    assert_eq!(h.state().session.sel.messages, [selected]);
    assert!(h.state().windows.menu_asked.is_empty());
}

/// Queue the menu bar's `id` for the window without drawing a frame.
fn queue(h: &mut Harness<'static, MailApp>, window: u64, id: &'static str) {
    let ctx = egui::Context::default();
    ctx.set_embed_viewports(false);
    let mut input = egui::RawInput::default();
    input.viewports.entry(egui::ViewportId::ROOT).or_default().focused = Some(false);
    input.viewports.entry(viewport_of(window)).or_default().focused = Some(true);
    let app = h.state_mut();
    let mut action = None;
    let _ = ctx.run_logic(&input, |ctx| action = menubar::for_focus(app, ctx, &Action::Command { id, params: "{}" }));
    menubar::run(app, &action.unwrap(), String::new);
}

/// While a dialog is open (the question before deleting for good) the commands waiting for the
/// window wait, and run once it is answered (#3051 review).
#[test]
fn choices_wait_while_a_dialog_is_open() {
    let (mut h, window, _, shown) = start();
    h.state_mut().execute("mail.delete", json!({"ids": [shown]})).unwrap();
    h.run_steps(3);
    assert!(super::is_open(h.state(), window));
    let flag = |h: &Harness<'static, MailApp>| h.state().session.mailbox.message(shown).unwrap().flag;
    let was = flag(&h);
    queue(&mut h, window, "mail.delete");
    queue(&mut h, window, "mail.toggleFlag");
    h.run_steps(4);
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some("confirm"));
    assert_eq!(flag(&h), was);
    assert_eq!(h.state().windows.menu_asked.len(), 1);
    h.state_mut().dialog = None;
    h.run_steps(4);
    assert_ne!(flag(&h), was);
    assert!(h.state().windows.menu_asked.is_empty());
}

/// A choice waits for a frame where the window's own button or key asked nothing, instead of
/// being lost to it (#3051 review).
#[test]
fn a_key_pressed_in_the_same_frame_does_not_lose_the_choice() {
    let (mut h, window, _, shown) = start();
    let was = h.state().session.mailbox.message(shown).unwrap().flag;
    queue(&mut h, window, "mail.toggleFlag");
    let modifiers = egui::Modifiers::COMMAND;
    for pressed in [true, false] {
        h.event(egui::Event::Key { key: egui::Key::R, physical_key: Some(egui::Key::R), pressed, repeat: false, modifiers });
    }
    h.step();
    assert!(h.state().session.compose.as_ref().is_some_and(|c| c.source == Some(shown)), "Reply's key was lost");
    h.run_steps(4);
    assert_ne!(h.state().session.mailbox.message(shown).unwrap().flag, was, "the choice was lost");
    assert!(h.state().windows.menu_asked.is_empty());
}

/// More choices than the cap are let go of, not run late and not kept forever.
#[test]
fn the_queue_is_bounded_by_what_the_menu_bar_takes_in_a_frame() {
    let (mut h, window, _, _) = start();
    for _ in 0..32 {
        queue(&mut h, window, "mail.toggleFlag");
    }
    assert_eq!(h.state().windows.menu_asked.len(), 32, "the pump takes 32 a frame");
    queue(&mut h, window, "mail.toggleFlag");
    assert_eq!(h.state().windows.menu_asked.len(), 32);
}
