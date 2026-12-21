//! The History writes of the session actor (FR-DATA-002, NFR-REL-001,
//! docs/16 §5; OpenSpec change `history-write-outbox`).
//!
//! A write has two steps. The start step takes the waiting rows and a copy
//! of the session state, and sends the request to the History writer. The
//! end step stores the copy as the rollback state, or puts the rows back
//! and rolls the actor back.

use super::{lifecycle, swap, Actor};
use crate::{history, session_actor::Snapshot};
use oosst_core::session::SessionState;
use std::{sync::Arc, time::Instant};
use tokio::task::JoinHandle;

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
        front(self.shifts, &mut actor.pending_shifts);
        front(self.snippets, &mut actor.pending_snippets);
        front(
            self.calibration_events,
            &mut actor.pending_calibration_events,
        );
        front(self.streams.audio_env, &mut actor.pending_streams.audio_env);
        front(self.streams.perf, &mut actor.pending_streams.perf);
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
fn start_light(actor: &mut Actor, writer: &history::HistoryWriter, saved: &Saved) -> Write {
    let duration_us = actor.engine.as_ref().map_or(0, |engine| {
        oosst_core::session::active_and_paused_us(engine).0
    });
    let rows = Rows {
        points: std::mem::take(&mut actor.recorded_points),
        streams: std::mem::take(&mut actor.pending_streams),
        ..Rows::default()
    };
    let sent = rows.clone();
    let request = history::SaveRequest {
        snapshot: Arc::clone(&saved.snapshot),
        points: sent.points,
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

/// Does a full write and waits for its end.
pub(super) async fn commit_history(
    actor: &mut Actor,
    writer: Option<&history::HistoryWriter>,
    saved: &mut Saved,
) -> Result<(), String> {
    let Some(writer) = writer else {
        actor.dirty = false;
        actor.patch_unsaved = false;
        actor.pending_deletes.clear();
        actor.pending_profiles.clear();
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
        .map(|engine| lifecycle::status_name(engine.status));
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

/// The periodic write of the actor loop (FR-DATA-002, docs/16 §5): light
/// when [`light_write_allowed`], else a full [`commit_history`].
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
