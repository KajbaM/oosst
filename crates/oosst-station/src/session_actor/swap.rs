//! The target-swap break in the session actor (FR-MOD-008, docs/12 §3.4).
//!
//! - At the break the actor loads the calibration profile for the
//!   equipment and the new target. The next commit creates an empty
//!   profile when none exists, as `session.new` does. The camera path
//!   follows the session target, so it uses the current version of the
//!   new profile from the first frame of the break.
//! - The new target has a scale in a simulator session. In a camera
//!   session it has a scale when the selected camera has a calibration
//!   for it. Confirm needs the scale.
//! - `timer.skip` always ends the break. Without a scale it writes a
//!   warning, and the snapshot counts it (A10).
//! - When the library does not store the profile of the new target, the
//!   break continues. The actor writes a warning, and the snapshot counts
//!   it (A10).

use super::view::{SessionWarning, TargetSwapView};
use super::Actor;
use crate::history::HistoryWriter;
use serde_json::json;

/// The warning code of a break that `timer.skip` ended without a scale.
const SWAP_WITHOUT_SCALE: &str = "swap_without_scale";
/// The warning code of a calibration profile that the library did not
/// store at a break.
const SWAP_PROFILE_FAILED: &str = "swap_profile_failed";

impl Actor {
    /// True when the session has a scale for `target_id`.
    fn swap_scale(&self, target_id: &str) -> bool {
        self.snapshot.input_mode != "camera"
            || self
                .camera
                .as_ref()
                .is_some_and(|camera| camera.has_scale(target_id))
    }

    /// A target-swap break starts.
    pub(crate) fn start_swap(&mut self, from: &str, to: &str) {
        if let Some(equipment_id) = self.snapshot.equipment_id.clone() {
            self.pending_profiles.push((equipment_id, to.to_owned()));
        }
        self.snapshot.target_swap = Some(TargetSwapView {
            from: from.to_owned(),
            to: to.to_owned(),
            profile_id: None,
            scale: self.swap_scale(to),
        });
    }

    /// The break ends: the scale-lock step of the break ends too.
    pub(crate) fn end_swap(&mut self) {
        if self.snapshot.target_swap.take().is_some() {
            self.drop_swap_wizard();
        }
    }

    /// Reads the scale again, because the user can lock the scale of the
    /// camera during the break. Without a scale, Confirm is not available.
    pub(crate) fn sync_swap(&mut self) {
        let Some(to) = self
            .snapshot
            .target_swap
            .as_ref()
            .map(|swap| swap.to.clone())
        else {
            return;
        };
        let scale = self.swap_scale(&to);
        if let Some(swap) = self.snapshot.target_swap.as_mut() {
            swap.scale = scale;
        }
        self.snapshot.actions.target_confirm &= scale;
    }

    /// The new target of the break that runs now, when it has no scale.
    pub(crate) fn swap_without_scale(&self) -> Option<String> {
        self.snapshot
            .target_swap
            .as_ref()
            .map(|swap| swap.to.clone())
            .filter(|to| !self.swap_scale(to))
    }

    /// `timer.skip` ended the break without a scale for `target_id`.
    pub(crate) fn warn_swap_skip(&mut self, target_id: String) {
        tracing::warn!(%target_id, "target-swap break skipped without a scale");
        let warning = SessionWarning {
            code: SWAP_WITHOUT_SCALE.to_owned(),
            message: format!(
                "The target-swap break ended without a scale for {target_id}. \
                 Lock the camera scale for this target."
            ),
            target_id,
            t_us: self.clock_us,
            delay_us: None,
        };
        self.snapshot.swap_skips_without_scale += 1;
        self.push_warning(warning);
    }

    /// The library did not store the calibration profile of `target_id`.
    fn warn_profile_failed(&mut self, target_id: String, error: &str) {
        tracing::warn!(%target_id, %error, "calibration profile of the swap not created");
        let warning = SessionWarning {
            code: SWAP_PROFILE_FAILED.to_owned(),
            message: format!(
                "The station did not create the calibration profile for {target_id}: {error}"
            ),
            target_id,
            t_us: self.clock_us,
            delay_us: None,
        };
        self.snapshot.swap_profile_failures += 1;
        self.push_warning(warning);
    }

    pub(super) fn push_warning(&mut self, warning: SessionWarning) {
        let t_us = warning.t_us;
        self.emit("session.warning", "state", t_us, json!(warning));
        self.snapshot.warnings.push(warning);
        self.mark_changed();
    }
}

/// Creates the calibration profiles of the target-swap breaks. The break
/// view takes the id of its profile. A failed write is a counted warning
/// (A10).
pub(super) async fn create_profiles(actor: &mut Actor, writer: &HistoryWriter) {
    for (equipment_id, target_id) in std::mem::take(&mut actor.pending_profiles) {
        match writer
            .calibration_profile(equipment_id, target_id.clone())
            .await
        {
            Ok(row) => {
                if let Some(swap) = actor
                    .snapshot
                    .target_swap
                    .as_mut()
                    .filter(|swap| swap.to == target_id)
                {
                    swap.profile_id = row["id"].as_str().map(str::to_owned);
                    actor.publish_pending = true;
                }
            }
            Err(error) => actor.warn_profile_failed(target_id, &error),
        }
    }
}
