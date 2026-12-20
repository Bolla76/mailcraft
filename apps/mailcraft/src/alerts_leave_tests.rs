// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! The macOS host's leave to show alerts (#2859): a refusal is asked about again.

use std::time::{Duration, Instant};

use mailcraft_ui_egui::alerts::{AlertKind, DesktopAlert, Opens};

use super::{Leave, RECHECK, Step, WAITING};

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

/// File › Options asks every frame whether alerts are off: the system is asked again at most once
/// each RECHECK, and the refusal is shown as it was until the answer says otherwise.
#[test]
fn options_asks_the_system_again_at_most_once_each_recheck() {
    let t0 = Instant::now();
    let mut leave = Leave::default();
    assert_eq!(leave.refused(t0), (false, false), "not asked yet: not refused");
    assert!(leave.ask());
    assert_eq!(leave.refused(t0), (false, false), "asking: not refused yet");
    assert!(leave.answered(false, t0).is_empty());
    assert_eq!(leave.refused(t0 + Duration::from_secs(1)), (true, false));
    assert_eq!(leave.refused(t0 + RECHECK), (true, true));
    assert_eq!(leave.refused(t0 + RECHECK + Duration::from_secs(1)), (true, false), "asked just now");
    // Still no: refused again from the answer's time.
    assert!(leave.answered(false, t0 + RECHECK + Duration::from_secs(2)).is_empty());
    assert_eq!(leave.refused(t0 + RECHECK * 2), (true, false));
    // Turned on in System Settings meanwhile: the next check says so, and nothing waited.
    assert_eq!(leave.refused(t0 + RECHECK * 3), (true, true));
    assert!(leave.answered(true, t0 + RECHECK * 3).is_empty());
    assert_eq!(leave.refused(t0 + RECHECK * 3), (false, false));
    assert_eq!(leave.show(&alert(1), t0 + RECHECK * 3), Step::Post);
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
    match &leave {
        Leave::Asking(waiting) => assert_eq!(waiting.len(), WAITING),
        other => panic!("{other:?}"),
    }
    assert!(leave.answered(false, t0).is_empty());
    assert_eq!(leave.show(&alert(99), t0), Step::Refused);
}
