//! Session data for storage that is not in the snapshot: engine runs and
//! pauses (docs/16 `phase`, `pause_interval`), rejected audio decisions
//! and audio snippets (docs/09 §5.3, §8; FR-SHOT-009), and calibration
//! version changes (docs/10 §8; FR-CAL-015).

use super::{view::SoundSource, Actor, AudioMeta};
use crate::history;
use oosst_core::audio::{snippet_store, SnippetStore};
use oosst_core::session::PlanStep;
use serde_json::json;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Snippets that wait for their sound event.
const UNMATCHED_SNIPPETS: usize = 16;
/// A snippet whose decision is not logged within this time is dropped.
const UNMATCHED_TTL: Duration = Duration::from_secs(10);

impl Actor {
    /// The input loop applies calibration version `version_id` from the
    /// camera frame at `at` (FR-CAL-015). A camera session records a
    /// version-change event. The first event of a session is at t = 0, so
    /// each aim sample resolves to exactly one version (docs/10 §8). A first
    /// version after samples without a version (simulator mode, the
    /// wizard) applies from its frame, so the earlier samples keep no
    /// version.
    pub(crate) fn calibration_version(&mut self, at: Instant, version_id: String) {
        let open = matches!(
            self.snapshot.status.as_str(),
            "created" | "running" | "paused"
        );
        if self.snapshot.input_mode != "camera"
            || !open
            || self.calibration_version.as_deref() == Some(version_id.as_str())
        {
            return;
        }
        self.refresh_clock();
        let t_us = match self.calibration_event_us {
            Some(last_us) => self.session_time(at).unwrap_or(self.clock_us).max(last_us),
            None if self.camera_counts.samples == 0 => 0,
            None => self.session_time(at).unwrap_or(self.clock_us),
        };
        self.calibration_event_us = Some(t_us);
        self.calibration_version = Some(version_id.clone());
        self.pending_calibration_events
            .push(history::calibration::CalibrationEvent { t_us, version_id });
        self.dirty = true;
    }

    /// Engine runs and pauses for the `phase` and `pause_interval` rows.
    pub(crate) fn storage_extra(&self) -> history::Extra {
        let Some(engine) = self.engine.as_ref() else {
            return history::Extra::default();
        };
        let runs = engine
            .runs
            .iter()
            .enumerate()
            .map(|(index, run)| {
                let (kind, phase_index, label) = match engine.step_phase(run.step) {
                    Some((phase_index, phase)) => (
                        json!(phase.kind).as_str().unwrap_or("free").to_owned(),
                        Some(phase_index),
                        phase.label.clone(),
                    ),
                    None => ("target_swap".to_owned(), None, "target_swap".to_owned()),
                };
                let target_id = match engine.plan.get(run.step) {
                    Some(PlanStep::Phase { target_id, .. }) => Some(target_id.clone()),
                    Some(PlanStep::TargetSwap { to, .. }) => Some(to.clone()),
                    None => None,
                };
                history::RunRow {
                    run: index,
                    kind,
                    phase_index,
                    label,
                    target_id,
                    t_start_us: run.t_start_us,
                    t_end_us: run.t_end_us,
                }
            })
            .collect();
        history::Extra {
            runs,
            pauses: engine
                .pauses
                .iter()
                .map(|pause| (pause.start_us, pause.end_us))
                .collect(),
            av_offset_us: i64::from(self.settings.av_offset_us),
        }
    }

    /// Logs an audio candidate that a gate rejected (A10). Without a camera
    /// session the decision belongs to no session and is not stored.
    pub(crate) fn record_audio_rejection(
        &mut self,
        at: Instant,
        meta: AudioMeta,
        reason: String,
        message: String,
    ) {
        if self.snapshot.input_mode != "camera" || self.engine.is_none() {
            return;
        }
        self.refresh_clock();
        let Some(t_us) = self
            .clock_origin
            .filter(|origin| at >= *origin)
            .and_then(|_| self.session_time(at))
        else {
            return;
        };
        self.pending_audio = Some(meta);
        self.log_decision(
            t_us,
            SoundSource::Audio,
            Some(reason),
            message,
            None,
            None,
            true,
        );
        self.pending_audio = None;
    }

    /// Stores a finished snippet with its sound event, or keeps it until
    /// the decision is logged.
    pub(crate) fn audio_snippet(&mut self, candidate_id: u64, rate: u32, pcm: Arc<Vec<i16>>) {
        if self.engine.is_none() {
            return;
        }
        self.unmatched_snippets
            .push_back((candidate_id, rate, pcm, Instant::now()));
        while self.unmatched_snippets.len() > UNMATCHED_SNIPPETS {
            self.unmatched_snippets.pop_front();
            self.snapshot.snippets_dropped += 1;
        }
        self.match_snippets();
    }

    /// Attaches waiting snippets to their logged sound events.
    pub(crate) fn match_snippets(&mut self) {
        let waiting = std::mem::take(&mut self.unmatched_snippets);
        for (candidate_id, rate, pcm, received) in waiting {
            let event = self
                .snapshot
                .sound_events
                .iter()
                .rev()
                .find(|event| event.candidate_id == Some(candidate_id))
                .cloned();
            let Some(event) = event else {
                if received.elapsed() < UNMATCHED_TTL {
                    self.unmatched_snippets
                        .push_back((candidate_id, rate, pcm, received));
                } else {
                    self.snapshot.snippets_dropped += 1;
                }
                continue;
            };
            let accepted = event.accepted || event.promoted;
            match snippet_store(
                self.settings.audio.save_snippets,
                accepted,
                self.rejected_snippets,
            ) {
                SnippetStore::Policy => {}
                SnippetStore::Capped => {
                    // Counted and visible (A10).
                    self.snapshot.snippets_capped += 1;
                    self.mark_changed();
                }
                SnippetStore::Store => {
                    if !accepted {
                        self.rejected_snippets += 1;
                    }
                    self.snapshot.snippets_stored += 1;
                    self.pending_snippets.push(history::SnippetAttachment {
                        sound_event: event.id,
                        candidate_id,
                        accepted,
                        t_us: event.t_onset_us.unwrap_or(event.t_us),
                        rate,
                        pcm: pcm.as_ref().clone(),
                    });
                    self.mark_changed();
                }
            }
        }
    }
}
