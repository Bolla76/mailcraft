// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! How full the mailbox is on its server (QUOTA, RFC 9208, #2089): asked with the list of
//! folders where the server offers it; one that refuses it still has its mail read.

use mailcraft_model::{AccountKind, Quota, Server};

use super::*;
use crate::fake::{Fake, FakeMailbox, ImapWorld};

fn run(quota: &str) -> SyncResult {
    run_with(quota, "", Vec::new())
}

fn run_with(quota: &str, quota_after: &str, ops: Vec<RemoteOp>) -> SyncResult {
    let messages = vec![crate::fake::FakeMessage::new(1, "", "Subject: Offer\r\n\r\nHello\r\n")];
    let inbox = FakeMailbox { raw: "INBOX".into(), flags: String::new(), uid_validity: 7, messages, refuse_open: false, next_uid: 0 };
    let imap = Fake::imap(ImapWorld {
        user: "ada".into(),
        password: "hunter2".into(),
        mailboxes: vec![inbox],
        uidplus: true,
        quota: quota.into(),
        quota_after: quota_after.into(),
        ..Default::default()
    });
    let account = Account {
        id: 7,
        email: "ada@example.org".into(),
        kind: AccountKind::Imap,
        incoming: Some(Server { host: "127.0.0.1".into(), port: imap.port, security: Security::None }),
        username: "ada".into(),
        ..Default::default()
    };
    let folders = vec![FolderState { id: 1, remote: "INBOX".into(), kind: FolderKind::Inbox, uid_validity: 7, ..Default::default() }];
    sync(&SyncRequest { account, password: "hunter2".into(), folders, ops, ..Default::default() })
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

/// Messages deleted for good make room, and the run says so; refused then, the figure from before
/// stands and nothing has failed.
#[test]
fn a_run_that_deletes_says_how_full_it_is_afterwards() {
    for (after, used) in [("100 1000", 100), ("NO", 950)] {
        let result = run_with("950 1000", after, vec![RemoteOp::Delete { from: "INBOX".into(), uid: 1 }]);
        assert_eq!((result.deleted.len(), result.errors.len()), (1, 0), "{after}: {:?}", result.errors);
        assert_eq!(result.quota, Some(Quota { used: used * 1024, limit: 1000 * 1024 }), "{after}");
    }
}
