//! The message loop of the session actor (docs/14 §3 T5, A5): it takes the
//! commands in their order, answers them after the History write that
//! contains their change (NFR-REL-001) and starts the metrics jobs.

use super::{
    metrics_job, notes, outbox, patch_job, Actor, Command, CommandError, LibraryJob, Outbox,
    StoredJob,
};
use crate::{history, ServerEvent};
use serde_json::{json, Value};
use std::{collections::VecDeque, ops::ControlFlow, sync::Arc, time::Duration};
use tokio::{
    sync::{broadcast, mpsc, oneshot},
    time::{self, MissedTickBehavior},
};

#[cfg(test)]
pub async fn run_actor(commands: mpsc::Receiver<Command>, events: broadcast::Sender<ServerEvent>) {
    run_actor_with_history(commands, events, None).await;
}

/// Runs a History job on the ended session that the actor holds, then
/// reloads the stored session (A5, docs/16 §4.7a). After a delete, or an
/// import that replaced the session, the actor closes the session, so its
/// next save cannot write the former session again (FR-REP-008,
/// FR-DATA-005).
pub(super) async fn run_stored_job(
    actor: &mut Actor,
    writer: &history::HistoryWriter,
    outbox: &mut Outbox,
    id: String,
    job: StoredJob,
) -> Result<Value, String> {
    if outbox.uncommitted(actor) || actor.periodic_save_due() {
        outbox.commit(actor).await?;
    }
    // The engine of the held session makes a shot change (A5), as in Live.
    let shot_change = match &job {
        StoredJob::ExcludeShot(request) => Some((
            request.shot_number,
            if request.excluded {
                "shot.exclude"
            } else {
                "shot.include"
            },
            serde_json::json!({}),
        )),
        StoredJob::SetKind(request) => Some((
            request.shot_number,
            "shot.set_kind",
            serde_json::json!({ "kind": request.kind }),
        )),
        _ => None,
    };
    if let Some((number, name, mut args)) = shot_change {
        let shot = |actor: &Actor| {
            actor
                .snapshot
                .shots
                .iter()
                .find(|shot| shot.number == number)
                .map(|shot| (shot.id, shot.status, shot.kind))
        };
        let Some((shot_id, _, _)) = shot(actor) else {
            return Err(format!("Shot {number} not found"));
        };
        args["shot_id"] = serde_json::json!(shot_id);
        actor
            .action(name, &args)
            .map_err(|e| format!("Invalid shot change: {}", e.message))?;
        outbox.commit(actor).await?;
        let after = shot(actor);
        let mut result = serde_json::json!({ "session_id": id, "shot_number": number });
        if matches!(job, StoredJob::SetKind(_)) {
            result["kind"] = serde_json::json!(after.map(|(_, _, kind)| kind));
        } else {
            result["status"] = serde_json::json!(after.map(|(_, status, _)| status));
        }
        return Ok(result);
    }
    if let StoredJob::Meta(update) = job {
        actor
            .set_meta(update)
            .map_err(|error| format!("Invalid metadata: {}", error.message))?;
        outbox.commit(actor).await?;
        return Ok(actor.snapshot.meta_json());
    }
    let delete = matches!(job, StoredJob::Delete { .. });
    let result = job.run(writer, id.clone()).await?;
    // The engine, the episodes and the metadata here are those of the former
    // session. An edit would write them over the session of the file
    // (FR-DATA-005, `held-session-reload`).
    let replaced = result["status"] == "replaced";
    if delete || replaced {
        actor.close_session();
        actor.publish_pending = true;
        outbox.saved.snapshot = Arc::new(actor.snapshot.clone());
        outbox.saved.engine = None;
    } else if let Some(stored) = writer.stored_snapshot(id).await? {
        actor.reload_stored(stored);
        outbox.saved.snapshot = Arc::new(actor.snapshot.clone());
        outbox.saved.engine.clone_from(&actor.engine);
    }
    Ok(result)
}

/// The refusal of a library job while a session is open (FR-SET-009).
pub(crate) const SESSION_OPEN: &str = "A session is open. End the session first";

/// Runs a library job, then closes the ended session that the actor holds.
/// Without the close, the next periodic save writes the deleted or replaced
/// session again (FR-SET-009). A discarded session closes too: the end of
/// its undo window would delete the session of a restored backup. The actor
/// refuses the job while a session is open, because a client can start one
/// after the check of the route.
async fn run_library_job(
    actor: &mut Actor,
    writer: &history::HistoryWriter,
    outbox: &mut Outbox,
    job: LibraryJob,
) -> Result<Value, String> {
    if matches!(
        actor.snapshot.status.as_str(),
        "created" | "running" | "paused"
    ) {
        return Err(SESSION_OPEN.to_owned());
    }
    outbox.commit(actor).await?;
    let result = job.run(writer).await?;
    if matches!(
        actor.snapshot.status.as_str(),
        "ended" | "recovered" | "discarded"
    ) {
        actor.close_session();
        actor.publish_pending = true;
        outbox.saved.snapshot = Arc::new(actor.snapshot.clone());
        outbox.saved.engine = None;
    }
    Ok(result)
}

pub async fn run_actor_with_history(
    mut commands: mpsc::Receiver<Command>,
    events: broadcast::Sender<ServerEvent>,
    writer: Option<history::HistoryWriter>,
) {
    let (pending_events, pending) = broadcast::channel(4096);
    let mut actor = Actor::new(pending_events);
    actor.recording = writer.is_some();
    let mut outbox = Outbox::new(&actor, writer, pending, events);
    // Commands that wait until no write is in progress (design D3 of
    // `history-write-outbox`).
    let mut waiting: VecDeque<Command> = VecDeque::new();
    let mut open = true;
    let mut ticker = time::interval(Duration::from_millis(33));
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut metrics_job: Option<metrics_job::MetricsJob> = None;
    let mut patch_job: Option<tokio::task::JoinHandle<patch_job::PatchResult>> = None;
    loop {
        outbox.tell_slow_write(&actor);
        if outbox.limit_reached(outbox::counted(&waiting)) {
            outbox.finish(&mut actor).await;
        }
        let next = if outbox.idle() {
            waiting.pop_front()
        } else {
            None
        };
        if let Some(command) = next {
            if run_command(&mut actor, &mut outbox, command, waiting.len())
                .await
                .is_break()
            {
                break;
            }
        } else if !open && outbox.idle() {
            let _ = outbox.commit(&mut actor).await;
            break;
        } else {
            tokio::select! {
                command = commands.recv(), if open => match command {
                    Some(command) if !outbox.idle() && outbox::waits(&command) => {
                        if !outbox::refuses(&command, waiting.len()) {
                            waiting.push_back(command);
                        }
                    }
                    Some(command) => {
                        if run_command(&mut actor, &mut outbox, command, waiting.len())
                            .await
                            .is_break()
                        {
                            break;
                        }
                    }
                    None => open = false,
                },
                result = outbox.result() => outbox.end(&mut actor, result),
                _ = ticker.tick() => actor.tick(),
                Some(answer) = async {
                    let job = metrics_job.as_mut()?;
                    Some((&mut job.answer).await.unwrap_or_else(|error| Err(error.to_string())))
                }, if metrics_job.is_some() => {
                    if let Some(job) = metrics_job.take() {
                        actor.finish_metrics_job(job, answer);
                    }
                }
                Some(result) = async {
                    let job = patch_job.as_mut()?;
                    Some(job.await)
                }, if patch_job.is_some() => {
                    patch_job = None;
                    match result {
                        Ok(result) => actor.finish_patch(result),
                        Err(error) => actor.fail_patch(&error.to_string()),
                    }
                }
            }
        }
        outbox.settle(&mut actor, !waiting.is_empty()).await;
        // Live metrics from the stored session, after the full write that
        // stored the change (`live-metrics-consistency` D1).
        if metrics_job.is_none() && outbox.idle() {
            if let Some(writer) = outbox.writer.as_ref() {
                metrics_job = actor.start_metrics_job(writer);
            }
        }
        // The metrics patch in the blocking pool (`shot-work-flat` D2).
        if patch_job.is_none() {
            if let Some(input) = actor.start_patch() {
                patch_job = Some(tokio::task::spawn_blocking(move || input.compute()));
            }
        }
    }
}

/// Runs one command. A command that changes the session gets its answer
/// after the write that contains the change (NFR-REL-001). Returns `Break`
/// when the actor stops.
async fn run_command(
    actor: &mut Actor,
    outbox: &mut Outbox,
    command: Command,
    waiting: usize,
) -> ControlFlow<()> {
    match command {
        Command::GapBreak(gap_break_us) => {
            actor.gap_break_us = gap_break_us;
            actor.trace_gate.set_gap_break_us(gap_break_us);
        }
        Command::AppSettings(settings) => actor.settings = settings,
        Command::TraceSettings { settings, reply } => {
            actor.refresh_clock();
            actor.trace_gate.advance(actor.clock_us);
            let result = actor.trace_gate.set_settings(settings);
            if result.is_ok() {
                actor.trace_settings = settings;
                let t_us = actor.clock_us;
                actor.emit("trace_settings", "state", t_us, json!(settings));
            }
            let _ = reply.send(result);
        }
        Command::TrackingLost => actor.tracking_lost(),
        Command::CameraSample(sample) => actor.camera_sample(sample),
        Command::CalibrationVersion { at, version_id } => {
            actor.calibration_version(at, version_id);
        }
        Command::AudioShot {
            at,
            aim,
            meta,
            verdict,
            reply,
        } => {
            actor.pending_audio = meta;
            let result = actor.record_audio_shot(at, aim);
            actor.pending_audio = None;
            let _ = verdict.send(result.clone());
            answer_after_commit(outbox, reply, result);
        }
        Command::AudioRejected {
            at,
            meta,
            reason,
            message,
        } => {
            actor.record_audio_rejection(at, meta, reason, message);
        }
        Command::SoundEnvelope {
            candidate_id,
            values,
        } => {
            actor.sound_envelope(candidate_id, values);
        }
        Command::AudioSnippet {
            candidate_id,
            rate,
            pcm,
        } => {
            actor.audio_snippet(candidate_id, rate, pcm);
        }
        Command::AudioEnvelope(records) => actor.audio_envelope(records),
        Command::Perf {
            at,
            record,
            drops_total,
        } => {
            actor.perf_record(at, record, drops_total);
        }
        Command::Snapshot(reply) => {
            let snapshot = actor.rest_snapshot();
            if outbox.uncommitted(actor) {
                // The reader must not see a change that can be rolled back.
                outbox.hold(move |actor, stored| {
                    let _ = reply.send(match stored {
                        Ok(()) => snapshot,
                        Err(_) => actor.rest_snapshot(),
                    });
                });
            } else {
                let _ = reply.send(snapshot);
            }
        }
        Command::InputView(reply) => {
            let _ = reply.send(actor.input_view());
        }
        Command::Diagnostics(reply) => {
            actor.refresh_clock();
            let _ = reply.send(outbox.diagnostics(actor, waiting));
        }
        Command::WhatIf {
            settings,
            fingerprints,
            live_fire_mode,
            reply,
        } => {
            let _ = reply.send(actor.what_if(&settings, &fingerprints, live_fire_mode));
        }
        Command::ClockOrigin(reply) => {
            let _ = reply.send(actor.clock_origin);
        }
        Command::Simulator(simulator) => actor.simulator = Some(simulator),
        Command::Sensors(sensors) => actor.sensors = Some(sensors),
        Command::MeasureRadius(flag) => actor.measure_radius = Some(flag),
        Command::HoleShots(sender) => actor.hole_shots = Some(sender),
        Command::HoleSession(reply) => {
            let _ = reply.send(actor.hole_session());
        }
        Command::HoleResult { session_id, result } => actor.hole_result(&session_id, result),
        Command::CameraSettings(camera) => actor.camera = Some(camera),
        Command::NewSession { spec, reply } => {
            if let Some(problem) = outbox.no_room() {
                let _ = reply.send(Err(problem));
                return ControlFlow::Continue(());
            }
            let mut result = outbox.commit(actor).await;
            if result.is_ok() {
                // A refused session changes nothing. Only the client that
                // asked for it gets the reason (FR-UI-004).
                result = actor.new_session(spec);
            }
            if result.is_ok() {
                result = outbox.commit(actor).await;
            }
            let _ = reply.send(result);
        }
        Command::Action { name, args, reply } => {
            let records = matches!(name.as_str(), "session.start" | "session.resume");
            if let Some(problem) = records.then(|| outbox.no_room()).flatten() {
                let _ = reply.send(Err(CommandError::new("storage_error", problem)));
                return ControlFlow::Continue(());
            }
            let result = actor.action(&name, &args);
            if result.is_err() && !actor.dirty {
                let _ = reply.send(result);
            } else {
                // Rejected decisions are logged (A10) even when the command
                // itself fails.
                outbox.hold(move |_, stored| {
                    let _ = reply.send(result.and_then(|()| {
                        stored.map_err(|error| CommandError::new("storage_error", error))
                    }));
                });
            }
        }
        Command::CorrectShot {
            zero_old,
            shot_number,
            x_mm,
            y_mm,
            scope,
            reply,
        } => {
            let result = actor
                .expect_last_shot(shot_number)
                .and_then(|()| actor.correct_last_shot(zero_old, x_mm, y_mm, scope));
            answer_after_commit(outbox, reply, result);
        }
        Command::ChangeZero {
            zero_old,
            zero_new,
            scope,
            reply,
        } => {
            let result = actor.change_zero(zero_old, zero_new, scope);
            answer_after_commit(outbox, reply, result);
        }
        Command::MpiZero {
            selection,
            zero_old,
            scope,
            reply,
        } => {
            let result = actor.mpi_zero(&selection, zero_old, scope);
            answer_after_commit(outbox, reply, result);
        }
        Command::Wizard { request, reply } => {
            let _ = reply.send(actor.wizard_request(request));
        }
        Command::WizardSound {
            onset_at,
            trigger,
            reply,
        } => {
            let _ = reply.send(actor.wizard_sound(onset_at, trigger));
        }
        Command::StoredJob { id, job, reply } => {
            let status = actor.snapshot.status.as_str();
            let same = actor.snapshot.session_id.as_deref() == Some(id.as_str());
            // The file must not replace the rows that the actor
            // still writes (A5, FR-DATA-005).
            let replaces_active = same
                && matches!(status, "created" | "running" | "paused")
                && matches!(
                    job,
                    StoredJob::Import {
                        on_conflict: history::archive::OnConflict::Replace
                            | history::archive::OnConflict::Update(_),
                        ..
                    }
                );
            let held = same
                && (matches!(status, "ended" | "recovered")
                    || (matches!(job, StoredJob::Meta(_)) && status != "discarded"));
            let result = if replaces_active {
                Some(Err(history::archive::ACTIVE.to_owned()))
            } else {
                match outbox.writer.clone().filter(|_| held) {
                    Some(writer) => Some(run_stored_job(actor, &writer, outbox, id, job).await),
                    None => None,
                }
            };
            let _ = reply.send(result);
        }
        Command::LibraryJob { job, reply } => {
            let result = match outbox.writer.clone() {
                Some(writer) => Some(run_library_job(actor, &writer, outbox, job).await),
                None => None,
            };
            let _ = reply.send(result);
        }
        Command::Annotation {
            session_id,
            change,
            reply,
        } => {
            let _ = reply.send(notes::annotate(actor, outbox, session_id, change).await);
        }
        Command::CameraShot { x_mm, y_mm, reply } => {
            let result = actor.record_camera_shot(x_mm, y_mm);
            answer_after_commit(outbox, reply, result);
        }
        Command::Shutdown(reply) => {
            let mut result = outbox.commit(actor).await;
            if let Some(writer) = outbox.writer.as_ref() {
                let closed = writer.close().await;
                result = result.and(closed);
            }
            let _ = reply.send(result);
            return ControlFlow::Break(());
        }
    }
    ControlFlow::Continue(())
}

/// Answers a command whose change must be stored first: a refused command
/// at once, an accepted one after the write that contains its change.
fn answer_after_commit<T, E>(
    outbox: &mut Outbox,
    reply: oneshot::Sender<Result<T, E>>,
    result: Result<T, E>,
) where
    T: Send + 'static,
    E: From<StorageError> + Send + 'static,
{
    match result {
        Ok(value) => outbox.hold(move |_, stored| {
            let _ = reply.send(match stored {
                Ok(()) => Ok(value),
                Err(error) => Err(StorageError(error.to_owned()).into()),
            });
        }),
        Err(error) => {
            let _ = reply.send(Err(error));
        }
    }
}

/// A failed History write as the error of a command.
struct StorageError(String);

impl From<StorageError> for String {
    fn from(error: StorageError) -> Self {
        error.0
    }
}

impl From<StorageError> for CommandError {
    fn from(error: StorageError) -> Self {
        Self::new("storage_error", error.0)
    }
}
