//! The change from a wrong disc to the target (FR-TRK-008, docs/08 §3).
//!
//! In track mode the detectors see only the area around the present disc.
//! When the gun comes up, the first disc in the image can be a lamp or the
//! target of the next lane. The tracker would follow it as long as it is in
//! the image. So the tracker sometimes searches the full frame, but only
//! while the aim is far from the present disc. An aim on the target thus
//! never has such a search, and the tracker cannot leave the target then.

use super::super::types::{Candidate, Detector, Hints, LumaFrame, Purpose};
use super::{is_finite, Outcome, Tracker};
use crate::geometry::AimPosition;

/// The aim is far from the disc above this distance, in disc radii. The
/// outer scoring ring of the targets is at 1.5 to 2.6 radii.
const FAR_RADII: f64 = 3.0;
/// Time between two searches. One search needs the time of some track
/// frames (A4).
const INTERVAL_US: i64 = 100_000;
/// The number of searches in a row that must find the same other disc. The
/// second one is in the next frame.
const CONFIRMATIONS: u32 = 2;
/// The other disc needs at least this part of the look of the present one.
/// The discs of two lanes have almost the same look.
const LOOK_RATIO: f64 = 0.8;
/// Two positions nearer than this part of the radius are the same disc.
const SAME_DISC: f64 = 0.5;

/// Looks for a better disc. One instance for each tracker.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct RivalWatch {
    next_us: Option<i64>,
    /// The other disc of the last search, relative to the present one. The
    /// discs do not move against each other when the gun moves.
    seen: Option<(f64, f64)>,
    count: u32,
}

impl RivalWatch {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// True when a search is due: the aim point `aim` is far from `current`.
    pub(super) fn due(&mut self, current: &Candidate, aim: (f64, f64), t_us: i64) -> bool {
        if distance(current, aim) <= FAR_RADII * current.r {
            self.reset();
            return false;
        }
        let next = *self.next_us.get_or_insert(t_us + INTERVAL_US);
        if t_us < next {
            return false;
        }
        self.next_us = Some(t_us + INTERVAL_US);
        true
    }

    /// The better disc, when `found`, the result of a full-frame search, has
    /// it for the [`CONFIRMATIONS`]th time in a row.
    pub(super) fn observe(
        &mut self,
        current: &Candidate,
        aim: (f64, f64),
        found: &[Candidate],
        accepts: impl Fn(&Candidate) -> bool,
    ) -> Option<Candidate> {
        let look = |c: &Candidate| c.quality.look.unwrap_or(0.0);
        let same = |c: &Candidate| distance(c, (current.u, current.v)) < SAME_DISC * current.r;
        // Without the present disc in the list, only the first one counts.
        let present = found.iter().find(|c| same(c)).map(look);
        let least = present.map_or_else(
            || found.first().map_or(0.0, look),
            |present| LOOK_RATIO * present,
        );
        let rival = found
            .iter()
            .filter(|c| !same(c) && look(c) >= least && accepts(c))
            .filter(|c| distance(c, aim) < distance(current, aim))
            .min_by(|a, b| distance(a, aim).total_cmp(&distance(b, aim)));
        let Some(rival) = rival else {
            self.seen = None;
            self.count = 0;
            return None;
        };
        let place = (rival.u - current.u, rival.v - current.v);
        let again = self.seen.is_some_and(|(u, v)| {
            libm::hypot(place.0 - u, place.1 - v) < SAME_DISC * rival.r.max(current.r)
        });
        self.count = if again { self.count + 1 } else { 1 };
        self.seen = Some(place);
        // The next frame confirms it.
        self.next_us = Some(i64::MIN);
        (self.count >= CONFIRMATIONS).then_some(*rival)
    }
}

fn distance(c: &Candidate, (u, v): (f64, f64)) -> f64 {
    libm::hypot(c.u - u, c.v - v)
}

impl Tracker {
    /// FR-TRK-008: while the aim is far from the present disc, searches the
    /// full frame at times. Returns another disc when it is the better one.
    pub(super) fn find_rival(
        &mut self,
        frame: &LumaFrame<'_>,
        t: i64,
        outcome: &Outcome,
        acquirer: Option<&dyn Detector>,
    ) -> Option<Candidate> {
        let (Some(acquirer), Some(current), 0) = (acquirer, outcome.candidate, outcome.reasons)
        else {
            return None;
        };
        let aim = self.aim_point(frame);
        if !self.rival.due(&current, aim, t) {
            return None;
        }
        self.counters.rival_searches += 1;
        let hints = Hints {
            r_expected: self.config.scale.r_expected,
            radius_locked: self.config.scale.radius_locked,
            purpose: Purpose::Survey,
            ..Hints::default()
        };
        let found = acquirer.detect(frame, &frame.full_roi(), &hints);
        let mut rival = self.rival;
        let better = rival.observe(&current, aim, &found, |c| {
            is_finite(c) && self.shape_reasons(c) == 0
        });
        self.rival = rival;
        if better.is_some() {
            self.rival.reset();
        }
        better
    }

    /// The place in the raw image where the target centre is when the gun
    /// aims at it. Without a calibration: the centre of the image.
    fn aim_point(&self, frame: &LumaFrame<'_>) -> (f64, f64) {
        self.config
            .transform
            .as_ref()
            .and_then(|transform| {
                transform
                    .aim_to_raw(AimPosition {
                        x_mm: 0.0,
                        y_mm: 0.0,
                    })
                    .ok()
            })
            .unwrap_or((f64::from(frame.width) / 2.0, f64::from(frame.height) / 2.0))
    }
}
