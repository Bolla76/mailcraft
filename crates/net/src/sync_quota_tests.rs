// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! How full the mailbox is on its server (QUOTA, RFC 9208, #2089): asked with the list of
//! folders where the server offers it; one that refuses it still has its mail read.

use mailcraft_model::{AccountKind, Quota, Server};

use super::*;
use crate::fake::{Fake, FakeMailbox, ImapWorld};

fn run(quota: &str) -> SyncResult {
    let inbox = FakeMailbox { raw: "INBOX".into(), flags: String::new(), uid_validity: 7, messages: Vec::new(), refuse_open: false, next_uid: 0 };
    let imap =
        Fake::imap(ImapWorld { user: "ada".into(), password: "hunter2".into(), mailboxes: vec![inbox], quota: quota.into(), ..Default::default() });
    let account = Account {
        id: 7,
        email: "ada@example.org".into(),
        kind: AccountKind::Imap,
        incoming: Some(Server { host: "127.0.0.1".into(), port: imap.port, security: Security::None }),
        username: "ada".into(),
        ..Default::default()
    };
    sync(&SyncRequest { account, password: "hunter2".into(), ..Default::default() })
}

#[test]
fn a_run_says_how_full_the_mailbox_is() {
    let full = run("900 1000");
    assert_eq!(full.quota, Some(Quota { used: 900 * 1024, limit: 1000 * 1024 }));
    // Not offered, offered and refused, or without a limit: nothing is said, and the run goes on.
    for quota in ["", "NO", "5 0"] {
        let result = run(quota);
        assert_eq!((result.quota, result.errors.len(), result.listed.len()), (None, 0, 1), "{quota}: {:?}", result.errors);
    }
}
