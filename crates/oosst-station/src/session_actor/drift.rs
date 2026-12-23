//! Live-fire A/V drift monitor of the session (FR-SHOT-014, docs/09 §6.4).
//! The core finds the recoil and makes the decision. The session actor
//! gives it the samples of each live audio shot and shows the suggestion
//! as a session warning.

use super::view::{SessionWarning, ShotView};
use super::Actor;
use oosst_core::audio::drift::{recoil_onset_us, DriftSample};
use oosst_core::audio::FireKind;
use oosst_core::trace::TracePoint;

/// The code of the suggestion to do the tap test again.
pub(super) const AV_DRIFT: &str = "av_drift";

impl Actor {
    /// Adds a shot with a complete post-shot window to the monitor.
    /// `points` are its samples. A dry shot, a promoted shot, a deleted
    /// shot and a shot without a visible recoil do not count.
    pub(super) fn observe_drift(&mut self, shot: &ShotView, points: &[TracePoint]) {
        let live = shot
            .fire_mode
            .is_some_and(|mode| mode.fire_kind() == FireKind::Live);
        let (Some(onset_us), Some(av_offset_us)) = (shot.t_onset_us, shot.av_offset_us) else {
            return;
        };
        if !live
            || shot.source.as_deref() != Some("audio")
            || shot.status == oosst_core::session::ShotStatus::Deleted
        {
            return;
        }
        // Without `shot.delay_us`: that delay is a choice of the user.
        let sound_us = onset_us + av_offset_us;
        let samples: Vec<DriftSample> = points
            .iter()
            .map(|point| DriftSample {
                t_us: point.t_us,
                x_mm: point.x_mm,
                y_mm: point.y_mm,
            })
            .collect();
        let speed_mm_s = self.settings.shot.confirm_speed_mm_s;
        let Some(recoil_us) = recoil_onset_us(&samples, sound_us, speed_mm_s) else {
            tracing::debug!(shot = shot.number, "no recoil for the A/V drift monitor");
            return;
        };
        let Some(median_us) = self.drift.add(av_offset_us, recoil_us - sound_us) else {
            return;
        };
        tracing::warn!(median_us, av_offset_us, "A/V offset drift in live fire");
        self.push_warning(SessionWarning {
            code: AV_DRIFT.to_owned(),
            target_id: self.snapshot.target_id.clone(),
            t_us: self.clock_us,
            message: format!(
                "The recoil starts {:.1} ms after the shot sound (median of the last {} live \
                 shots). Expected: 0 to 10 ms. Do the tap test again.",
                median_us as f64 / 1000.0,
                oosst_core::audio::drift::DRIFT_SHOTS
            ),
            delay_us: Some(median_us),
        });
    }
}
