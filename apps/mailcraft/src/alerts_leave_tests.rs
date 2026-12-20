// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! The macOS host's leave to show alerts (#2859): a refusal is asked about again.

use std::time::{Duration, Instant};

use mailcraft_ui_egui::alerts::{AlertKind, DesktopAlert, Opens};

use super::{Answer, Leave, RECHECK, Step, WAITING};

fn alert(key: u64) -> DesktopAlert {
    DesktopAlert { key, kind: AlertKind::Mail, title: "Ada".into(), body: "Plans".into(), opens: Opens::Reminders }
}

/// Review of #3050: asked at the start and refused, then turned on in System Settings before the
/// first alert. Before, every alert was refused until MailCraft started again; now the system is
/// asked again once the refusal is older than RECHECK, and the alert that asks is posted when the
/// answer is yes.
#[test]
fn a_refusal_at_the_start_is_asked_about_again_when_an_alert_is_due() {
    let t0 = Instant::now();
    let mut leave = Leave::default();
    assert!(leave.ask());
    assert!(!leave.ask(), "the start asks once");
    assert!(leave.answered(false, t0).is_empty());
    // Within RECHECK the refusal stands, without asking the system again.
    assert_eq!(leave.show(&alert(1), t0 + Duration::from_secs(1)), Step::Refused);
    assert!(!leave.ask(), "a refusal isn't the start's to ask about");
    // Later, the next alert asks, and waits for the answer with any that come meanwhile.
    assert_eq!(leave.show(&alert(2), t0 + RECHECK), Step::Ask);
    assert_eq!(leave.show(&alert(3), t0 + RECHECK), Step::Wait);
    assert_eq!(leave.answered(true, t0 + RECHECK), vec![alert(2), alert(3)]);
    assert_eq!(leave.show(&alert(4), t0 + RECHECK), Step::Post);
}

/// File › Options asks again at most once each RECHECK, and only it: reading whether alerts are
/// off never asks (CodeRabbit on #3050: `ui.alerts`, which only reads, used to ask).
#[test]
fn options_asks_the_system_again_at_most_once_each_recheck() {
    let t0 = Instant::now();
    let mut leave = Leave::default();
    assert!(!leave.refresh(t0), "not asked yet: nothing to ask again");
    assert!(!leave.refused(), "not asked yet: not refused");
    assert!(leave.ask());
    assert!(!leave.refresh(t0), "being asked already");
    assert!(!leave.refused(), "asking: not refused yet");
    assert!(leave.answered(false, t0).is_empty());
    assert!(leave.refused());
    assert!(!leave.refresh(t0 + Duration::from_secs(1)), "refused just now");
    assert!(leave.refresh(t0 + RECHECK));
    assert!(!leave.refresh(t0 + RECHECK * 2), "being asked already, however long the answer takes");
    // Still no: refused again from the answer's time.
    assert!(leave.answered(false, t0 + RECHECK + Duration::from_secs(2)).is_empty());
    assert!(!leave.refresh(t0 + RECHECK * 2));
    // Turned on in System Settings meanwhile: the next check says so, and nothing waited.
    assert!(leave.refresh(t0 + RECHECK * 3));
    assert!(leave.answered(true, t0 + RECHECK * 3).is_empty());
    assert!(!leave.refused());
    assert!(!leave.refresh(t0 + RECHECK * 9), "granted: nothing to ask again");
    assert_eq!(leave.show(&alert(1), t0 + RECHECK * 3), Step::Post);
}

/// CodeRabbit on #3050: while a refusal is asked about again, Options goes on saying alerts are
/// off (it used to stop saying so until the answer came, and flicker), and an alert due meanwhile
/// waits for the answer instead of being dropped.
#[test]
fn a_refusal_being_asked_about_again_stands_and_an_alert_meanwhile_waits() {
    let t0 = Instant::now();
    let mut leave = Leave::default();
    assert!(leave.ask());
    assert!(leave.answered(false, t0).is_empty());
    // Asked again from Options: still refused, and the alert waits.
    assert!(leave.refresh(t0 + RECHECK));
    assert!(leave.refused(), "the refusal is shown as it stands while it is asked about again");
    assert_eq!(leave.show(&alert(1), t0 + RECHECK), Step::Wait);
    assert_eq!(leave.answered(true, t0 + RECHECK), vec![alert(1)]);
    assert_eq!(leave.answer, Answer::Granted);
    // Asked again by an alert: the same.
    let mut leave = Leave::default();
    assert!(leave.answered(false, t0).is_empty());
    assert_eq!(leave.show(&alert(2), t0 + RECHECK), Step::Ask);
    assert!(leave.refused());
    assert!(!leave.refresh(t0 + RECHECK), "being asked already");
    assert_eq!(leave.show(&alert(3), t0 + RECHECK), Step::Wait);
    assert!(leave.answered(false, t0 + RECHECK).is_empty(), "a no drops what waited");
    assert_eq!(leave.answer, Answer::Refused(t0 + RECHECK));
}

/// No answer yet: at most WAITING alerts wait for it; a no drops them.
#[test]
fn alerts_waiting_for_the_answer_are_capped_and_dropped_on_a_no() {
    let t0 = Instant::now();
    let mut leave = Leave::default();
    assert_eq!(leave.show(&alert(0), t0), Step::Ask);
    let keys = 1..=u64::try_from(WAITING).unwrap() + 5;
    for key in keys {
        assert_eq!(leave.show(&alert(key), t0), Step::Wait);
    }
    assert_eq!(leave.asking.as_ref().map(Vec::len), Some(WAITING));
    assert!(leave.answered(false, t0).is_empty());
    assert_eq!(leave.show(&alert(99), t0), Step::Refused);
}
