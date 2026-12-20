// SPDX-FileCopyrightText: MailCraft contributors
// SPDX-License-Identifier: MIT OR Apache-2.0
//! The notification centre's leave to show alerts, as the macOS host keeps it (`alerts::apple`):
//! what to do with an alert, and when to ask the system. No system calls here, so it is tested
//! on every system.
//!
//! Asked once at the start (for the Dock's count, #2859) or at the first alert. A refusal is taken
//! as it stands for [`RECHECK`], then asked about again when an alert is due or File › Options
//! says alerts are off: the owner may have turned them on in System Settings since, and the
//! system tells only when asked (it answers at once, without asking the owner again).

use std::time::{Duration, Instant};

use mailcraft_ui_egui::alerts::DesktopAlert;

/// How many alerts wait for the owner's answer about permission; more are dropped.
pub const WAITING: usize = 20;

/// How long a refusal is taken as it stands before the system is asked again.
pub const RECHECK: Duration = Duration::from_secs(30);

#[derive(Debug, Default)]
pub enum Leave {
    /// Not asked yet.
    #[default]
    Unknown,
    /// Asked: these wait for the answer.
    Asking(Vec<DesktopAlert>),
    Granted,
    /// Refused, as the system last said (or was last asked) at this moment.
    Refused(Instant),
}

/// What the host does with an alert ([`Leave::show`]).
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    /// Hand it to the notification centre.
    Post,
    /// Turned off in System Settings, as the system said less than [`RECHECK`] ago.
    Refused,
    /// It waits for the answer already asked for.
    Wait,
    /// Ask the system; it waits for the answer.
    Ask,
}

impl Leave {
    /// An alert due at `now`.
    pub fn show(&mut self, alert: &DesktopAlert, now: Instant) -> Step {
        match self {
            Leave::Granted => Step::Post,
            Leave::Refused(at) if now.saturating_duration_since(*at) < RECHECK => Step::Refused,
            Leave::Asking(waiting) => {
                if waiting.len() < WAITING {
                    waiting.push(alert.clone());
                }
                Step::Wait
            }
            Leave::Unknown | Leave::Refused(_) => {
                *self = Leave::Asking(vec![alert.clone()]);
                Step::Ask
            }
        }
    }

    /// The start's question (`AlertHost::ask`): whether to ask the system now, which is only when
    /// it hasn't been asked.
    pub fn ask(&mut self) -> bool {
        let unasked = matches!(self, Leave::Unknown);
        if unasked {
            *self = Leave::Asking(Vec::new());
        }
        unasked
    }

    /// Whether the system said no (`AlertHost::trouble`), and whether to ask it again now: a
    /// refusal older than [`RECHECK`] is, at most once each [`RECHECK`]. It stays a refusal until
    /// the answer says otherwise, so what Options shows doesn't flicker meanwhile.
    pub fn refused(&mut self, now: Instant) -> (bool, bool) {
        match self {
            Leave::Refused(at) => {
                let again = now.saturating_duration_since(*at) >= RECHECK;
                if again {
                    *at = now;
                }
                (true, again)
            }
            _ => (false, false),
        }
    }

    /// The system's answer, at `now`: the alerts that waited for it, to post now.
    pub fn answered(&mut self, granted: bool, now: Instant) -> Vec<DesktopAlert> {
        let waiting = match std::mem::take(self) {
            Leave::Asking(waiting) => waiting,
            _ => Vec::new(),
        };
        *self = if granted { Leave::Granted } else { Leave::Refused(now) };
        if granted { waiting } else { Vec::new() }
    }
}

#[cfg(test)]
#[path = "alerts_leave_tests.rs"]
mod tests;
