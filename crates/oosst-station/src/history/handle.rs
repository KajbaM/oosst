//! The handle that sends operations to the writer thread.

use super::{
    annotations, archive, calibration, collected, correction, equipment, error, exclusion, kind,
    metadata, mode_presets, paired, recalibration, shooters, HistoryStats, Op, SaveRequest, Work,
    WriteRequest,
};
#[cfg(test)]
use super::{RecordedPoint, SampleShift};
use crate::Snapshot;
use serde_json::Value;
use std::{
    sync::{atomic::Ordering, Arc},
    time::Duration,
};
use tokio::sync::{mpsc, oneshot};

#[derive(Clone)]
pub struct HistoryWriter {
    pub(super) sender: mpsc::Sender<WriteRequest>,
    pub(super) stats: Arc<HistoryStats>,
}

impl HistoryWriter {
    /// The text for the user when the disk has no room to record
    /// (NFR-REL-014), from the last measurement.
    pub fn no_room(&self) -> Option<String> {
        self.stats.room.problem()
    }

    /// As [`Self::no_room`], with the free space of this moment: the user
    /// can delete files outside the station.
    pub fn no_room_now(&self) -> Option<String> {
        self.stats.room.refresh();
        self.stats.room.problem()
    }

    /// Sets the free space of the disk for a test.
    #[cfg(test)]
    pub fn set_test_free(&self, bytes: Option<u64>) {
        self.stats.room.set_test_free(bytes);
    }

    #[cfg(test)]
    pub fn reject_shot_writes() -> Self {
        let (sender, mut receiver) = mpsc::channel::<WriteRequest>(128);
        let stats = Arc::new(HistoryStats::default());
        let thread_stats = Arc::clone(&stats);
        std::thread::Builder::new()
            .name("history-writer".to_owned())
            .spawn(move || {
                while let Some(request) = receiver.blocking_recv() {
                    let result = match &request.op {
                        Op::Save(save) if !save.snapshot.shots.is_empty() => {
                            Err("test storage failure".to_owned())
                        }
                        _ => Ok(Value::Null),
                    };
                    thread_stats.record(request.op.work(), &result);
                    let _ = request.reply.send(result);
                }
            })
            .expect("test History writer thread");
        Self { sender, stats }
    }

    /// A writer that holds each save until the test lets it go on or fail
    /// (OpenSpec change `history-write-outbox`). The other ops of `inner`
    /// keep their place behind a held save.
    #[cfg(test)]
    pub fn gated(inner: &Self) -> (Self, SaveGate) {
        let (sender, mut receiver) = mpsc::channel::<WriteRequest>(128);
        let (arrived, arrivals) = mpsc::unbounded_channel();
        let (verdict, mut verdicts) = mpsc::unbounded_channel::<Result<(), String>>();
        let store = inner.sender.clone();
        let stats = Arc::clone(&inner.stats);
        let gated_stats = Arc::clone(&stats);
        let open = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let task_open = Arc::clone(&open);
        tokio::spawn(async move {
            while let Some(request) = receiver.recv().await {
                if let Op::Save(save) = &request.op {
                    let held = !task_open.load(Ordering::Relaxed);
                    let verdict = if held {
                        let _ = arrived.send(save.light.is_some());
                        // A dropped gate lets each save go on.
                        verdicts.recv().await
                    } else {
                        None
                    };
                    if let Some(Err(error)) = verdict {
                        let result = Err(error);
                        gated_stats.record(Work::Save, &result);
                        let _ = request.reply.send(result);
                        continue;
                    }
                }
                if store.send(request).await.is_err() {
                    break;
                }
            }
        });
        let gate = SaveGate {
            arrivals,
            verdict,
            open,
        };
        (Self { sender, stats }, gate)
    }

    #[cfg(test)]
    pub async fn save(&self, snapshot: Snapshot, points: Vec<RecordedPoint>) -> Result<(), String> {
        self.save_with_shifts(snapshot, points, Vec::new()).await
    }

    #[cfg(test)]
    pub async fn save_with_shifts(
        &self,
        snapshot: Snapshot,
        points: Vec<RecordedPoint>,
        shifts: Vec<SampleShift>,
    ) -> Result<(), String> {
        self.commit(SaveRequest {
            points,
            shifts,
            ..SaveRequest::new(snapshot)
        })
        .await
    }

    pub(super) async fn send(&self, op: Op) -> Result<Value, String> {
        let changes_sessions = op.changes_sessions();
        let (reply, result) = oneshot::channel();
        self.stats.queued.fetch_add(1, Ordering::Relaxed);
        if let Err(error) = self.sender.send(WriteRequest { op, reply }).await {
            let error = error.to_string();
            self.stats.record::<()>(Work::Save, &Err(error.clone()));
            return Err(error);
        }
        let answer = result.await.map_err(|error| error.to_string())??;
        if changes_sessions {
            self.stats.session_changes.send_modify(|count| *count += 1);
        }
        Ok(answer)
    }

    /// Counts the changes of stored sessions (FR-HIST-001).
    pub fn session_changes(&self) -> tokio::sync::watch::Receiver<u64> {
        self.stats.session_changes.subscribe()
    }

    /// Commits the snapshot with its rows, applies `shifts` to stored
    /// samples and appends the new samples and snippets (one transaction).
    pub async fn commit(&self, request: SaveRequest) -> Result<(), String> {
        self.send(Op::Save(Box::new(request))).await.map(|_| ())
    }

    /// Checkpoints the WAL into the database file, closes the connection
    /// and stops the writer. Later writes fail.
    pub async fn close(&self) -> Result<(), String> {
        self.send(Op::Close).await.map(|_| ())
    }

    /// Permanently deletes a session with all its rows.
    pub async fn delete(&self, id: String) -> Result<(), String> {
        self.send(Op::Delete(id)).await.map(|_| ())
    }

    /// Deletes an ended or recovered session from History (FR-REP-008).
    /// The session leaves the lists at once. A timer deletes its rows when
    /// `window` expires. Returns `{id, discard_after_utc, undo_ms}`.
    pub async fn delete_from_history(&self, id: String, window: Duration) -> Result<Value, String> {
        let result = self.send(Op::HistoryDelete { id, window }).await?;
        let writer = self.clone();
        tokio::spawn(async move {
            // The margin covers the millisecond rounding of the stored time.
            tokio::time::sleep(window + Duration::from_millis(50)).await;
            if let Err(error) = writer.send(Op::PurgeExpired).await {
                tracing::warn!(%error, "delete of expired sessions failed");
            }
        });
        Ok(result)
    }

    /// Restores a session deleted from History while its undo window is
    /// open (FR-REP-008). Returns `{id, status}`.
    pub async fn restore_to_history(&self, id: String) -> Result<Value, String> {
        self.send(Op::HistoryRestore(id)).await
    }

    /// Runs the recompute job of one session (FR-DATA-007).
    pub async fn recompute(&self, id: String, control_ms: u32) -> Result<Value, String> {
        self.send(Op::Recompute {
            id,
            control_ms: Some(control_ms),
        })
        .await
    }

    /// The metrics of the shots `numbers` of the stored session `id`, after
    /// the writes before this request (`live-metrics-consistency` D1). The
    /// answer has the form of `HistoryStore::session_metrics`, with the
    /// rows of these shots only.
    pub async fn shot_metrics(
        &self,
        id: String,
        numbers: Vec<usize>,
        control_ms: u32,
    ) -> Result<Value, String> {
        self.send(Op::ShotMetrics {
            id,
            numbers,
            control_ms,
        })
        .await
    }

    /// Corrects a shot of an ended or recovered session (FR-CAL-011,
    /// FR-CAL-014).
    pub async fn correct_shot(
        &self,
        id: String,
        correction: correction::ShotCorrection,
    ) -> Result<Value, String> {
        self.send(Op::CorrectShot { id, correction }).await
    }

    /// Changes the shot delay of an ended or recovered session (FR-PAR-014).
    pub async fn shot_delay(
        &self,
        id: String,
        delay_us: i64,
        fire_kind: Option<oosst_core::audio::FireKind>,
    ) -> Result<Value, String> {
        self.send(Op::ShotDelay {
            id,
            delay_us,
            fire_kind,
        })
        .await
    }

    /// Excludes a shot of an ended or recovered session from statistics,
    /// or includes it again (FR-SES-005).
    pub async fn exclude_shot(
        &self,
        id: String,
        request: exclusion::ShotExclusion,
    ) -> Result<Value, String> {
        self.send(Op::ExcludeShot { id, request }).await
    }

    /// Changes the kind of a shot of an ended or recovered session, with
    /// the new numbers and summary (FR-SES-011).
    pub async fn set_kind(
        &self,
        id: String,
        request: kind::ShotKindChange,
    ) -> Result<Value, String> {
        self.send(Op::SetKind { id, request }).await
    }

    /// Changes the title, notes, tags, conditions and the shooter of a
    /// stored session (FR-SES-008, FR-SES-013).
    pub async fn update_meta(
        &self,
        id: String,
        update: impl Into<metadata::MetaUpdate>,
    ) -> Result<Value, String> {
        let update = update.into();
        self.send(Op::Meta { id, update }).await
    }

    /// Adds, edits or deletes an annotation of session `id`
    /// (FR-COACH-005).
    pub async fn annotate(
        &self,
        id: String,
        change: annotations::AnnotationChange,
    ) -> Result<Value, String> {
        self.send(Op::Annotation { id, change }).await
    }

    /// Recalibrates an ended or recovered session from its raw detections
    /// (FR-CAL-014, FR-DATA-007).
    pub async fn recalibrate(
        &self,
        id: String,
        request: recalibration::Recalibration,
    ) -> Result<Value, String> {
        self.send(Op::Recalibrate { id, request }).await
    }

    /// The stored snapshot of a session (`None` when unknown).
    pub async fn stored_snapshot(&self, id: String) -> Result<Option<Snapshot>, String> {
        let value = self.send(Op::Snapshot(id)).await?;
        serde_json::from_value(value).map_err(error)
    }

    /// Stores the shot fingerprints of the default equipment profile.
    #[cfg(test)]
    pub async fn save_fingerprints(&self, fingerprints: Value) -> Result<(), String> {
        self.send(Op::Fingerprints(None, fingerprints))
            .await
            .map(|_| ())
    }

    /// Stores the shot fingerprints of the equipment profile `id`
    /// (FR-SHOT-005). An unknown id is an error.
    pub async fn save_equipment_fingerprints(
        &self,
        id: String,
        fingerprints: Value,
    ) -> Result<(), String> {
        self.send(Op::Fingerprints(Some(id), fingerprints))
            .await
            .map(|_| ())
    }

    /// Stores a new shooter from a validated patch and returns its row.
    pub async fn shooter_create(&self, patch: shooters::ShooterPatch) -> Result<Value, String> {
        self.send(Op::Shooter(None, patch)).await
    }

    /// Applies a validated patch to a shooter. Returns `Null` for an
    /// unknown id.
    pub async fn shooter_update(
        &self,
        id: String,
        patch: shooters::ShooterPatch,
    ) -> Result<Value, String> {
        self.send(Op::Shooter(Some(id), patch)).await
    }

    /// Gives the shooter `id`. Creates it with the validated `name` if the
    /// library has none (FR-HUB-008).
    pub async fn shooter_with_id(&self, id: String, name: String) -> Result<Value, String> {
        self.send(Op::ShooterWithId { id, name }).await
    }

    /// Gives the shooter with the validated `name`. Creates it if the
    /// library has none (FR-HUB-008).
    pub async fn shooter_named(&self, name: String) -> Result<Value, String> {
        self.send(Op::ShooterNamed(name)).await
    }

    /// Stores a new equipment profile from a validated patch.
    pub async fn equipment_create(
        &self,
        patch: equipment::EquipmentPatch,
    ) -> Result<Value, String> {
        self.send(Op::Equipment(None, patch)).await
    }

    /// Applies a validated patch to an equipment profile. Returns `Null`
    /// for an unknown id.
    pub async fn equipment_update(
        &self,
        id: String,
        patch: equipment::EquipmentPatch,
    ) -> Result<Value, String> {
        self.send(Op::Equipment(Some(id), patch)).await
    }

    /// The calibration profile of the equipment and the target. Creates an
    /// empty profile when none exists (FR-CAL-015).
    pub async fn calibration_profile(
        &self,
        equipment_id: String,
        target_id: String,
    ) -> Result<Value, String> {
        self.send(Op::CalibrationProfile {
            equipment_id,
            target_id,
        })
        .await
    }

    /// Appends an immutable calibration version and makes it current.
    /// Returns the version row (FR-CAL-015).
    pub async fn calibration_version_create(
        &self,
        version: calibration::NewVersion,
    ) -> Result<Value, String> {
        self.send(Op::CalibrationVersion(version)).await
    }

    /// Stores a validated custom or imported preset and returns its row
    /// (FR-MOD-005).
    pub async fn preset_create(&self, preset: mode_presets::NewPreset) -> Result<Value, String> {
        self.send(Op::PresetCreate(preset)).await
    }

    /// Replaces the name and the validated document of a stored preset.
    /// Returns `Null` for an unknown id (FR-MOD-005).
    pub async fn preset_update(
        &self,
        id: String,
        name: String,
        json: String,
    ) -> Result<Value, String> {
        self.send(Op::PresetUpdate(id, name, json)).await
    }

    /// Deletes a stored preset. Returns true when it existed (FR-MOD-005).
    pub async fn preset_delete(&self, id: String) -> Result<bool, String> {
        self.send(Op::PresetDelete(id))
            .await
            .map(|deleted| deleted == Value::Bool(true))
    }

    /// Stores a validated custom target and returns its row (FR-SCO-008).
    pub async fn target_create(
        &self,
        id: String,
        name: String,
        json: String,
    ) -> Result<Value, String> {
        self.send(Op::TargetCreate(id, name, json)).await
    }

    /// Replaces a custom target; the version grows by 1. Returns `Null` for
    /// an unknown id (FR-SCO-008).
    pub async fn target_update(
        &self,
        id: String,
        name: String,
        json: String,
    ) -> Result<Value, String> {
        self.send(Op::TargetUpdate(id, name, json)).await
    }

    /// Deletes a custom target. Returns true when it existed (FR-SCO-008).
    pub async fn target_delete(&self, id: String) -> Result<bool, String> {
        self.send(Op::TargetDelete(id))
            .await
            .map(|deleted| deleted == Value::Bool(true))
    }

    /// Restores the backup `name` after a safety backup (FR-SET-009).
    pub async fn restore_backup(
        &self,
        library: std::path::PathBuf,
        name: String,
    ) -> Result<Value, String> {
        self.send(Op::Restore(library, name)).await
    }

    /// Deletes every stored session after a safety backup (FR-SET-009).
    pub async fn delete_sessions(&self, library: std::path::PathBuf) -> Result<Value, String> {
        self.send(Op::DeleteSessions(library)).await
    }

    /// Imports a checked `.oosst` file in one transaction (FR-DATA-005).
    /// Returns `{status, id, …}`; `status` `conflict` changes nothing.
    pub async fn import_session(
        &self,
        path: std::path::PathBuf,
        id: String,
        on_conflict: archive::OnConflict,
    ) -> Result<Value, String> {
        self.send(Op::Import(path, id, on_conflict)).await
    }

    /// Stores a paired client with the hash of its token (FR-NET-003).
    pub async fn paired_client(&self, client: paired::NewClient) -> Result<(), String> {
        self.send(Op::PairedClient(client)).await.map(|_| ())
    }

    /// Sets `last_seen_utc` of a paired client (FR-NET-006).
    pub async fn paired_seen(&self, client_id: String, utc: String) -> Result<(), String> {
        self.send(Op::PairedSeen(client_id, utc)).await.map(|_| ())
    }

    /// Deletes a paired client. Returns true when it existed (FR-NET-006).
    pub async fn paired_delete(&self, client_id: String) -> Result<bool, String> {
        self.send(Op::PairedDelete(client_id))
            .await
            .map(|deleted| deleted == Value::Bool(true))
    }

    /// The persistent station id (FR-NET-004, docs/16 §4.5). The first
    /// call stores `candidate`. Each later call gives the stored id.
    pub async fn station_id(&self, candidate: String) -> Result<String, String> {
        match self.send(Op::StationId(candidate)).await? {
            Value::String(id) => Ok(id),
            other => Err(format!("station id is not a string: {other}")),
        }
    }

    /// Stores a selected sensor; `None` forgets it (FR-SEN-002).
    pub async fn select_sensor(
        &self,
        id: String,
        selection: Option<crate::sensors::Selection>,
    ) -> Result<(), String> {
        self.send(Op::SelectSensor(id, selection)).await.map(|_| ())
    }

    /// Stores the imported comparison results; `None` removes them (FR-REP-012).
    pub async fn store_comparisons(
        &self,
        document: Option<oosst_core::comparison::ReferenceResults>,
    ) -> Result<(), String> {
        self.send(Op::Comparisons(document)).await.map(|_| ())
    }

    /// Stores a row of the collection journal of a hub (FR-HUB-007).
    pub async fn collected(
        &self,
        station_id: String,
        session_id: String,
        entry: collected::Entry,
    ) -> Result<(), String> {
        self.send(Op::Collected(station_id, session_id, Some(entry)))
            .await
            .map(|_| ())
    }

    /// Deletes a row of the collection journal of a hub (FR-HUB-007).
    pub async fn forget_collected(
        &self,
        station_id: String,
        session_id: String,
    ) -> Result<(), String> {
        self.send(Op::Collected(station_id, session_id, None))
            .await
            .map(|_| ())
    }
}

/// The test side of [`HistoryWriter::gated`].
#[cfg(test)]
pub struct SaveGate {
    pub(super) arrivals: mpsc::UnboundedReceiver<bool>,
    pub(super) verdict: mpsc::UnboundedSender<Result<(), String>>,
    pub(super) open: Arc<std::sync::atomic::AtomicBool>,
}

#[cfg(test)]
impl SaveGate {
    /// `true` lets each later save go on. `false` holds each later save.
    pub fn set_open(&self, open: bool) {
        self.open.store(open, Ordering::Relaxed);
    }

    /// True when a full save comes to the gate within `time`.
    pub async fn full_save_within(&mut self, time: Duration) -> bool {
        matches!(
            tokio::time::timeout(time, self.arrivals.recv()).await,
            Ok(Some(false))
        )
    }

    /// Waits until a save is at the gate. True for a light write.
    pub async fn arrived(&mut self) -> bool {
        tokio::time::timeout(Duration::from_secs(10), self.arrivals.recv())
            .await
            .expect("a save within 10 s")
            .expect("gated writer")
    }

    /// Lets one save go on.
    pub fn release(&self) {
        self.verdict.send(Ok(())).expect("gated writer");
    }

    /// Makes one save fail.
    pub fn fail(&self) {
        self.verdict
            .send(Err("test storage failure".to_owned()))
            .expect("gated writer");
    }
}
