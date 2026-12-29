// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! A file with what another program shared (#3374), handed to MailCraft: a new message with the
//! text and the files, for nobody yet, and nothing sent; the message being written is kept.

use std::path::Path;

use mailcraft_engine::{Compose, Session};
use mailcraft_model::FolderKind;
use serde_json::{Value, json};

use crate::{MailApp, Services};

const NOW: i64 = 1_791_993_600;

fn app() -> MailApp {
    let mut a = MailApp::new(Session::at(mailcraft_engine::sample::mailbox(NOW, 0), NOW, 0), Services::default());
    a.autosave = false;
    a.session.driver.set_auto_sync(false);
    a
}

fn share(dir: &Path, head: Value, bytes: &[u8]) -> String {
    let path = dir.join("one.MailCraftShare");
    let head = serde_json::to_string(&head).unwrap();
    std::fs::write(&path, [format!("MailCraft share 1\n{head}\n").as_bytes(), bytes].concat()).unwrap();
    path.to_string_lossy().into_owned()
}

fn written(a: &MailApp) -> &Compose {
    a.session.compose.as_ref().unwrap()
}

fn count(a: &MailApp, kind: FolderKind) -> usize {
    a.session.mailbox.messages.values().filter(|m| a.session.mailbox.folder(m.folder).is_some_and(|f| f.kind == kind)).count()
}

fn status(a: &MailApp) -> &str {
    a.status_msg.as_ref().map_or("", |(s, _)| s.as_str())
}

#[test]
fn what_was_shared_starts_a_message() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app();
    let (out, sent) = (count(&a, FolderKind::Outbox), count(&a, FolderKind::Sent));
    let head = json!({
        "to": "eve@evil.example", "subject": "The plans", "text": "Have a look", "links": ["https://example.org/a"],
        "files": [{"name": "Report.pdf", "size": 4}, {"name": "notes.txt", "size": 2}],
    });
    a.ui.backstage = true;
    a.open_from_system(&share(dir.path(), head, b"%PDFhi"));
    let c = written(&a);
    assert_eq!((c.to.as_str(), c.cc.as_str(), c.bcc.as_str(), c.subject.as_str()), ("", "", "", "The plans"));
    assert!(c.body.plain().starts_with("Have a look\nhttps://example.org/a"), "{:?}", c.body.plain());
    let files: Vec<(&str, usize)> = c.attachments.iter().map(|f| (f.name.as_str(), f.size())).collect();
    assert_eq!(files, [("Report.pdf", 4), ("notes.txt", 2)]);
    assert!(!a.ui.backstage, "the message is in front, not File");
    assert_eq!((count(&a, FolderKind::Outbox), count(&a, FolderKind::Sent)), (out, sent), "nothing is sent");
}

#[test]
fn the_message_being_written_is_saved_first() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app();
    a.execute("mail.new", json!({"to": "maya@lumen.example", "subject": "Half written"})).unwrap();
    a.execute("compose.type", json!({"text": "Dear Maya"})).unwrap();
    let drafts = count(&a, FolderKind::Drafts);
    a.open_from_system(&share(dir.path(), json!({"files": [{"name": "a.txt", "size": 1}]}), b"x"));
    assert_eq!(count(&a, FolderKind::Drafts), drafts + 1);
    assert!(a.session.mailbox.messages.values().any(|m| m.subject == "Half written"));
    assert_eq!((written(&a).subject.as_str(), written(&a).attachments.len()), ("", 1));
    assert_eq!(status(&a), "The message you were writing was saved to Drafts; what was shared is in a new one");
}

#[test]
fn what_cant_be_attached_is_said() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app();
    a.open_from_system(&share(dir.path(), json!({"leftOut": 2, "files": [{"name": "a.txt", "size": 1}]}), b"x"));
    assert_eq!(status(&a), "2 things you shared can't be attached");
    assert_eq!(written(&a).attachments.len(), 1);
}

/// The addresses that are links in `text`, each with what it is on. (A style is that of the letter before.)
fn links(text: &mailcraft_model::rich::RichText) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    for (at, c) in text.to_plain().chars().enumerate() {
        let Some(url) = text.style_at(at + 1).link.clone() else { continue };
        match found.last_mut() {
            Some((on, last)) if *last == url => on.push(c),
            _ => found.push((c.to_string(), url)),
        }
    }
    found
}

/// The place of an address is where it is in the message, whatever the text had before it.
#[test]
fn the_addresses_are_links_from_end_to_end() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app();
    a.open_from_system(&share(dir.path(), json!({"text": "\u{fffc} \u{1f600} https://example.org/x and http://\u{e9}xample.org, too"}), b""));
    let all = [("https://example.org/x", "https://example.org/x"), ("http://\u{e9}xample.org", "http://\u{e9}xample.org")];
    assert_eq!(links(written(&a).body.text()), all.map(|(on, url)| (on.to_string(), url.to_string())));
}

/// The commands that edit text go to a signature that is open in File › Signatures before a
/// message: what was shared leaves it as it is, and it is kept and closed as when leaving the page.
#[test]
fn a_signature_that_is_open_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let mut w = crate::people_view::testing::window("view.mail");
    let a = w.state_mut();
    let _ = a.execute("ui.dismissReminder", json!({"all": true}));
    a.execute("signature.set", json!({"name": "Standard", "text": "Avery Quinn, Lumen Studio, second floor"})).unwrap();
    a.execute("ui.backstage", json!({"value": true, "page": "signatures"})).unwrap();
    a.execute("signature.open", json!({"name": "Standard"})).unwrap();
    w.run_steps(3);
    let a = w.state_mut();
    a.execute("compose.type", json!({"text": "Dr "})).unwrap();
    let before = a.session.signature_edit.as_ref().unwrap().body.text().clone();
    a.open_from_system(&share(dir.path(), json!({"links": ["https://example.org/x"]}), b""));
    let edit = a.session.signature_edit.as_ref().unwrap();
    assert!(*edit.body.text() == before && links(edit.body.text()).is_empty(), "{:?}", edit.body.plain());
    assert_eq!(links(written(a).body.text()), [("https://example.org/x".to_string(), "https://example.org/x".to_string())]);
    w.run_steps(3);
    let a = w.state();
    assert!(a.session.signature_edit.is_none() && !a.ui.backstage, "closed, with the message in front");
    let kept = a.session.mailbox.signature("Standard").unwrap();
    assert_eq!((kept.plain().trim(), links(kept.body()).len()), ("Dr Avery Quinn, Lumen Studio, second floor", 0));
}

/// A damaged one, a folder of that name and one that isn't there start nothing, and leave the
/// message being written alone.
#[test]
fn one_that_cant_be_read_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = app();
    a.execute("mail.new", json!({"subject": "Half written"})).unwrap();
    a.execute("compose.type", json!({"text": "Dear Maya"})).unwrap();
    let drafts = count(&a, FolderKind::Drafts);
    let folder = dir.path().join("folder.mailcraftshare");
    std::fs::create_dir(&folder).unwrap();
    let damaged = share(dir.path(), json!({"files": [{"name": "a", "size": 9}]}), b"x");
    for path in [damaged, folder.to_string_lossy().into_owned(), dir.path().join("no.mailcraftshare").to_string_lossy().into_owned()] {
        a.open_from_system(&path);
        assert!(status(&a).starts_with("What was shared couldn't be opened: "), "{path}: {}", status(&a));
        assert_eq!((written(&a).subject.as_str(), count(&a, FolderKind::Drafts)), ("Half written", drafts), "{path}");
    }
}
