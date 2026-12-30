//! Session data for storage that is not in the snapshot: engine runs and
//! pauses (docs/16 `phase`, `pause_interval`), rejected audio decisions
//! and audio snippets (docs/09 §5.3, §8; FR-SHOT-009), calibration
//! version changes (docs/10 §8; FR-CAL-015), and the `audio.env.v1` and
//! `sys.perf.v1` records (docs/16 §5.3; FR-DATA-003).

use super::{shots::DecisionAim, view::SoundSource, Actor, AudioMeta};
use crate::history;
use oosst_core::audio::{snippet_store, SnippetStore};
use oosst_core::session::PlanStep;
use oosst_core::stream::{AudioEnvRecord, SysPerfRecord, Timed};
use serde_json::json;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// Snippets that wait for their sound event.
const UNMATCHED_SNIPPETS: usize = 16;
/// A snippet whose decision is not logged within this time is dropped.
const UNMATCHED_TTL: Duration = Duration::from_secs(10);

/// The `sys.perf.v1` drop counter: camera drops since the session start
/// (docs/16 §5.3). A restarted camera pipeline sets its counter to zero.
#[derive(Clone, Debug, Default)]
pub(crate) struct PerfDrops {
    session_id: Option<String>,
    last_total: Option<u64>,
    sum: u64,
}

impl PerfDrops {
    /// Adds the cumulative pipeline counter of one record of `session_id`
    /// and returns the drops since the session start.
    fn add(&mut self, session_id: Option<&str>, total: Option<u64>) -> u64 {
        if self.session_id.as_deref() != session_id {
            // Drops before the session start do not count.
            *self = Self {
                session_id: session_id.map(str::to_owned),
                last_total: total,
                sum: 0,
            };
        }
        if let Some(total) = total {
            let last = self.last_total.unwrap_or(0);
            self.sum += if total >= last { total - last } else { total };
            self.last_total = Some(total);
        }
        self.sum
    }
}

impl Actor {
    /// True while the session stores stream records.
    pub(super) fn stores_streams(&self) -> bool {
        let open = matches!(self.snapshot.status.as_str(), "created" | "running");
        self.recording && self.engine.is_some() && open
    }

    /// The session time of a stream record at `at`, while the session
    /// records (status `created` or `running`).
    fn stream_time(&self, at: Instant) -> Option<i64> {
        self.clock_origin
            .filter(|origin| at >= *origin && self.stores_streams())
            .and_then(|_| self.session_time(at))
    }

    /// Keeps `audio.env.v1` records for the next commit (FR-DATA-003).
    pub(crate) fn audio_envelope(&mut self, records: Vec<(Instant, AudioEnvRecord)>) {
        for (at, record) in records {
            if let Some(t_us) = self.stream_time(at) {
                self.pending_streams.audio_env.push(Timed { t_us, record });
            }
        }
    }

    /// Keeps one `sys.perf.v1` record for the next commit (FR-DATA-003).
    pub(crate) fn perf_record(
        &mut self,
        at: Instant,
        mut record: SysPerfRecord,
        drops_total: Option<u64>,
    ) {
        let Some(t_us) = self.stream_time(at) else {
            return;
        };
        record.drop = self
            .perf_drops
            .add(self.snapshot.session_id.as_deref(), drops_total);
        self.pending_streams.perf.push(Timed { t_us, record });
    }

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

    /// The preset document that the engine runs, for
    /// `session.mode_preset_json` (FR-MOD-005).
    pub(crate) fn preset_json(&self) -> Option<String> {
        let engine = self.engine.as_ref()?;
        match serde_json::to_string(&engine.preset) {
            Ok(text) => Some(text),
            Err(error) => {
                tracing::warn!(%error, "preset copy not serialised");
                None
            }
        }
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
        // docs/09 §5.3: the event keeps the aim at its time for a promote.
        let aim = meta.aim.map(|trigger| DecisionAim {
            x_mm: trigger.aim.x_mm,
            y_mm: trigger.aim.y_mm,
            pos_approx: trigger.pos_approx,
            interp: trigger.interp,
            zero: Some(trigger.zero),
        });
        self.pending_audio = Some(meta);
        self.log_decision(
            t_us,
            SoundSource::Audio,
            Some(reason),
            message,
            None,
            aim.as_ref(),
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
            self.count_dropped_snippet();
        }
        self.match_snippets();
    }

    /// Counts a snippet that found no decision in time, visible to each
    /// client (A10). Only a camera session that runs or is paused logs the
    /// decisions of all sounds. At another time the sound belongs to no
    /// session, so the session loses no snippet. The actor thus does not
    /// write an ended session again for each sound in the room, and the hub
    /// does not get that session again.
    fn count_dropped_snippet(&mut self) {
        let logs_sounds = self.snapshot.input_mode == "camera"
            && matches!(self.snapshot.status.as_str(), "running" | "paused");
        if !logs_sounds {
            return;
        }
        self.snapshot.snippets_dropped += 1;
        self.mark_changed();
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
                    self.count_dropped_snippet();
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
