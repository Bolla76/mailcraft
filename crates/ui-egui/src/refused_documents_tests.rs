// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! Documents kept beside the mailbox that the computer refused to remove (#2816): said in the
//! Send/Receive problems, once, and the folders of accounts with no server let go of when this
//! window opens a mailbox it holds the lock of. Unix only: the refusals are made with permissions.
#![cfg(unix)]

use mailcraft_engine::Session;
use serde_json::json;

use crate::{MailApp, Services};

const NOW: i64 = 1_791_993_600;

struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("mc-ui-dav-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(entries) = std::fs::read_dir(self.0.join("mailbox.mailcraft.dav")) {
            for e in entries.flatten() {
                let _ = std::fs::set_permissions(e.path(), std::fs::Permissions::from_mode(0o755));
            }
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn app(scratch: &Scratch) -> MailApp {
    let mut a =
        MailApp::new(Session::at(mailcraft_model::Mailbox::with_local_account("Noor Haddad", "noor@example.org"), NOW, 0), Services::default());
    a.autosave = false;
    a.session.path = Some(scratch.0.join("mailbox.mailcraft"));
    a
}

#[test]
fn a_refusal_found_after_the_command_is_shown_once_in_the_send_receive_problems_and_no_box_opens() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("shown");
    let mut a = app(&scratch);
    let file = a.session.path.clone().unwrap();
    let stuck = mailcraft_engine::store::dav_dir(&file).join("5.gone-1-2-3");
    std::fs::create_dir_all(&stuck).unwrap();
    std::fs::write(stuck.join("doc"), "d").unwrap();
    std::fs::set_permissions(&stuck, std::fs::Permissions::from_mode(0o555)).unwrap();
    if std::fs::File::create(stuck.join("probe")).is_ok() {
        eprintln!("SKIPPED: permissions don't bind this user (the superuser)");
        return;
    }
    assert!(!a.has_sync_problems());
    mailcraft_engine::dav_raw::retry_removals(&file, None);
    mailcraft_engine::dav_raw::settle();
    a.note_refused_documents();
    assert!(a.has_sync_problems(), "the status bar's red link is there");
    let lines = a.sync_problem_lines();
    assert!(lines.iter().any(|l| l.contains(&stuck.display().to_string())), "with where they are: {lines:?}");
    assert!(a.dialog.is_none() && a.refused.is_none(), "nothing modal for what was found in the background");
    let shown = lines.len();
    mailcraft_engine::dav_raw::retry_removals(&file, None);
    mailcraft_engine::dav_raw::settle();
    a.note_refused_documents();
    a.note_refused_documents();
    assert_eq!(a.sync_problem_lines().len(), shown, "once, however many frames and openings");
}

#[test]
fn the_window_lets_go_of_the_folders_of_accounts_with_no_server_only_when_it_holds_the_lock_and_the_mailbox_is_whole() {
    let scratch = Scratch::new("held");
    let mut a = app(&scratch);
    let file = a.session.path.clone().unwrap();
    let orphan = mailcraft_engine::store::dav_dir(&file).join("7");
    std::fs::create_dir_all(&orphan).unwrap();
    std::fs::write(orphan.join("doc"), "d").unwrap();
    let settle = |a: &MailApp, opened| {
        a.let_go_of_unused_documents(&opened);
        mailcraft_engine::dav_raw::settle();
    };
    settle(&a, json!({}));
    assert!(orphan.exists(), "no lock claimed: left alone");
    a.services.claim_mailbox = Some(Box::new(|_| false));
    settle(&a, json!({}));
    assert!(orphan.exists(), "the lock is another's: left alone");
    a.services.claim_mailbox = Some(Box::new(|_| true));
    settle(&a, json!({"lostRecords": 2}));
    assert!(orphan.exists(), "a damaged mailbox: left alone");
    settle(&a, json!({}));
    assert!(!orphan.exists(), "held and whole: let go of");
}

#[test]
fn another_mailbox_opened_takes_the_last_ones_refusals_off_the_list() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("cleared");
    let mut a = app(&scratch);
    let file = a.session.path.clone().unwrap();
    let stuck = mailcraft_engine::store::dav_dir(&file).join("5.gone-1-2-3");
    std::fs::create_dir_all(&stuck).unwrap();
    std::fs::write(stuck.join("doc"), "d").unwrap();
    std::fs::set_permissions(&stuck, std::fs::Permissions::from_mode(0o555)).unwrap();
    if std::fs::File::create(stuck.join("probe")).is_ok() {
        eprintln!("SKIPPED: permissions don't bind this user (the superuser)");
        return;
    }
    mailcraft_engine::dav_raw::retry_removals(&file, None);
    mailcraft_engine::dav_raw::settle();
    a.note_refused_documents();
    assert!(a.has_sync_problems());
    a.execute("file.new", json!({})).unwrap();
    assert!(!a.has_sync_problems(), "a mailbox opened afresh starts with none of the last one's");
}
