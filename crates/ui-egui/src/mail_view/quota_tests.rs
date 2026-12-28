// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! #2089: how full the mailbox is on its server: a line above the mail once it is nearly full,
//! and what is left of the room on File › Info.

use egui_kittest::kittest::Queryable as _;
use mailcraft_model::Quota;
use serde_json::json;

use super::*;
use crate::people_view::testing;

#[test]
fn a_nearly_full_mailbox_is_said_above_its_mail_and_on_info() {
    const GB: u64 = 1 << 30;
    let mut w = testing::window("view.mail");
    let account = w.state().session.mailbox.accounts[0].id;
    let set = |w: &mut egui_kittest::Harness<'static, MailApp>, quota: Option<Quota>| {
        w.state_mut().session.mailbox.account_mut(account).unwrap().quota = quota;
        w.run_steps(3);
    };
    let notice = |w: &egui_kittest::Harness<'static, MailApp>| w.state().hit.rect("quotaNotice", account).is_some();
    w.run_steps(3);
    assert!(!notice(&w));
    // Not at 89 of 100, nor for a limit of nothing, as a file may have it; from 90 on.
    for quota in [Quota { used: 89, limit: 100 }, Quota { used: 5, limit: 0 }] {
        set(&mut w, Some(quota));
        assert!(!notice(&w), "{quota:?}");
    }
    set(&mut w, Some(Quota { used: 9 * GB, limit: 10 * GB }));
    assert!(notice(&w));
    assert!(w.query_by_label("The mailbox is nearly full: 9.0 GB of 10.0 GB").is_some());
    set(&mut w, Some(Quota { used: 11 * GB, limit: 10 * GB }));
    assert!(w.query_by_label("The mailbox is full: 11.0 GB of 10.0 GB").is_some());

    set(&mut w, Some(Quota { used: 2 * GB, limit: 10 * GB }));
    w.state_mut().execute("ui.backstage", json!({"value": true, "page": "info"})).unwrap();
    w.run_steps(5);
    assert!(w.query_by_label("8.0 GB free of 10.0 GB on the server").is_some());
    set(&mut w, None);
    assert!(w.query_by_label("8.0 GB free of 10.0 GB on the server").is_none());
}
