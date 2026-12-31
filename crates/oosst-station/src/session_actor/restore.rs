//! The actor takes another state of the session: the stored state after a
//! History job, and the last committed state after a failed write.

use super::view::Snapshot;
use super::Actor;
use oosst_core::session::{self, Command as EngineCommand, SessionState, SessionStatus};

impl Actor {
    /// Takes the shot positions, scores, metrics, sound events, shot delays,
    /// corrections and zero of the stored session after a History job
    /// changed it (FR-CAL-011, FR-CAL-014, FR-PAR-014). The engine gets the stored scores, so the totals match.
    pub(crate) fn reload_stored(&mut self, stored: Snapshot) {
        if let Some(engine) = self.engine.as_mut() {
            for view in &stored.shots {
                if let Some(shot) = engine.shots.get_mut(view.id as usize) {
                    shot.position_mm = Some([view.x_mm, view.y_mm]);
                    if shot.score.is_some() {
                        shot.score = Some(session::ShotScore {
                            score_int: view.score_int,
                            score_tenths: view.score_tenths,
                            inner_ten: view.inner_ten,
                        });
                        shot.counted_int = view.counted_int;
                        shot.counted_tenths = view.counted_tenths;
                    }
                }
            }
        }
        // One `shot.updated` for each changed shot (FR-NET-010). A History
        // job changes shots in place; when the shot ids differ, the list is
        // replaced and the revision moves by one without a message, so the
        // clients load the full list (design D4).
        let same_ids = stored.shots.len() == self.snapshot.shots.len()
            && stored
                .shots
                .iter()
                .zip(&self.snapshot.shots)
                .all(|(new, old)| new.id == old.id);
        if same_ids {
            let t_us = self.clock_us;
            for (index, shot) in stored.shots.into_iter().enumerate() {
                let changed = serde_json::to_value(&shot).ok()
                    != serde_json::to_value(&self.snapshot.shots[index]).ok();
                if changed {
                    self.snapshot.shots[index] = shot;
                    self.emit_shot_record("shot.updated", t_us, index);
                }
            }
        } else {
            self.snapshot.shots = stored.shots;
            self.snapshot.shots_revision += 1;
        }
        self.snapshot.corrections = stored.corrections;
        self.snapshot.zero_x_mm = stored.zero_x_mm;
        self.snapshot.zero_y_mm = stored.zero_y_mm;
        // A correction moves the aims of the sounds: a promoted sound becomes
        // a shot at its aim. A shot delay is a value of the session.
        self.snapshot.sound_events = stored.sound_events;
        self.snapshot.shot_delays_us = stored.shot_delays_us;
        // The in-memory samples are the old ones.
        self.shot_points.clear();
        self.patch_keys.clear();
        self.publish_pending = true;
        self.derived_stale = true;
    }

    /// Restores the last committed state after a failed write and pauses a
    /// running session (NFR-REL-001: nothing uncommitted is published).
    pub(crate) fn rollback(&mut self, snapshot: Snapshot, engine: Option<SessionState>) {
        // The revision never goes back: a client with the newer list sees a
        // higher revision and loads the list again (FR-NET-010).
        let revision = self.snapshot.shots_revision.max(snapshot.shots_revision) + 1;
        self.take_back_shifts();
        self.snapshot = snapshot;
        self.snapshot.shots_revision = revision;
        // The earlier snapshot has earlier episodes: copy all at the next sync.
        if let Some(tracker) = self.episodes.as_mut() {
            tracker.resync_all();
        }
        self.engine = engine;
        self.pending_shot = None;
        // The stored metrics are older than the patch keys.
        self.patch_keys.clear();
        self.patch_unsaved = false;
        self.want_metrics_patch();
        if self.engine.as_ref().map(|e| e.status) == Some(SessionStatus::Running) {
            self.refresh_clock();
            if let Err(error) = self.apply_command(EngineCommand::Pause) {
                tracing::warn!(%error, "pause after a failed write refused");
            }
        }
        self.mark_changed();
    }
}
