//! When the presence check lists the audio inputs (FR-CAP-009, docs/09
//! §2.1).
//!
//! A list needs a new audio context, and this costs some milliseconds of
//! CPU. On Linux the kernel tells the sound cards in a small file. So the
//! station lists the inputs again at once when a card, the selection or the
//! camera changes, and else only each [`SLOW`].

use std::time::{Duration, Instant};

/// After a change, each check lists the inputs for this time: a sound
/// server shows a new card later than the kernel.
const SETTLE: Duration = Duration::from_secs(5);
/// The time between two lists without a change. A sound server can add an
/// input without a card, for example a Bluetooth microphone.
const SLOW: Duration = Duration::from_secs(5);

/// The state that the last list belongs to.
#[derive(Default)]
pub(super) struct ListPace {
    key: String,
    changed: Option<Instant>,
    listed: Option<Instant>,
}

impl ListPace {
    /// True when the check must list the inputs now. `key` has everything
    /// that can change the choice; `None` on a system without a card list.
    pub(super) fn due(&mut self, key: Option<String>, now: Instant) -> bool {
        let Some(key) = key else {
            return true;
        };
        if self.changed.is_none() || key != self.key {
            self.key = key;
            self.changed = Some(now);
        }
        let within = |at: Option<Instant>, time| {
            at.is_some_and(|at| now.saturating_duration_since(at) < time)
        };
        let due = within(self.changed, SETTLE) || !within(self.listed, SLOW);
        if due {
            self.listed = Some(now);
        }
        due
    }
}

/// The sound cards of the kernel, or `None` when it has no such list.
pub(super) fn sound_cards() -> Option<String> {
    if cfg!(target_os = "linux") {
        std::fs::read_to_string("/proc/asound/cards").ok()
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FR-CAP-009, NFR-PERF-003: a change gives a list at once and for 5 s
    /// more; without a change, one check of five lists the inputs.
    #[test]
    fn fr_cap_009_the_presence_check_lists_after_a_change() {
        let start = Instant::now();
        let mut pace = ListPace::default();
        let mut lists = |key: &str, from: u64, to: u64| {
            (from..to)
                .filter(|second| {
                    pace.due(Some(key.to_owned()), start + Duration::from_secs(*second))
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(lists("a", 0, 20), [0, 1, 2, 3, 4, 9, 14, 19]);
        assert_eq!(lists("b", 20, 30), [20, 21, 22, 23, 24, 29]);
        assert_eq!(lists("a", 30, 32), [30, 31]);
    }

    /// Windows has no card list: each check lists the inputs.
    #[test]
    fn fr_cap_009_without_a_card_list_each_check_lists() {
        let mut pace = ListPace::default();
        let now = Instant::now();
        assert!(pace.due(None, now) && pace.due(None, now));
    }
}
