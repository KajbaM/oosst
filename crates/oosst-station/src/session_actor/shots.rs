//! Shot decisions through the core engine (FR-SES-003/005/006, FR-PAR-008,
//! FR-SHOT-006, FR-TRK-004, FR-SCO-006).
//!
//! Every decision (simulator, camera, audio) runs the same order:
//! 1. the engine's session gate (G1 and the out-of-window policy) on a copy
//!    of the state, so a paused or preview session rejects with the
//!    engine's reason even when no aim is available;
//! 2. the station gates (aim available, re-arm latch, `not_aiming`);
//! 3. scoring with the effective projectile and the engine `Shot` input.
//!
//! Accepted and rejected decisions are logged as sound events (A10) and
//! published on the `sound` channel; created shots go out as `shot.created`,
//! engine renumbering and follow-through as `shot.updated`, MPI-dependent
//! metric changes as one `shot.metrics_patch`.

use super::view::{ShotInterp, ShotView, SoundEventView, SoundSource};
use super::{Actor, PendingShot, SOUND_EVENT_LIMIT};
use crate::camera;
use oosst_core::session::{
    Command as EngineCommand, Effect, RejectReason, SessionEvent, Shot, ShotInput, ShotScore,
};
use oosst_core::trace::{post_shot_us, TracePoint};
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The samples before the control window C that the actor keeps for each
/// shot (`shot_points`). The patch reads W[-C, 0] only, so 0.5 s more is
/// enough, and a long session stays small (NFR-REL-002).
pub(super) const PATCH_MARGIN_US: i64 = 500_000;

/// An aim for a decision, or the station reason it is missing.
pub(crate) struct DecisionAim {
    pub x_mm: f64,
    pub y_mm: f64,
    pub pos_approx: bool,
    /// The interpolation record (docs/09 §7 step 5).
    pub interp: Option<ShotInterp>,
    /// The zero in the position. The simulator and a shot without a camera
    /// decision do not have it.
    pub zero: Option<oosst_core::AimPosition>,
}

fn reason_code(reason: RejectReason) -> String {
    json!(reason).as_str().unwrap_or("rejected").to_owned()
}

impl Actor {
    /// The shots of a full series for a shot in the phase `phase_index` and
    /// the window `window_index` of the preset.
    fn full_series(&self, phase_index: usize, window_index: Option<u32>) -> Option<u32> {
        let phase = self.engine.as_ref()?.preset.phases.get(phase_index)?;
        phase.full_series(window_index)
    }

    /// The engine's verdict on a shot at `t_us` without changing the state.
    fn engine_gate(&self, t_us: i64) -> Result<(), RejectReason> {
        let Some(engine) = self.engine.as_ref() else {
            return Err(RejectReason::NoSession);
        };
        let probe = SessionEvent::new(
            t_us,
            EngineCommand::Shot(ShotInput {
                score: None,
                position_mm: None,
            }),
        );
        let effects = engine.clone().apply_mut(&probe).unwrap_or_default();
        match effects.iter().find_map(|effect| match effect {
            Effect::ShotRejected { reason, .. } => Some(*reason),
            _ => None,
        }) {
            Some(reason) => Err(reason),
            None => Ok(()),
        }
    }

    /// The series (run, kind, `series_index`) that the engine gives a shot
    /// now, from a trial shot on a copy of the engine (docs/12 §4). `None`
    /// when the engine refuses a shot now.
    pub(super) fn next_shot_series(&self) -> Option<oosst_core::session_stats::SeriesKey> {
        let probe = SessionEvent::new(
            self.clock_us,
            EngineCommand::Shot(ShotInput {
                score: None,
                position_mm: None,
            }),
        );
        let effects = self.engine.clone()?.apply_mut(&probe).ok()?;
        effects.iter().find_map(|effect| match effect {
            Effect::ShotCreated { shot } => {
                Some((Some(shot.run), Some(shot.kind), shot.series_index))
            }
            _ => None,
        })
    }

    fn record_engine_rejection(&mut self, t_us: i64) {
        if let Some(engine) = self.engine.as_mut() {
            let event = SessionEvent::new(
                t_us,
                EngineCommand::Shot(ShotInput {
                    score: None,
                    position_mm: None,
                }),
            );
            if let Ok(effects) = engine.apply_mut(&event) {
                self.apply_effects(effects);
            }
        }
    }

    /// The onset of an audio decision on the session clock.
    fn onset_us(&self, meta: &super::AudioMeta) -> Option<i64> {
        self.clock_origin
            .filter(|origin| meta.onset_at >= *origin)
            .and_then(|_| self.session_time(meta.onset_at))
    }

    /// Logs a decision (A10) and publishes it on the `sound` channel.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn log_decision(
        &mut self,
        t_us: i64,
        source: SoundSource,
        reason: Option<String>,
        message: String,
        shot_id: Option<u32>,
        aim: Option<&DecisionAim>,
    ) -> u64 {
        let id = self.next_sound_event;
        self.next_sound_event += 1;
        // The only place that counts: the engine and the station gates
        // refuse with the same reasons (A10, docs/12 §8).
        if let Some(reason) = reason.as_ref() {
            *self.snapshot.rejections.entry(reason.clone()).or_insert(0) += 1;
        }
        let audio = if source == SoundSource::Audio {
            self.pending_audio.take()
        } else {
            None
        };
        let event = SoundEventView {
            id,
            t_us,
            source,
            accepted: reason.is_none(),
            reason,
            message,
            shot_id,
            x_mm: aim.map(|a| a.x_mm),
            y_mm: aim.map(|a| a.y_mm),
            pos_approx: aim.is_some_and(|a| a.pos_approx),
            interp: aim.and_then(|a| a.interp),
            promoted: false,
            t_onset_us: audio.as_ref().and_then(|meta| self.onset_us(meta)),
            av_offset_us: audio.as_ref().map(|meta| meta.av_offset_us),
            candidate_id: audio.as_ref().map(|meta| meta.candidate_id),
            features: audio.as_ref().map(|meta| meta.features.clone()),
            similarity: audio.as_ref().and_then(|meta| meta.similarity),
            fire_kind: audio
                .as_ref()
                .and_then(|meta| meta.label.map(|label| label.kind)),
            fire_mode: audio.as_ref().and_then(|meta| meta.fire_mode),
            similarity_dry: audio
                .as_ref()
                .and_then(|meta| meta.label.and_then(|label| label.similarity_dry)),
            similarity_live: audio
                .as_ref()
                .and_then(|meta| meta.label.and_then(|label| label.similarity_live)),
            envelope: None,
            gate_input: audio.as_ref().and_then(|meta| meta.gate_input),
            gate_reason: audio.as_ref().and_then(|meta| meta.gate_reason),
        };
        // The decider sends the envelope of each audio decision later.
        self.publish_sound(&event, audio.is_some());
        self.snapshot.sound_events.push(event);
        let excess = self
            .snapshot
            .sound_events
            .len()
            .saturating_sub(SOUND_EVENT_LIMIT);
        self.snapshot.sound_events.drain(..excess);
        self.mark_changed();
        if !self.unmatched_snippets.is_empty() {
            self.match_snippets();
        }
        id
    }

    /// Runs one shot decision at `t_us` (see the module doc). Returns the
    /// created shot id or the rejection message.
    pub(crate) fn decide_shot(
        &mut self,
        t_us: i64,
        source: SoundSource,
        aim: Result<DecisionAim, String>,
        timing_approx: bool,
    ) -> Result<u32, String> {
        if self.engine.is_none() {
            return Err("No session is active".to_owned());
        }
        if let Err(reason) = self.engine_gate(t_us) {
            let code = reason_code(reason);
            let message = match reason {
                RejectReason::Paused => "Session is paused".to_owned(),
                RejectReason::Preview => "Preview mode: shots are not registered".to_owned(),
                RejectReason::NoSession => "The session is not running".to_owned(),
                RejectReason::PhaseClosed => "The current phase does not accept shots".to_owned(),
                RejectReason::OutOfWindow => "No shooting window is open".to_owned(),
            };
            let aim = aim.ok();
            // The rejection is an engine input too: the engine counts it
            // (summary.rejected) and the event log can replay it.
            self.record_engine_rejection(t_us);
            self.log_decision(
                t_us,
                source,
                Some(code.clone()),
                message.clone(),
                None,
                aim.as_ref(),
            );
            return Err(format!("Shot rejected ({code}): {message}"));
        }
        let aim = match aim {
            Ok(aim) => aim,
            Err(message) => {
                self.log_decision(
                    t_us,
                    source,
                    Some("not_aiming".into()),
                    message.clone(),
                    None,
                    None,
                );
                return Err(message);
            }
        };
        // The tracking stopped with the session. The shot belongs to the
        // aiming run at its time, one shot for each run (docs/12 §4), or
        // more in a rapid-fire window (FR-TRK-006).
        let ended = self
            .engine
            .as_ref()
            .is_some_and(|engine| engine.status == oosst_core::session::SessionStatus::Ended);
        let last_run = if ended {
            let rapid = self.rapid_window(t_us).is_some();
            self.aiming_run(t_us).filter(|run| {
                rapid
                    || !self.snapshot.shots.iter().any(|shot| {
                        shot.episode_start_us == run.start_us
                            && shot.status != oosst_core::session::ShotStatus::Deleted
                    })
            })
        } else {
            None
        };
        if !ended && self.trace_gate.is_empty() {
            self.aim_seq += 1;
            let seq = self.aim_seq;
            self.trace_gate.push(aim.x_mm, aim.y_mm, t_us, seq);
            self.record_trace_point();
            self.emit_aim(t_us, seq, aim.x_mm, aim.y_mm);
        }
        if last_run.is_none() && !self.trace_gate.can_shoot_at(t_us) {
            let message = "Move aim outside the target and return before the next shot".to_owned();
            self.log_decision(
                t_us,
                source,
                Some("not_aiming".into()),
                message.clone(),
                None,
                Some(&aim),
            );
            return Err(message);
        }
        let event_id = self.next_sound_event;
        let id = self.create_shot(
            t_us,
            &aim,
            timing_approx,
            Some(event_id),
            crate::history::source_name(source),
            last_run,
        )?;
        self.log_decision(
            t_us,
            source,
            None,
            "shot recorded".into(),
            Some(id),
            Some(&aim),
        );
        if ended {
            self.complete_followthrough_at_end();
        }
        Ok(id)
    }

    /// The rapid-fire window of a shot at `t_us` (FR-TRK-006).
    pub(super) fn rapid_window(&self, t_us: i64) -> Option<oosst_core::session::RapidWindow> {
        let max_shot_us = i64::from(self.settings.trace.rapid_fire_shot_s) * 1_000_000;
        self.engine.as_ref()?.rapid_window(t_us, max_shot_us)
    }

    /// The aiming run at `t_us`, or the newest run that ended not more than
    /// `trace.trace_gap_ms` before it (FR-TRK-002).
    fn aiming_run(&self, t_us: i64) -> Option<super::RunSpan> {
        let trace_gap_us = i64::from(self.settings.trace.trace_gap_ms) * 1_000;
        self.runs
            .iter()
            .rev()
            .find(|run| run.start_us <= t_us)
            .filter(|run| t_us - run.last_us <= trace_gap_us)
            .copied()
    }

    /// The face of a shot at `t_us`: the target of the phase at that time,
    /// also when a target change came before the decision (docs/12 §3.4).
    pub(super) fn face_at(&self, t_us: i64) -> Option<&Arc<oosst_core::Target>> {
        self.engine
            .as_ref()
            .and_then(|engine| engine.target_at(t_us))
            .and_then(|id| self.faces.get(id))
            .or(self.target.as_ref())
    }

    /// Scores and submits an accepted decision to the engine. The live-trace
    /// shot latch applies to all sources except `promoted` events. `run` is
    /// the aiming run of a promoted shot (FR-TRK-002): it gives the trace
    /// start, the episode and the metric samples. Without `run`, the shot
    /// takes them from the live trace and the open episode.
    #[allow(clippy::too_many_arguments)]
    fn create_shot(
        &mut self,
        t_us: i64,
        aim: &DecisionAim,
        timing_approx: bool,
        sound_event_id: Option<u64>,
        source: &'static str,
        run: Option<super::RunSpan>,
    ) -> Result<u32, String> {
        let latch = source != "promoted";
        let target = self.face_at(t_us).ok_or("No target is selected")?;
        // The face has the effective projectile (FR-SCO-006).
        let projectile = target.default_projectile_diameter_mm;
        let score = oosst_core::score_shot(target, aim.x_mm, aim.y_mm, projectile)
            .map_err(|error| format!("Could not score shot: {error:?}"))?;
        // A rapid-fire window with a shot left after this one keeps the
        // trace open for it. The decision of a shot at the end of the window
        // comes later than the shot (FR-TRK-006).
        let more_shots_until_us = self
            .rapid_window(t_us)
            .filter(|window| latch && window.shots_left > 1)
            .map(|window| window.end_us + oosst_core::trace::SHOT_DECISION_US);
        if latch {
            self.trace_gate.shot_in_window(t_us, more_shots_until_us);
        }
        let id = self.engine.as_ref().map_or(0, |e| e.shots.len() as u32);
        let previous_us = self.previous_shot_us(t_us);
        // The fire mode (FR-SHOT-015), the onset and the A/V offset of the
        // decision: the pending audio decision, or the stored event of a
        // promoted shot.
        let (fire_mode, t_onset_us, av_offset_us) = if source == "audio" {
            self.pending_audio
                .as_ref()
                .map_or((None, None, None), |meta| {
                    let offset = Some(meta.av_offset_us);
                    (meta.fire_mode, self.onset_us(meta), offset)
                })
        } else {
            sound_event_id
                .and_then(|id| self.snapshot.sound_events.iter().find(|e| e.id == id))
                .map_or((None, None, None), |event| {
                    (event.fire_mode, event.t_onset_us, event.av_offset_us)
                })
        };
        let mut changes = Vec::new();
        let (episode_start_us, episode_id, metrics) = if let Some(run) = run {
            let end_us = run.last_us.min(t_us + post_shot_us());
            let points = self.run_samples(run.start_us, end_us);
            let valid = points.len() as u64;
            let attached = self.episodes.as_mut().map(|tracker| {
                tracker.attach_promoted(
                    id,
                    t_us,
                    run.episode_id,
                    (run.start_us, run.last_us),
                    valid,
                )
            });
            let episode_id = attached.and_then(|(episode_id, new)| {
                changes = new;
                episode_id
            });
            let metrics = self.metrics_for(
                id,
                &points,
                t_us,
                aim.x_mm,
                aim.y_mm,
                score.score_int,
                score.score_tenths,
                score.inner_ten,
                previous_us,
                fire_mode,
            );
            (run.start_us, episode_id, metrics)
        } else {
            let episode_id = self
                .episodes
                .as_mut()
                .and_then(|e| e.shot(id, t_us, more_shots_until_us));
            // A promoted shot without a run keeps its own time as the start.
            let episode_start_us = self
                .trace_gate
                .episode_start_us()
                .filter(|start| latch && *start <= t_us)
                .unwrap_or(t_us);
            let metrics = self.compute_metrics(
                id,
                t_us,
                (aim.x_mm, aim.y_mm),
                &score,
                previous_us,
                fire_mode,
            );
            (episode_start_us, episode_id, metrics)
        };
        let input = ShotInput {
            score: Some(ShotScore::from(&score)),
            position_mm: Some([aim.x_mm, aim.y_mm]),
        };
        self.pending_shot = Some(PendingShot {
            x_mm: aim.x_mm,
            y_mm: aim.y_mm,
            score,
            pos_approx: aim.pos_approx,
            interp: aim.interp,
            zero: aim.zero,
            timing_approx,
            episode_start_us,
            episode_id,
            sound_event_id,
            metrics,
            source,
            fire_mode,
            t_onset_us,
            av_offset_us,
        });
        let engine = self.engine.as_mut().ok_or("No session is active")?;
        let effects = engine
            .apply_mut(&SessionEvent::new(t_us, EngineCommand::Shot(input)))
            .map_err(|error| error.to_string())?;
        if let Some(reason) = effects.iter().find_map(|effect| match effect {
            Effect::ShotRejected { reason, .. } => Some(*reason),
            _ => None,
        }) {
            self.pending_shot = None;
            return Err(format!("Shot rejected ({})", reason_code(reason)));
        }
        self.apply_effects(effects);
        self.emit_episode_changes(changes);
        self.mark_changed();
        self.want_metrics_patch();
        Ok(id)
    }

    /// The recorded samples of the run that starts at `start_us`, up to
    /// `to_us`: from the live trace when it is that run, else from the point
    /// ring (FR-TRK-002). The aiming time reads the whole run, not only the
    /// control time (FR-MET-001, docs/11 §2.1).
    pub(super) fn run_samples(&self, start_us: i64, to_us: i64) -> Vec<TracePoint> {
        let in_range = |p: &TracePoint| p.t_us >= start_us && p.t_us <= to_us;
        if self.trace_gate.episode_start_us() == Some(start_us) {
            return self
                .trace_gate
                .points()
                .into_iter()
                .filter(in_range)
                .collect();
        }
        self.run_points
            .iter()
            .filter(|recorded| recorded.episode_start_us == start_us)
            .map(|recorded| recorded.point)
            .filter(in_range)
            .collect()
    }

    /// `shot.created` right after the decision (docs/17 §3.6).
    pub(crate) fn on_shot_created(&mut self, shot: &Shot) {
        let Some(pending) = self.pending_shot.take() else {
            tracing::warn!(
                id = shot.id.0,
                "engine created a shot without station context"
            );
            return;
        };
        let mut view = ShotView {
            delay_us: None,
            id: shot.id.0,
            episode_start_us: pending.episode_start_us,
            t_us: shot.t_us,
            timing_approx: pending.timing_approx,
            number: shot.id.0 as usize + 1,
            x_mm: pending.x_mm,
            y_mm: pending.y_mm,
            score_int: pending.score.score_int,
            score_tenths: pending.score.score_tenths,
            inner_ten: pending.score.inner_ten,
            pos_approx: pending.pos_approx,
            interp: pending.interp,
            kind: shot.kind,
            status: shot.status,
            out_of_window: shot.out_of_window,
            display_number: shot.number,
            series_index: shot.series_index,
            number_in_series: shot.number_in_series,
            series_size: self.full_series(shot.phase_index, shot.window_index),
            phase_index: shot.phase_index,
            window_index: shot.window_index,
            counted_int: shot.counted_int,
            counted_tenths: shot.counted_tenths,
            target_id: shot.target_id.clone(),
            episode_id: pending.episode_id,
            sound_event_id: pending.sound_event_id,
            metrics: pending.metrics,
            followthrough_complete: false,
            run: None,
            source: Some(pending.source.to_owned()),
            fire_mode: pending.fire_mode,
            t_onset_us: pending.t_onset_us,
            av_offset_us: pending.av_offset_us,
        };
        view.apply_engine(shot);
        self.offer_hole_shot(&view, pending.zero);
        // Shots are kept in time order (late and promoted decisions).
        let index = self
            .snapshot
            .shots
            .partition_point(|other| (other.t_us, other.id) <= (view.t_us, view.id));
        self.snapshot.shots.insert(index, Arc::new(view));
        self.emit_shot_record("shot.created", shot.t_us, index);
        self.wizard_shot(shot.kind, pending.x_mm, pending.y_mm);
    }

    /// `shot.updated` with the full record after an engine change.
    pub(crate) fn on_shot_updated(&mut self, shot: &Shot) {
        let Some(index) = self.snapshot.shots.iter().position(|v| v.id == shot.id.0) else {
            return;
        };
        Arc::make_mut(&mut self.snapshot.shots[index]).apply_engine(shot);
        let t_us = self.clock_us;
        self.emit_shot_record("shot.updated", t_us, index);
    }

    pub(super) fn previous_shot_us(&self, t_us: i64) -> Option<i64> {
        super::view::previous_shot_us(&self.snapshot.shots, t_us)
    }

    /// `shot.promote` (docs/09 §5.3): a rejected decision becomes a shot at
    /// its own time and aim. Station gates are overridden; the engine's
    /// session rules (pause, preview, reject policy) still apply. The shot
    /// gets the aiming run that contains its time, or the latest run that
    /// ended not more than `trace.trace_gap_ms` before it (FR-TRK-002).
    pub(crate) fn promote(&mut self, sound_event_id: u64) -> Result<(), String> {
        let event = self
            .snapshot
            .sound_events
            .iter()
            .find(|event| event.id == sound_event_id)
            .cloned()
            .ok_or_else(|| format!("Unknown sound event {sound_event_id}"))?;
        if event.reason.as_deref() == Some(oosst_core::audio::RejectReason::ManualReject.as_str()) {
            return self.promote_manual_reject(&event);
        }
        if event.accepted || event.promoted {
            return Err("Only a rejected event can be promoted".to_owned());
        }
        let (Some(x_mm), Some(y_mm)) = (event.x_mm, event.y_mm) else {
            return Err("The event has no aim position to score".to_owned());
        };
        if let Err(reason) = self.engine_gate(event.t_us) {
            return Err(format!(
                "Shot rejected ({}): the session rules refuse a shot at that time",
                reason_code(reason)
            ));
        }
        let aim = DecisionAim {
            x_mm,
            y_mm,
            pos_approx: event.pos_approx,
            interp: event.interp,
            zero: None,
        };
        let run = self.aiming_run(event.t_us);
        let id = self.create_shot(
            event.t_us,
            &aim,
            event.source != SoundSource::Simulator,
            Some(sound_event_id),
            "promoted",
            run,
        )?;
        self.change_sound_event(sound_event_id, |stored| {
            stored.promoted = true;
            stored.shot_id = Some(id);
            true
        });
        self.judge_sound(sound_event_id, true);
        // The live trace no longer has the samples of a late shot, and the
        // next shot gets a new previous shot (`live-metrics-consistency`).
        self.mark_metrics_stale(id);
        self.mark_next_shot_stale(event.t_us);
        Ok(())
    }

    pub(crate) fn record_camera_shot(&mut self, x_mm: f64, y_mm: f64) -> Result<(), String> {
        if self.snapshot.input_mode != "camera" {
            return Err("Choose Camera input when creating this session".to_owned());
        }
        self.refresh_clock();
        let t_us = self.clock_us;
        self.decide_shot(
            t_us,
            SoundSource::Camera,
            Ok(DecisionAim {
                x_mm,
                y_mm,
                pos_approx: false,
                interp: None,
                zero: None,
            }),
            true,
        )
        .map(|_| ())
    }

    /// A native-audio candidate with its interpolated aim (FR-SHOT-001).
    pub(crate) fn record_audio_shot(
        &mut self,
        at: Instant,
        aim: Result<camera::TriggerAim, String>,
    ) -> Result<(), String> {
        if self.snapshot.input_mode != "camera" || self.engine.is_none() {
            return Err("No running camera session".to_owned());
        }
        self.refresh_clock();
        // The trigger must be on this session's clock (A7).
        let Some(t_us) = self
            .clock_origin
            .filter(|origin| at >= *origin)
            .and_then(|_| self.session_time(at))
        else {
            return Err("Audio trigger predates this session".to_owned());
        };
        let aim = match self.accept_audio_after {
            Some(since) if at >= since + Duration::from_millis(300) => {
                aim.map(|trigger| DecisionAim {
                    x_mm: trigger.aim.x_mm,
                    y_mm: trigger.aim.y_mm,
                    pos_approx: trigger.pos_approx,
                    interp: trigger.interp,
                    zero: Some(trigger.zero),
                })
            }
            // Not yet 300 ms of tracking after start or resume (G4).
            _ => Err("Need 300 ms tracking after start or resume".to_owned()),
        };
        self.decide_shot(t_us, SoundSource::Audio, aim, true)
            .map(|_| ())
    }

    /// `sim.shot`: a manual simulated shot at the current session time.
    pub(crate) fn simulated_shot(&mut self) -> Result<(), String> {
        if self.snapshot.input_mode != "simulator" || self.engine.is_none() {
            return Err("Start a simulator session before firing a simulated shot".to_owned());
        }
        self.refresh_clock();
        let t_us = self.clock_us;
        // Automatic shots planned before a manual shot never fire after it.
        self.simulator_last_us = self.simulator_last_us.max(t_us);
        let aim = if self.simulator_tracking() {
            self.publish_simulator_aim_at(t_us)
                .map(|aim| DecisionAim {
                    x_mm: aim.x_mm,
                    y_mm: aim.y_mm,
                    pos_approx: false,
                    interp: None,
                    zero: None,
                })
                .ok_or_else(|| "No simulator target selected".to_owned())
        } else {
            Err("The simulator is not tracking".to_owned())
        };
        self.decide_shot(t_us, SoundSource::Simulator, aim, false)
            .map(|_| ())
    }
}
