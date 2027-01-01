//! Session lifecycle in the actor: `session.new` with a preset, commands
//! applied to the core engine, engine effects mapped onto the snapshot and
//! the `timer`/`state` channels (FR-SES-001/002/003/010, FR-SCO-005,
//! FR-MOD-001, docs/17 §3.5, §3.7).

use super::derived::status_name;
use super::episodes::{EpisodeChange, EpisodeConfig, EpisodeTracker};
use super::faces::{load_target, plan_targets};
use super::view::{unix_ms, AuditRecord, PhaseInfo, Snapshot};
use super::{Actor, CommandError, NewSessionSpec};
use crate::presets;
use oosst_core::geometry::InterpolationLimits;
use oosst_core::session::{
    self, Command as EngineCommand, Effect, SessionConfig, SessionEvent, SessionMetaPatch,
    SessionState, SessionStatus, ShotId, ShotKind,
};
use oosst_core::vision::{AimingConfig, EpisodeEndReason};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

/// `signal.cue` messages go out at least this far ahead (docs/17 §3.5).
const CUE_LEAD_US: i64 = 300_000;
/// `timer` channel rate (docs/17 §3.5: 4 Hz).
const TIMER_PERIOD_US: i64 = 250_000;

fn bool_arg(args: &Value, key: &str) -> Result<bool, String> {
    args.get(key)
        .and_then(Value::as_bool)
        .ok_or_else(|| format!("Argument {key} must be true or false"))
}

fn shot_arg(args: &Value) -> Result<ShotId, String> {
    args.get("shot_id")
        .and_then(Value::as_u64)
        .and_then(|id| u32::try_from(id).ok())
        .map(ShotId)
        .ok_or_else(|| "Argument shot_id must be a shot id".to_owned())
}

impl Actor {
    /// `session.new` (docs/17 §3.7, FR-SES-001): resolves the preset (default
    /// `session.default_preset`) and the projectile diameter (FR-SCO-006),
    /// keeps the shooter, equipment, discipline and fire mode, creates the
    /// engine state and, for `start: auto` presets, starts the first phase.
    pub fn new_session(&mut self, spec: NewSessionSpec) -> Result<(), String> {
        if matches!(self.snapshot.status.as_str(), "running" | "paused") {
            return Err("End the active session before creating another".to_owned());
        }
        if spec.input_mode != "simulator" && spec.input_mode != "camera" {
            return Err("Input mode must be simulator or camera".to_owned());
        }
        let preset_id = spec
            .preset_id
            .clone()
            .unwrap_or_else(|| self.settings.session.default_preset.clone());
        let preset = match spec.preset.clone() {
            Some(preset) => *preset,
            None => presets::built_in(&preset_id)?,
        };
        crate::target_data(&spec.target_id).ok_or_else(|| "Unknown target id".to_owned())?;
        let discipline = match spec.discipline_id.as_deref() {
            Some(id) => Some(
                crate::disciplines::get(id).ok_or_else(|| "Unknown discipline id".to_owned())?,
            ),
            None => None,
        };
        let session_id = uuid::Uuid::now_v7();
        let seed = session_id.as_u64_pair().1;
        let (engine, effects) = SessionState::new(
            preset,
            &self.settings.session,
            SessionConfig {
                created_us: 0,
                target_id: spec.target_id.clone(),
                seed,
            },
        )
        .map_err(|error| error.to_string())?;
        // The first phase's target takes precedence (docs/12 §3.1).
        let target_id = engine.current_target_id.clone();
        let target = load_target(&target_id)?;
        let plan_targets = plan_targets(&engine)?;
        let mut trace_gate = oosst_core::trace::LiveTrace::default();
        trace_gate.set_gap_break_us(self.gap_break_us);
        trace_gate.set_settings(self.trace_settings)?;
        // From here on, no step fails: a refused session changes nothing.
        // The new session replaces this one. A pending discard commits now,
        // and a session that never started is cancelled (docs/12 §2).
        if matches!(self.snapshot.status.as_str(), "discarded" | "created") {
            if let Some(id) = self.snapshot.session_id.take() {
                self.pending_deletes.push(id);
            }
        }
        let sources = oosst_core::targets::ProjectileSources {
            discipline_mm: discipline.map(|discipline| discipline.projectile_diameter_mm),
            equipment_mm: spec.equipment_projectile_mm,
            session_mm: spec.projectile_mm,
        };
        let projectile_mm = oosst_core::targets::effective_projectile_mm(&target, sources);
        self.projectile_sources = sources;
        self.trace_gate = trace_gate;
        self.trace_gate
            .set_trace_gap_us(Some(i64::from(self.settings.trace.trace_gap_ms) * 1_000));
        self.trace_gate
            .set_post_shot_us(Some(i64::from(self.settings.trace.post_shot_ms) * 1_000));
        self.trace_gate.configure_target(&target);
        self.faces.clear();
        self.set_face(target.with_projectile(Some(projectile_mm)));
        self.episodes = Some(EpisodeTracker::new(self.episode_config(&spec.input_mode)));
        self.snapshot = Snapshot {
            session_id: Some(session_id.to_string()),
            status: "created".to_owned(),
            title: spec.title,
            target_id,
            plan_targets,
            input_mode: spec.input_mode,
            preset_id: Some(engine.preset.id.clone()),
            preset_name: Some(engine.preset.name.clone()),
            phases: engine
                .preset
                .phases
                .iter()
                .map(|phase| PhaseInfo {
                    label: phase.label.clone(),
                    kind: Some(phase.kind),
                    shot_kind: phase.shot_kind,
                })
                .collect(),
            projectile_mm: Some(projectile_mm),
            metric_settings: Some(oosst_core::metrics::MetricSettings::from_settings(
                &self.settings,
            )),
            shooter_id: spec.shooter_id,
            shooter_name: spec.shooter_name,
            equipment_id: spec.equipment_id,
            discipline_id: spec.discipline_id,
            notes: spec.notes,
            tags: spec.tags,
            conditions: spec.conditions,
            ..Snapshot::default()
        };
        self.engine = Some(engine);
        let origin = Instant::now();
        self.clock_origin = Some(origin);
        self.last_rapid_until = None;
        self.verdicts = Arc::default();
        // A scripted scenario runs on session time (docs/19 §4.5).
        if let Some(simulator) = &self.simulator {
            simulator.set_script_origin(origin);
        }
        self.clock_us = 0;
        self.newest_camera_at = None;
        self.last_aim_us = 0;
        self.pending_shifts.clear();
        self.pending_shot = None;
        self.drift = Default::default();
        self.shot_points.clear();
        self.patch_keys.clear();
        self.announced_cues.clear();
        self.last_timer_us = i64::MIN;
        self.accept_audio_after = None;
        self.aim_seq = 0;
        self.camera_counts = crate::diagnostics::CameraSampleCounts::default();
        self.camera_loss_reported = false;
        self.camera_absent_since_us = None;
        self.camera_provisional = None;
        self.camera_confirmed = None;
        self.simulator_ticks = 0;
        self.simulator_last_us = 0;
        self.simulator_skipped_shots = 0;
        self.recorded_points.clear();
        self.recorded_frames.clear();
        self.runs.clear();
        self.run_points.clear();
        self.unmatched_snippets.clear();
        self.rejected_snippets = 0;
        self.calibration_version = None;
        self.calibration_event_us = None;
        self.pending_calibration_events.clear();
        self.raw_frame = None;
        self.drop_wizard();
        self.wizard_used = false;
        self.apply_effects(effects);
        self.mark_changed();
        Ok(())
    }

    fn episode_config(&self, input_mode: &str) -> EpisodeConfig {
        let trace = &self.settings.trace;
        // Simulator samples arrive at the 30 Hz actor tick; camera rates
        // vary, so the conservative 30 fps period resolves `auto`.
        let period_us = if input_mode == "simulator" {
            33_333
        } else {
            10_000
        };
        let gap_break_us = self.gap_break_us.unwrap_or_else(|| {
            InterpolationLimits::resolve(trace, period_us)
                .map_or(40_000, |limits| limits.gap_break_us)
        });
        EpisodeConfig {
            aiming: AimingConfig::from_settings(&self.settings.tracking, trace, gap_break_us),
            min_duration_us: i64::from(trace.trace_min_duration_ms) * 1_000,
            post_shot_us: i64::from(trace.post_shot_ms) * 1_000,
            store_nonshot: trace.store_nonshot,
        }
    }

    /// A session command (docs/17 §3.7 names) applied to the engine at the
    /// current session time. The error has the docs/17 §3.7 rejection code.
    pub fn action(&mut self, name: &str, args: &Value) -> Result<(), CommandError> {
        self.refresh_clock();
        let command = match name {
            "session.start" => EngineCommand::Start,
            "session.cancel" => EngineCommand::Cancel,
            "session.pause" => EngineCommand::Pause,
            "session.resume" => EngineCommand::Resume,
            "session.end" => EngineCommand::End,
            "session.preview" => EngineCommand::SetPreview {
                on: bool_arg(args, "on").map_err(CommandError::args)?,
            },
            "session.sighter" => EngineCommand::SetSighter {
                on: bool_arg(args, "on").map_err(CommandError::args)?,
            },
            "session.phase.next" => EngineCommand::NextPhase,
            "session.discard" => EngineCommand::Discard {
                confirm: bool_arg(args, "confirm").map_err(CommandError::args)?,
            },
            "session.discard.undo" => EngineCommand::UndoDiscard,
            "timer.skip" => EngineCommand::Skip,
            "timer.extend" => {
                let seconds = args
                    .get("seconds")
                    .and_then(Value::as_f64)
                    .filter(|s| s.is_finite() && *s > 0.0)
                    .ok_or_else(|| {
                        CommandError::args("Argument seconds must be a positive number")
                    })?;
                EngineCommand::Extend {
                    added_us: (seconds * 1e6) as i64,
                }
            }
            "target.confirm" => EngineCommand::ConfirmTargetSwap,
            "shot.undo" => EngineCommand::Undo,
            "shot.delete" => EngineCommand::Delete {
                shot_id: shot_arg(args).map_err(CommandError::args)?,
            },
            "shot.restore" => EngineCommand::Restore {
                shot_id: shot_arg(args).map_err(CommandError::args)?,
            },
            "shot.exclude" => EngineCommand::Exclude {
                shot_id: shot_arg(args).map_err(CommandError::args)?,
            },
            "shot.include" => EngineCommand::Include {
                shot_id: shot_arg(args).map_err(CommandError::args)?,
            },
            "shot.set_kind" => EngineCommand::ChangeKind {
                shot_id: shot_arg(args).map_err(CommandError::args)?,
                kind: serde_json::from_value::<ShotKind>(
                    args.get("kind").cloned().unwrap_or_default(),
                )
                .map_err(|_| {
                    CommandError::args(
                        "Argument kind must be match, sighter, practice or calibration",
                    )
                })?,
            },
            "shot.promote" => {
                let id = args
                    .get("sound_event_id")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| {
                        CommandError::args("Argument sound_event_id must be an event id")
                    })?;
                return self.promote(id).map_err(CommandError::state);
            }
            "sim.shot" => return self.simulated_shot().map_err(CommandError::state),
            "session.update" => return self.update_meta(args),
            _ => {
                return Err(CommandError::new(
                    "unknown_command",
                    format!("Unknown session command {name}"),
                ))
            }
        };
        // FR-MOD-008: Confirm needs a scale for the new target. Skip always
        // continues, with a counted warning.
        let unscaled = self.swap_without_scale();
        if matches!(command, EngineCommand::ConfirmTargetSwap) && unscaled.is_some() {
            return Err(CommandError::state(
                "The new target has no scale. Lock the camera scale for it, or skip the break",
            ));
        }
        let skip = matches!(command, EngineCommand::Skip);
        self.try_command(command)?;
        if let Some(target_id) = unscaled.filter(|_| skip) {
            self.warn_swap_skip(target_id);
        }
        Ok(())
    }

    /// `session.update` (FR-SES-008): changes the title, notes, tags and
    /// conditions of the session that the actor holds. A field that the
    /// args do not give keeps its value.
    pub(crate) fn update_meta(&mut self, args: &Value) -> Result<(), CommandError> {
        let args = if args.is_null() { &json!({}) } else { args };
        let patch = SessionMetaPatch::deserialize(args)
            .map_err(|error| CommandError::args(error.to_string()))?;
        self.set_meta(patch.into())
    }

    /// Applies a metadata change that the core validator accepts.
    pub(crate) fn set_meta(
        &mut self,
        update: crate::history::metadata::MetaUpdate,
    ) -> Result<(), CommandError> {
        if self.snapshot.session_id.is_none() || self.snapshot.status == "discarded" {
            return Err(CommandError::state("No session is active"));
        }
        update.meta.validate().map_err(CommandError::meta)?;
        update.apply(&mut self.snapshot);
        self.mark_changed();
        Ok(())
    }

    pub(crate) fn apply_command(&mut self, command: EngineCommand) -> Result<(), String> {
        self.try_command(command).map_err(|error| error.message)
    }

    /// Applies an engine command. The error code comes from the engine
    /// error (docs/17 §3.7).
    fn try_command(&mut self, command: EngineCommand) -> Result<(), CommandError> {
        use oosst_core::session::SessionError;
        // The samples from before a pause or the end belong to the session.
        self.take_sensors();
        let t_us = self.clock_us;
        // A shot edit that changes which shots count changes `interval_s`
        // of the next shot (Q-MET-5, `live-metrics-consistency`). A shot of
        // the kind `calibration` does not count.
        let edited = match &command {
            EngineCommand::Delete { shot_id }
            | EngineCommand::Restore { shot_id }
            | EngineCommand::Exclude { shot_id }
            | EngineCommand::Include { shot_id }
            | EngineCommand::ChangeKind { shot_id, .. } => Some(shot_id.0),
            _ => None,
        };
        let engine = self
            .engine
            .as_mut()
            .ok_or_else(|| CommandError::state("No session is active"))?;
        let effects = engine
            .apply_mut(&SessionEvent::new(t_us, command))
            .map_err(|error| {
                let code = match error {
                    SessionError::UnknownShot(_) => "not_found",
                    SessionError::DiscardNotConfirmed | SessionError::InvalidExtension => {
                        "invalid_args"
                    }
                    _ => "invalid_state",
                };
                CommandError::new(code, error.to_string())
            })?;
        self.apply_effects(effects);
        self.mark_changed();
        let edited = edited.and_then(|id| self.snapshot.shots.iter().find(|shot| shot.id == id));
        if let Some((id, shot_t_us, counts)) =
            edited.map(|shot| (shot.id, shot.t_us, shot.counts_in_results()))
        {
            self.mark_next_shot_stale(shot_t_us);
            // The shot before a restored shot can be another one now.
            if counts {
                self.mark_metrics_stale(id);
            }
        }
        Ok(())
    }

    /// Advances the engine to the session clock (windows, phases, discard
    /// commit, FR-MOD-001) and sends due `timer` updates and cues.
    pub(crate) fn tick_engine(&mut self) {
        let now = self.clock_us;
        let Some(engine) = self.engine.as_mut() else {
            return;
        };
        match engine.tick_mut(now) {
            Ok(effects) if !effects.is_empty() => {
                self.apply_effects(effects);
                self.mark_changed();
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(%error, "session engine tick refused"),
        }
        self.announce_cues();
        if now.saturating_sub(self.last_timer_us) >= TIMER_PERIOD_US {
            self.last_timer_us = now;
            if let Some(engine) = self.engine.as_ref() {
                let view = session::timer_view(engine);
                if view.step.is_some() {
                    self.emit("timer", "timer", now, json!(view));
                }
            }
        }
    }

    /// `signal.cue` ≥ 200 ms before the cue time (docs/17 §3.5, FR-MOD-004).
    fn announce_cues(&mut self) {
        let Some(engine) = self.engine.as_ref() else {
            return;
        };
        let cues = session::upcoming_cues(engine, CUE_LEAD_US);
        for cue in cues {
            if self.announced_cues.insert((cue.t_us, cue.value.clone())) {
                let t_us = cue.t_us;
                self.emit("signal.cue", "timer", t_us, json!(cue));
            }
        }
    }

    /// Maps engine effects onto the station (snapshot, trace, episodes,
    /// channels), in causal order.
    pub(crate) fn apply_effects(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match &effect {
                Effect::StatusChanged { from, to, t_us } => self.on_status(*from, *to, *t_us),
                Effect::ShotCreated { shot } => {
                    self.on_shot_created(shot);
                    continue;
                }
                Effect::ShotUpdated { shot } => {
                    self.on_shot_updated(shot);
                    continue;
                }
                // The deciding caller logs the sound event with its reason.
                Effect::ShotRejected { .. } => continue,
                Effect::Audit {
                    action,
                    shot_id,
                    t_us,
                } => {
                    self.snapshot.audit.push(AuditRecord {
                        action: *action,
                        shot_id: shot_id.0,
                        t_us: *t_us,
                        applied_unix_ms: unix_ms(),
                    });
                    self.on_shot_audit(*action, shot_id.0);
                }
                Effect::PhaseStarted {
                    target_id,
                    kind,
                    t_us,
                    ..
                } => {
                    if *target_id != self.snapshot.target_id {
                        self.switch_target(target_id.clone());
                    }
                    if *kind != session::StepKind::TargetSwap {
                        if self.snapshot.target_swap.is_some() {
                            self.start_on_new_target(*t_us);
                        }
                        self.end_swap();
                        // The wizard takes only calibration shots. After the
                        // command "next phase" it would wait without end.
                        if *kind != session::StepKind::Phase(session::PhaseKind::Calibration) {
                            self.drop_wizard();
                        }
                    }
                }
                Effect::TargetSwapRequired { from, to, .. } => self.start_swap(from, to),
                Effect::Cue {
                    signal_type,
                    value,
                    t_us,
                    ..
                } => {
                    // Cues due now that were not announced ahead (e.g. at
                    // phase start) go out at once.
                    if self.announced_cues.insert((*t_us, value.clone())) {
                        let data =
                            json!({"signal_type": signal_type, "value": value, "t_us": t_us});
                        self.emit("signal.cue", "timer", *t_us, data);
                    }
                    continue;
                }
                _ => {}
            }
            let t_us = self.clock_us;
            self.emit("session.event", "timer", t_us, json!(effect));
        }
    }

    fn on_status(&mut self, from: SessionStatus, to: SessionStatus, t_us: i64) {
        match to {
            SessionStatus::Running => {
                // Audio needs 300 ms of fresh tracking after start/resume.
                self.accept_audio_after = Some(Instant::now());
                if from == SessionStatus::Created {
                    self.simulator_last_us = self.simulator_last_us.max(t_us);
                }
            }
            SessionStatus::Paused => {
                self.trace_gate.end_episode();
                self.end_episode(t_us, EpisodeEndReason::Pause);
            }
            SessionStatus::Ended | SessionStatus::Recovered => {
                self.end_swap();
                self.drop_wizard();
                self.trace_gate.end_episode();
                self.end_episode(t_us, EpisodeEndReason::SessionEnd);
                self.complete_followthrough_at_end();
            }
            SessionStatus::Cancelled | SessionStatus::Deleted => {
                // Cancel (CREATED) and a committed discard delete the
                // session and everything saved for it (docs/12 §2).
                if let Some(id) = self.snapshot.session_id.clone() {
                    self.pending_deletes.push(id);
                }
                self.close_session();
                return;
            }
            SessionStatus::Created | SessionStatus::Discarded => {}
        }
        self.snapshot.status = status_name(to).to_owned();
    }

    /// The target-swap break ends. The aim on the new target is a new
    /// episode with a new trace, also when the camera saw a target all the
    /// time: a correction that starts at this episode must not reach the
    /// shots on the former target (FR-MOD-008, FR-CAL-014). The former
    /// trace is complete, because the break is longer than the post-shot
    /// window or the recorded samples give the rest.
    fn start_on_new_target(&mut self, t_us: i64) {
        self.trace_gate.reset();
        self.end_episode(t_us, EpisodeEndReason::TargetChange);
    }

    fn end_episode(&mut self, t_us: i64, reason: EpisodeEndReason) {
        let changes = self
            .episodes
            .as_mut()
            .map(|tracker| tracker.end(t_us, reason))
            .unwrap_or_default();
        self.emit_episode_changes(changes);
    }

    pub(crate) fn emit_episode_changes(&mut self, changes: Vec<EpisodeChange>) {
        for change in changes {
            match change {
                EpisodeChange::Started {
                    id,
                    t_start_us,
                    first_seq,
                } => self.emit(
                    "episode.start",
                    "episode",
                    t_start_us,
                    json!({"id": id, "t_start_us": t_start_us, "first_seq": first_seq}),
                ),
                EpisodeChange::Ended { episode, stored } => {
                    let t_us = episode.t_end_us;
                    let mut data = json!(episode);
                    data["stored"] = json!(stored);
                    self.emit("episode.end", "episode", t_us, data);
                    self.mark_changed();
                }
            }
        }
    }

    /// The session is gone (cancelled or discard committed): back to idle,
    /// keeping the last target and input mode for the next dialog.
    pub(crate) fn close_session(&mut self) {
        self.drop_wizard();
        self.engine = None;
        self.episodes = None;
        self.trace_gate.reset();
        self.snapshot = Snapshot {
            target_id: self.snapshot.target_id.clone(),
            input_mode: self.snapshot.input_mode.clone(),
            ..Snapshot::default()
        };
        self.clock_origin = None;
        self.last_rapid_until = None;
        self.verdicts = Arc::default();
        self.recorded_points.clear();
        self.recorded_frames.clear();
        self.runs.clear();
        self.run_points.clear();
        self.pending_shifts.clear();
        self.shot_points.clear();
        self.patch_keys.clear();
    }

    /// Pauses a running session, because the disk has no room to record
    /// (NFR-REL-014). The clients get `problem` with the paused state.
    pub(crate) fn pause_without_room(&mut self, problem: &str) {
        if self.engine.as_ref().map(|e| e.status) != Some(SessionStatus::Running) {
            return;
        }
        self.refresh_clock();
        if let Err(error) = self.apply_command(EngineCommand::Pause) {
            tracing::warn!(%error, "pause without room on the disk refused");
            return;
        }
        let t_us = self.clock_us;
        self.emit("error", "state", t_us, json!({ "message": problem }));
    }

    /// Pauses a running session, because the computer slept for `slept`
    /// (NFR-REL-020). The pause starts at the last session time before the
    /// sleep: on Windows, the session clock continues during the sleep, and
    /// a timed phase would end at once.
    pub(crate) fn pause_after_sleep(&mut self, slept: std::time::Duration) {
        tracing::info!(slept_s = slept.as_secs(), "the computer slept");
        if self.engine.as_ref().map(|e| e.status) != Some(SessionStatus::Running) {
            return;
        }
        if let Err(error) = self.apply_command(EngineCommand::Pause) {
            tracing::warn!(%error, "pause after a sleep of the computer refused");
            return;
        }
        let t_us = self.clock_us;
        let message = "The computer went to sleep, so the session is paused. \
                       Continue when you are ready.";
        self.emit("error", "state", t_us, json!({ "message": message }));
    }
}
