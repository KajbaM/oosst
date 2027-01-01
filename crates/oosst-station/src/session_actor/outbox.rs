//! The History writes of the session actor (FR-DATA-002, NFR-REL-001,
//! docs/16 §5; OpenSpec change `history-write-outbox`).
//!
//! A write has two steps. The start step takes the waiting rows and a copy
//! of the session state, and sends the request to the History writer. The
//! end step stores the copy as the rollback state, or puts the rows back
//! and rolls the actor back.
//!
//! The actor does not wait between the two steps, so a slow commit does not
//! stop the camera samples (NFR-LAT-001, ADR-025). At most one write is in
//! progress. The [`Outbox`] publishes the aim messages at once. It holds
//! all other messages and the command answers until the write that contains
//! them is committed (NFR-REL-001).

use super::{derived, swap, Actor, Command};
use crate::{diagnostics, history, session_actor::Snapshot, ServerEvent};
use oosst_core::session::SessionState;
use serde_json::json;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{sync::broadcast, task::JoinHandle};

/// The state of the last full write: the rollback state after a failed
/// write (NFR-REL-001). The snapshot is the one that the writer stored
/// (`actor-flush-load` design D3).
#[derive(Default)]
pub(super) struct Saved {
    pub(super) snapshot: Arc<Snapshot>,
    pub(super) engine: Option<SessionState>,
    /// Light periodic writes since the last full write (design D2).
    pub(super) light_writes: u32,
}

/// A periodic write without a state change is light, except each
/// `FULL_WRITE_EVERY`-th one, which is full. A recovered snapshot is then
/// at most `FULL_WRITE_EVERY` × `storage.stream_flush_ms` old (FR-DATA-002,
/// docs/16 §5).
pub(super) const FULL_WRITE_EVERY: u32 = 10;

/// The kinds of [`Actor::history_wait`]: a full write and a light write.
pub(super) const HISTORY_WAIT_KINDS: [&str; 2] = ["full", "light"];

/// The rows of a write. The actor keeps them until the commit, and takes
/// them back after a failure.
#[derive(Clone, Default)]
struct Rows {
    points: Vec<history::RecordedPoint>,
    frames: Vec<history::RecordedFrame>,
    shifts: Vec<history::SampleShift>,
    snippets: Vec<history::SnippetAttachment>,
    calibration_events: Vec<history::calibration::CalibrationEvent>,
    streams: history::StreamRecords,
}

impl Rows {
    /// Takes the rows that wait in the actor.
    fn take(actor: &mut Actor) -> Self {
        Self {
            points: std::mem::take(&mut actor.recorded_points),
            frames: std::mem::take(&mut actor.recorded_frames),
            shifts: std::mem::take(&mut actor.pending_shifts),
            snippets: std::mem::take(&mut actor.pending_snippets),
            calibration_events: std::mem::take(&mut actor.pending_calibration_events),
            streams: std::mem::take(&mut actor.pending_streams),
        }
    }

    /// Puts the rows of a failed write in front of the rows that came
    /// after the start of the write.
    fn put_back(self, actor: &mut Actor) {
        fn front<T>(mut rows: Vec<T>, later: &mut Vec<T>) {
            rows.append(later);
            *later = rows;
        }
        front(self.points, &mut actor.recorded_points);
        front(self.frames, &mut actor.recorded_frames);
        front(self.shifts, &mut actor.pending_shifts);
        front(self.snippets, &mut actor.pending_snippets);
        front(
            self.calibration_events,
            &mut actor.pending_calibration_events,
        );
        front(self.streams.audio_env, &mut actor.pending_streams.audio_env);
        front(self.streams.perf, &mut actor.pending_streams.perf);
        front(self.streams.sensors, &mut actor.pending_streams.sensors);
    }
}

/// A write that the History writer does now.
pub(super) struct Write {
    started: Instant,
    answer: JoinHandle<Result<(), String>>,
    rows: Rows,
    /// The state that a full write stores. `None` for a light write.
    state: Option<(Arc<Snapshot>, Option<SessionState>)>,
}

impl Write {
    fn start(
        writer: &history::HistoryWriter,
        request: history::SaveRequest,
        rows: Rows,
        state: Option<(Arc<Snapshot>, Option<SessionState>)>,
    ) -> Self {
        let writer = writer.clone();
        Self {
            started: Instant::now(),
            answer: tokio::spawn(async move { writer.commit(request).await }),
            rows,
            state,
        }
    }

    /// Waits for the answer of the writer. A stopped writer is a failure.
    /// The future can be dropped and called again before the answer.
    pub(super) async fn answer(&mut self) -> Result<(), String> {
        match (&mut self.answer).await {
            Ok(result) => result,
            Err(error) => Err(error.to_string()),
        }
    }

    /// Ends the write with the `result` of the writer and records the time
    /// since the start (NFR-REL-002, `history-write-timing`). After a
    /// failure, the actor goes back to the last full write.
    pub(super) fn end(
        self,
        actor: &mut Actor,
        saved: &mut Saved,
        result: Result<(), String>,
    ) -> Result<(), String> {
        let now = Instant::now();
        let kind = u8::from(self.state.is_none());
        actor
            .history_wait
            .record(now, now.saturating_duration_since(self.started), kind);
        if let Err(error) = result {
            self.rows.put_back(actor);
            actor.rollback((*saved.snapshot).clone(), saved.engine.clone());
            return Err(format!("History write failed; session stopped: {error}"));
        }
        match self.state {
            Some((snapshot, engine)) => {
                saved.snapshot = snapshot;
                saved.engine = engine;
                saved.light_writes = 0;
            }
            None => saved.light_writes += 1,
        }
        Ok(())
    }
}

/// The work that a full write needs first: the calibration profiles of a
/// target swap and the deletes of cancelled and discarded sessions.
async fn prepare_full(actor: &mut Actor, writer: &history::HistoryWriter) {
    swap::create_profiles(actor, writer).await;
    for id in std::mem::take(&mut actor.pending_deletes) {
        // Cancel and committed discard delete what was saved (docs/12 §2).
        if let Err(error) = writer.delete(id.clone()).await {
            tracing::warn!(%id, %error, "session delete failed");
            actor.pending_deletes.push(id);
        }
    }
}

/// Starts a full write. A change after this step belongs to the next write.
pub(super) fn start_full(actor: &mut Actor, writer: &history::HistoryWriter) -> Write {
    actor.sync_snapshot();
    let rows = Rows::take(actor);
    // One copy for the writer and the rollback state (design D3).
    let snapshot = Arc::new(actor.snapshot.clone());
    let sent = rows.clone();
    let request = history::SaveRequest {
        snapshot: Arc::clone(&snapshot),
        points: sent.points,
        frames: sent.frames,
        shifts: sent.shifts,
        extra: actor.storage_extra(),
        snippets: sent.snippets,
        calibration_events: sent.calibration_events,
        raw_frame: actor.raw_frame,
        streams: sent.streams,
        settings: Arc::clone(&actor.settings),
        preset_json: actor.preset_json(),
        light: None,
    };
    actor.dirty = false;
    actor.patch_unsaved = false;
    Write::start(
        writer,
        request,
        rows,
        Some((snapshot, actor.engine.clone())),
    )
}

/// Starts a light write: the new stream samples and the session duration
/// only, with the snapshot of the last full write, without a copy.
pub(super) fn start_light(
    actor: &mut Actor,
    writer: &history::HistoryWriter,
    saved: &Saved,
) -> Write {
    let duration_us = actor.engine.as_ref().map_or(0, |engine| {
        oosst_core::session::active_and_paused_us(engine).0
    });
    let rows = Rows {
        points: std::mem::take(&mut actor.recorded_points),
        frames: std::mem::take(&mut actor.recorded_frames),
        streams: std::mem::take(&mut actor.pending_streams),
        ..Rows::default()
    };
    let sent = rows.clone();
    let request = history::SaveRequest {
        snapshot: Arc::clone(&saved.snapshot),
        points: sent.points,
        frames: sent.frames,
        shifts: Vec::new(),
        extra: history::Extra::default(),
        snippets: Vec::new(),
        calibration_events: Vec::new(),
        raw_frame: actor.raw_frame,
        streams: sent.streams,
        settings: Arc::clone(&actor.settings),
        preset_json: None,
        light: Some(history::LightWrite { duration_us }),
    };
    Write::start(writer, request, rows, None)
}

/// A station without a History library has nothing to write.
fn without_writer(actor: &mut Actor) {
    actor.dirty = false;
    actor.patch_unsaved = false;
    actor.pending_deletes.clear();
    actor.pending_profiles.clear();
}

/// Does a full write and waits for its end.
pub(super) async fn commit_history(
    actor: &mut Actor,
    writer: Option<&history::HistoryWriter>,
    saved: &mut Saved,
) -> Result<(), String> {
    let Some(writer) = writer else {
        without_writer(actor);
        return Ok(());
    };
    prepare_full(actor, writer).await;
    let mut write = start_full(actor, writer);
    let result = write.answer().await;
    write.end(actor, saved, result)
}

/// True when the next periodic write can be light (FR-DATA-002, design D2
/// of `actor-flush-load`): the session state did not change since the last
/// full write, and no row waits that only a full write stores. Snippets
/// update `sound_event` rows, which only a full write stores.
pub(super) fn light_write_allowed(actor: &Actor, saved: &Saved) -> bool {
    let status = actor
        .engine
        .as_ref()
        .map(|engine| derived::status_name(engine.status));
    !actor.dirty
        && !actor.patch_unsaved
        && saved.light_writes + 1 < FULL_WRITE_EVERY
        && saved.snapshot.session_id.is_some()
        && saved.snapshot.session_id == actor.snapshot.session_id
        && saved.snapshot.input_mode == actor.snapshot.input_mode
        && status == Some(saved.snapshot.status.as_str())
        && actor.pending_shifts.is_empty()
        && actor.pending_deletes.is_empty()
        && actor.pending_snippets.is_empty()
        && actor.pending_calibration_events.is_empty()
        && actor.pending_profiles.is_empty()
}

/// A periodic write as the actor loop does it (FR-DATA-002, docs/16 §5):
/// light when [`light_write_allowed`], else a full [`commit_history`]. The
/// tests wait for its end.
#[cfg(test)]
pub(super) async fn periodic_write(
    actor: &mut Actor,
    writer: Option<&history::HistoryWriter>,
    saved: &mut Saved,
) -> Result<(), String> {
    let Some(writer) = writer.filter(|_| light_write_allowed(actor, saved)) else {
        return commit_history(actor, writer, saved).await;
    };
    let mut write = start_light(actor, writer, saved);
    let result = write.answer().await;
    write.end(actor, saved, result)
}

/// Time before the flush deadline at which the actor starts to write the
/// trace samples (one 33 ms tick plus the write; NFR-REL-001).
const FLUSH_MARGIN: Duration = Duration::from_millis(150);

/// The actor takes no more input when a write takes longer than this time
/// (design D7). The limit keeps the memory small: the samples of 2 min at
/// 250 fps take less than 10 MB. At the former limit of 10 s, a disk that
/// did not answer for 30 s lost each shot after the limit, although the
/// camera and the microphone worked (ADR-025, 2027-01-02).
const WRITE_LIMIT: Duration = Duration::from_secs(120);

/// The actor takes no more input when this number of commands waits. A read
/// of the session does not count: see [`refuses`].
pub(super) const WAITING_LIMIT: usize = 64;

/// The clients get a notice when a write takes longer than this time,
/// because new shots do not show before its end (NFR-REL-001).
pub(super) const SLOW_WRITE: Duration = Duration::from_secs(3);

const SLOW_WRITE_TEXT: &str =
    "The disk of the station is slow. The recording continues. New shots show when the disk answers";

/// True when the actor refuses to hold `command` with `waiting` commands in
/// front of it. Only a read of the session changes nothing, so only this
/// command gets a refusal: its caller gets 503 and can ask again. Without
/// this, pages that read the session at intervals stop the input.
pub(super) fn refuses(command: &Command, waiting: usize) -> bool {
    matches!(command, Command::Snapshot(_)) && waiting >= WAITING_LIMIT
}

/// The number of commands that count for [`WAITING_LIMIT`].
pub(super) fn counted<'a>(waiting: impl IntoIterator<Item = &'a Command>) -> usize {
    let counts = |command: &&Command| !matches!(command, Command::Snapshot(_));
    waiting.into_iter().filter(counts).count()
}

/// The answer of a command. It gets the result of the write that contains
/// the change of the command.
type Answer = Box<dyn FnOnce(&mut Actor, Result<(), &str>) + Send>;

/// The messages and the command answers that wait for one write.
#[derive(Default)]
struct Batch {
    events: Vec<ServerEvent>,
    answers: Vec<Answer>,
}

/// True when `command` must wait until no write is in progress (design D3).
/// The other commands are the inputs of live aiming, and reads that do not
/// go to a client as session state.
pub(super) fn waits(command: &Command) -> bool {
    !matches!(
        command,
        Command::CameraSample(_)
            | Command::CalibrationVersion { .. }
            | Command::TrackingLost
            | Command::AudioShot { .. }
            | Command::AudioRejected { .. }
            | Command::SoundEnvelope { .. }
            | Command::WizardSound { .. }
            | Command::AudioSnippet { .. }
            | Command::AudioEnvelope(_)
            | Command::Perf { .. }
            | Command::CameraShot { .. }
            | Command::InputView(_)
            | Command::ClockOrigin(_)
            | Command::Diagnostics(_)
    )
}

/// The wait before the next automatic try after a failed write
/// (NFR-REL-011).
const RETRY_WAIT: Duration = Duration::from_secs(1);

/// The write outbox: the write in progress, and the batch of the next one.
pub(super) struct Outbox {
    pub(super) writer: Option<history::HistoryWriter>,
    pub(super) saved: Saved,
    in_flight: Option<(Write, Batch)>,
    staged: Batch,
    /// The staging queue of the actor.
    pending: broadcast::Receiver<ServerEvent>,
    /// The messages to the clients.
    events: broadcast::Sender<ServerEvent>,
    /// The start of the last write.
    last_start: Instant,
    /// A write failed in this iteration of the actor loop. No write starts
    /// in the same iteration.
    failed: bool,
    /// The time of the next automatic try after a failed write
    /// (NFR-REL-011). A command does not wait for it.
    retry_at: Option<Instant>,
    events_broadcast: u64,
    internal_lagged: u64,
    /// How often the outbox stopped the input of the actor (A10).
    limit_count: u64,
    /// The clients know that the write in progress is slow.
    slow_told: bool,
}

impl Outbox {
    pub(super) fn new(
        actor: &Actor,
        writer: Option<history::HistoryWriter>,
        pending: broadcast::Receiver<ServerEvent>,
        events: broadcast::Sender<ServerEvent>,
    ) -> Self {
        Self {
            writer,
            saved: Saved {
                snapshot: Arc::new(actor.snapshot.clone()),
                ..Saved::default()
            },
            in_flight: None,
            staged: Batch::default(),
            pending,
            events,
            last_start: Instant::now(),
            failed: false,
            retry_at: None,
            events_broadcast: 0,
            internal_lagged: 0,
            limit_count: 0,
            slow_told: false,
        }
    }

    /// True when no write is in progress.
    pub(super) fn idle(&self) -> bool {
        self.in_flight.is_none()
    }

    /// Holds the answer of a command until the write that contains its
    /// change. This write is a full write.
    pub(super) fn hold(
        &mut self,
        answer: impl FnOnce(&mut Actor, Result<(), &str>) + Send + 'static,
    ) {
        self.staged.answers.push(Box::new(answer));
    }

    /// True when the session has a change that no started write contains.
    pub(super) fn uncommitted(&self, actor: &Actor) -> bool {
        actor.dirty || !self.staged.answers.is_empty()
    }

    /// The result of the write in progress. Pending without a write.
    pub(super) async fn result(&mut self) -> Result<(), String> {
        match self.in_flight.as_mut() {
            Some((write, _)) => write.answer().await,
            None => std::future::pending().await,
        }
    }

    /// Ends the write in progress with its result: publishes its batch, or
    /// takes the failure path.
    pub(super) fn end(&mut self, actor: &mut Actor, result: Result<(), String>) {
        let Some((write, batch)) = self.in_flight.take() else {
            return;
        };
        match write.end(actor, &mut self.saved, result) {
            Ok(()) => {
                self.retry_at = None;
                self.publish(actor, batch);
            }
            Err(error) => self.fail(actor, batch, &error),
        }
    }

    /// Waits for the write in progress and ends it.
    pub(super) async fn finish(&mut self, actor: &mut Actor) {
        if !self.idle() {
            let result = self.result().await;
            self.end(actor, result);
        }
    }

    /// Does a full write with the staged batch and waits for its end. The
    /// commands that are not part of live aiming use it (design D6).
    pub(super) async fn commit(&mut self, actor: &mut Actor) -> Result<(), String> {
        self.finish(actor).await;
        let batch = std::mem::take(&mut self.staged);
        self.last_start = Instant::now();
        let result = commit_history(actor, self.writer.as_ref(), &mut self.saved).await;
        match &result {
            Ok(()) => {
                self.retry_at = None;
                self.publish(actor, batch);
            }
            Err(error) => self.fail(actor, batch, error),
        }
        result
    }

    /// Ends one iteration of the actor loop: takes the new messages, then
    /// starts the next write or publishes. `waiting` is true when commands
    /// wait: they run before the next write, so one write contains them.
    pub(super) async fn settle(&mut self, actor: &mut Actor, waiting: bool) {
        if let Some(problem) = self.writer.as_ref().and_then(|w| w.no_room()) {
            actor.pause_without_room(&problem);
        }
        // Shots, edits and lifecycle changes commit before they are
        // published (NFR-REL-001). Trace samples are durable at least every
        // `storage.stream_flush_ms`: the write starts one flush margin
        // early, so the actor tick and the write fit in the interval.
        let flush = Duration::from_millis(u64::from(actor.settings.storage.stream_flush_ms))
            .saturating_sub(FLUSH_MARGIN);
        let due = self.uncommitted(actor)
            || (self.last_start.elapsed() >= flush && actor.periodic_save_due());
        let failed = std::mem::take(&mut self.failed);
        // A full disk stays full for a time. Without this wait, each sample
        // of the camera started a write, and each client got its error.
        let too_early =
            self.staged.answers.is_empty() && self.retry_at.is_some_and(|at| Instant::now() < at);
        let start = self.idle() && due && !waiting && !failed && !too_early;
        let light =
            start && self.staged.answers.is_empty() && light_write_allowed(actor, &self.saved);
        if let Some(writer) = self.writer.as_ref().filter(|_| start && !light) {
            // Before the `state` message, which shows the new profile.
            prepare_full(actor, writer).await;
        }
        if actor.publish_pending {
            actor.publish_state();
        }
        self.stage();
        if start {
            self.start(actor, light);
            if actor
                .simulator
                .as_ref()
                .is_some_and(|simulator| simulator.lossless())
            {
                // The result of a replay does not depend on the commit time
                // (A15, FR-DATA-009).
                self.finish(actor).await;
                // The next periodic write is due after a full interval of
                // commands. Without this, a write that is longer than the
                // interval makes the next one due at once, and the actor
                // runs one command for each write (FR-DATA-009).
                self.last_start = Instant::now();
            }
        } else if self.idle() && !self.uncommitted(actor) {
            let batch = std::mem::take(&mut self.staged);
            self.publish(actor, batch);
        }
    }

    /// Starts the next write with the staged batch.
    fn start(&mut self, actor: &mut Actor, light: bool) {
        let batch = std::mem::take(&mut self.staged);
        self.last_start = Instant::now();
        let write = match self.writer.as_ref() {
            Some(writer) if light => start_light(actor, writer, &self.saved),
            Some(writer) => start_full(actor, writer),
            None => {
                without_writer(actor);
                return self.publish(actor, batch);
            }
        };
        self.in_flight = Some((write, batch));
    }

    /// Takes the messages of the staging queue: the aim messages and the
    /// sensor frames go to the clients at once, all others into the staged batch (design D2).
    fn stage(&mut self) {
        loop {
            match self.pending.try_recv() {
                Ok(event)
                    if matches!(event.ch, "aim" | crate::hub::AIM_RETRACT)
                        || event.frame.is_some() =>
                {
                    self.send(event);
                }
                Ok(event) => self.staged.events.push(event),
                // A10: count staging-queue overruns instead of skipping them.
                Err(broadcast::error::TryRecvError::Lagged(count)) => {
                    self.internal_lagged += count;
                }
                Err(_) => break,
            }
        }
    }

    fn send(&mut self, event: ServerEvent) {
        self.events_broadcast += 1;
        let _ = self.events.send(event);
    }

    /// Answers the commands of a stored batch, then sends its messages.
    fn publish(&mut self, actor: &mut Actor, batch: Batch) {
        for answer in batch.answers {
            answer(actor, Ok(()));
        }
        for event in batch.events {
            self.send(event);
        }
    }

    /// The end of a failed write, after the rollback: no message of the
    /// failed write and of the later changes goes out (NFR-REL-001). The
    /// clients get the error and the state of the rollback at once, because
    /// the next write can fail too (design D4).
    fn fail(&mut self, actor: &mut Actor, batch: Batch, error: &str) {
        self.failed = true;
        self.retry_at = Some(Instant::now() + RETRY_WAIT);
        self.stage();
        let later = std::mem::take(&mut self.staged);
        for answer in batch.answers.into_iter().chain(later.answers) {
            answer(actor, Err(error));
        }
        self.refuse(actor, error);
    }

    fn send_error(&mut self, actor: &Actor, message: &str) {
        self.send(ServerEvent {
            kind: "error",
            ch: "state",
            seq: actor.state_seq,
            t_us: actor.clock_us,
            data: json!({ "message": message }),
            audience: crate::access::Class::Public,
            text: None,
            frame: None,
            session_id: None,
        });
    }

    /// Discards the staged messages, then sends `error` and the state.
    fn refuse(&mut self, actor: &mut Actor, error: &str) {
        self.stage();
        self.staged.events.clear();
        self.send_error(actor, error);
        actor.publish_state();
        while let Ok(event) = self.pending.try_recv() {
            self.send(event);
        }
    }

    /// The reason why no recording can start now (NFR-REL-014).
    pub(super) fn no_room(&self) -> Option<String> {
        self.writer.as_ref()?.no_room_now()
    }

    /// Tells the clients one time for each slow write that the disk does not
    /// answer ([`SLOW_WRITE`]).
    pub(super) fn tell_slow_write(&mut self, actor: &Actor) {
        let elapsed = self
            .in_flight
            .as_ref()
            .map_or(Duration::ZERO, |(write, _)| write.started.elapsed());
        if elapsed < SLOW_WRITE {
            self.slow_told = false;
        } else if !std::mem::replace(&mut self.slow_told, true) {
            tracing::warn!("a History write takes longer than 3 s");
            self.send_error(actor, SLOW_WRITE_TEXT);
        }
    }

    /// True when the actor must take no more input before the end of the
    /// write (design D7). Each occurrence is counted and logged (A10).
    pub(super) fn limit_reached(&mut self, waiting: usize) -> bool {
        let Some((write, _)) = self.in_flight.as_ref() else {
            return false;
        };
        let elapsed = write.started.elapsed();
        if elapsed < WRITE_LIMIT && waiting < WAITING_LIMIT {
            return false;
        }
        self.limit_count += 1;
        tracing::warn!(
            elapsed_ms = elapsed.as_millis() as u64,
            waiting,
            "a slow History write stops the input of the session actor"
        );
        true
    }

    pub(super) fn diagnostics(
        &self,
        actor: &Actor,
        waiting: usize,
    ) -> diagnostics::ActorDiagnostics {
        let batches = self.in_flight.iter().map(|(_, batch)| batch);
        diagnostics::ActorDiagnostics {
            history_outbox: diagnostics::OutboxDiagnostics {
                in_flight_us: self
                    .in_flight
                    .as_ref()
                    .map(|(write, _)| write.started.elapsed().as_micros() as u64),
                held_messages: batches
                    .chain([&self.staged])
                    .map(|batch| batch.events.len())
                    .sum(),
                waiting_commands: waiting,
                limit_count: self.limit_count,
            },
            ..actor.diagnostics(self.events_broadcast, self.internal_lagged)
        }
    }
}
