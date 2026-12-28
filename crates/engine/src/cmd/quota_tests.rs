// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! How full the mailbox is on its server (#2089), kept from a run that listed its folders.

use mailcraft_model::Quota;
use mailcraft_model::sync::{ListedFolder, SyncResult};
use serde_json::{Value, json};

use crate::Session;

#[test]
fn a_listing_brings_the_quota_and_takes_an_old_one_away() {
    let mut s = Session::empty();
    let account =
        s.run("account.add", &json!({"email": "ada@mail.example", "incoming": {"host": "imap.mail.example"}})).unwrap()["id"].as_u64().unwrap();
    let mut take = |listed: bool, quota: Option<Quota>| {
        let inbox = ListedFolder { remote: "INBOX".into(), name: "INBOX".into(), kind: mailcraft_model::FolderKind::Inbox, ..Default::default() };
        let listed = if listed { vec![inbox] } else { Vec::new() };
        let result = SyncResult { account, listed, quota, ..Default::default() };
        s.run("sync.apply", &json!({"result": result})).unwrap();
        s.run("account.list", &json!({})).unwrap()["accounts"][0]["quota"].clone()
    };
    assert_eq!(take(true, Some(Quota { used: 5, limit: 10 })), json!({"used": 5, "limit": 10}));
    // A piece without the list says nothing of it; a list without it, or a limit of nothing, takes it away.
    assert_eq!(take(false, None), json!({"used": 5, "limit": 10}));
    assert_eq!(take(true, None), Value::Null);
    assert_eq!(take(true, Some(Quota { used: 5, limit: 0 })), Value::Null);
}
