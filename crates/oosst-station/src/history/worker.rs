//! The writer thread: it runs each operation on the read-write connection.

use super::{
    aim, annotations, archive, backups, calibration, collected, comparisons, correction,
    custom_targets, delay, delete, equipment, error, exclusion, kind, metadata, metrics_rows,
    mode_presets, now_utc, paired, profile_delete, recalibration, recompute, removal, rows, save,
    schema, sensors, shooters, station, stored, streams, HistoryStats, Op, OP_KINDS,
};
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::{
    sync::{atomic::Ordering, Arc},
    time::Instant,
};

/// State of the writer thread.
pub(super) struct Writer {
    pub(super) connection: Connection,
    pub(super) cache: rows::RowCache,
    pub(super) aim: aim::AimStreams,
    pub(super) streams: streams::AuxStreams,
    pub(super) stats: Arc<HistoryStats>,
    /// The start of the commit of the save that runs now
    /// (`windows-write-cost` design D1).
    pub(super) commit_started: Option<Instant>,
}

impl Writer {
    /// Checkpoints the WAL and closes the connection (`Op::Close`).
    pub(super) fn close(self) -> Result<Value, String> {
        self.connection
            .execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")
            .map_err(error)?;
        self.connection
            .close()
            .map(|()| Value::Null)
            .map_err(|(_, failure)| error(failure))
    }

    /// Runs `op`. A panic in an operation is an error of this operation
    /// only (NFR-REL-017): the unwind rolls the transaction back, and the
    /// writer thread continues, so the station can save the next shot.
    pub(super) fn run(&mut self, op: &Op) -> Result<Value, String> {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.handle(op)));
        result.unwrap_or_else(|_| {
            // The operation can have stopped between two changes of them.
            self.forget_all();
            tracing::error!(
                kind = OP_KINDS[usize::from(op.kind())],
                "History operation panicked"
            );
            Err("Internal error in the History writer. Read the station log".to_owned())
        })
    }

    /// True while the session actor saves a session (NFR-REL-017). At the
    /// start of the station, `settle` closed each interrupted session.
    pub(super) fn records(&self) -> bool {
        let open = self
            .connection
            .prepare_cached(
                "SELECT 1 FROM session WHERE status IN ('created','running','paused') LIMIT 1",
            )
            .and_then(|mut statement| statement.exists([]));
        // A database error: do not start more work.
        open.unwrap_or(true)
    }

    pub(super) fn handle(&mut self, op: &Op) -> Result<Value, String> {
        match op {
            #[cfg(test)]
            Op::Panic => panic!("test panic in the History writer"),
            // The writer thread closes the connection itself.
            Op::Close => Err("history writer closed".to_owned()),
            Op::Save(request) => {
                let backup = (self.aim.clone(), self.streams.clone());
                let result = save(self, request);
                if result.is_err() {
                    // The transaction rolled back: forget what it wrote.
                    (self.aim, self.streams) = backup;
                    self.cache.clear();
                } else {
                    self.stats
                        .snippets
                        .fetch_add(request.snippets.len() as u64, Ordering::Relaxed);
                }
                result.map(|()| Value::Null)
            }
            Op::Delete(id) => {
                self.cache.clear();
                self.aim.forget(id);
                self.streams.forget(id);
                delete(&mut self.connection, id).map(|()| Value::Null)
            }
            Op::HistoryDelete { id, window } => {
                removal::mark_deleted(&self.connection, id, *window)
            }
            Op::HistoryRestore(id) => removal::restore(&self.connection, id),
            Op::PurgeExpired => {
                let expired = removal::expired(&self.connection)?;
                for id in &expired {
                    self.cache.clear();
                    self.aim.forget(id);
                    self.streams.forget(id);
                    delete(&mut self.connection, id)?;
                }
                Ok(json!({ "deleted": expired }))
            }
            Op::Recompute { id, control_ms } => {
                self.cache.clear();
                let result = recompute::run(&mut self.connection, id, *control_ms);
                if result.is_ok() {
                    self.stats.recomputed.fetch_add(1, Ordering::Relaxed);
                }
                result
            }
            Op::ShotMetrics {
                id,
                numbers,
                control_ms,
            } => metrics_rows(&self.connection, id, *control_ms, Some(numbers))
                .map(|rows| rows.unwrap_or(Value::Null)),
            Op::CorrectShot { id, correction } => {
                self.cache.clear();
                self.aim.forget(id);
                correction::run(&mut self.connection, id, correction)
            }
            Op::ExcludeShot { id, request } => {
                self.cache.clear();
                exclusion::run(&mut self.connection, id, request)
            }
            Op::ShotDelay {
                id,
                delay_us,
                fire_kind,
            } => {
                self.cache.clear();
                delay::run(&mut self.connection, id, *delay_us, *fire_kind)
            }
            Op::SetKind { id, request } => {
                self.cache.clear();
                kind::run(&mut self.connection, id, request)
            }
            Op::Meta { id, update } => metadata::run(&mut self.connection, id, update.clone()),
            Op::Annotation { id, change } => annotations::run(&mut self.connection, id, change),
            Op::Recalibrate { id, request } => {
                self.cache.clear();
                self.aim.forget(id);
                recalibration::run(&mut self.connection, id, request)
            }
            Op::Snapshot(id) => stored::read(&self.connection, id)?
                .map_or(Ok(Value::Null), |snapshot| {
                    serde_json::to_value(snapshot).map_err(error)
                }),
            Op::Fingerprints(id, value) => {
                let changed = self
                    .connection
                    .execute(
                        &format!(
                            "UPDATE equipment_profile SET fingerprints_json=?1,updated_utc={}
                            WHERE id=coalesce(?2,
                            (SELECT id FROM equipment_profile ORDER BY created_utc,id LIMIT 1))",
                            schema::NOW_UTC
                        ),
                        params![value.to_string(), id],
                    )
                    .map_err(error)?;
                match id {
                    Some(id) if changed == 0 => Err(format!("Equipment profile {id} not found")),
                    _ => Ok(Value::Null),
                }
            }
            Op::Shooter(None, patch) => shooters::create(&self.connection, patch),
            Op::Shooter(Some(id), patch) => shooters::update(&self.connection, id, patch),
            Op::ShooterWithId { id, name } => shooters::with_id(&self.connection, id, name),
            Op::ShooterNamed(name) => shooters::named(&self.connection, name),
            Op::Equipment(None, patch) => equipment::create(&self.connection, patch),
            Op::Equipment(Some(id), patch) => equipment::update(&self.connection, id, patch),
            Op::ShooterDelete(id) => {
                profile_delete::answer(profile_delete::shooter(&mut self.connection, id)?)
            }
            Op::EquipmentDelete(id) => {
                profile_delete::answer(profile_delete::equipment(&mut self.connection, id)?)
            }
            Op::CalibrationProfile {
                equipment_id,
                target_id,
            } => calibration::profile(&self.connection, equipment_id, target_id),
            Op::CalibrationVersion(version) => {
                calibration::create_version(&mut self.connection, version)
            }
            Op::PresetCreate(preset) => mode_presets::insert(&self.connection, preset),
            Op::PresetUpdate(id, name, json) => {
                mode_presets::update(&self.connection, id, name, json)
            }
            Op::PresetDelete(id) => mode_presets::delete(&self.connection, id),
            Op::TargetCreate(id, name, json) => {
                custom_targets::insert(&self.connection, id, name, json)
            }
            Op::TargetUpdate(id, name, json) => {
                custom_targets::update(&self.connection, id, name, json)
            }
            Op::TargetDelete(id) => custom_targets::delete(&self.connection, id),
            Op::Import(path, id, on_conflict) => {
                self.forget_all();
                let answer = archive::import(&mut self.connection, path, id, *on_conflict)?;
                self.recompute_import(&answer);
                Ok(answer)
            }
            Op::Restore(library, name) => {
                self.forget_all();
                backups::restore(&mut self.connection, library, name, &now_utc())
            }
            Op::DeleteSessions(library) => {
                self.forget_all();
                backups::delete_sessions(&mut self.connection, library, &now_utc())
            }
            Op::PairedClient(client) => paired::insert(&self.connection, client),
            Op::PairedSeen(id, utc) => paired::seen(&self.connection, id, utc),
            Op::PairedDelete(id) => paired::delete(&self.connection, id),
            Op::StationId(candidate) => station::station_id(&self.connection, candidate),
            Op::SelectSensor(id, selection) => {
                sensors::store(&self.connection, id, selection.as_ref())
            }
            Op::Comparisons(document) => comparisons::store(&self.connection, document.as_ref()),
            Op::Collected(station, session, entry) => {
                collected::store(&self.connection, station, session, entry)
            }
        }
    }
}

impl Writer {
    /// Forgets the rows and streams written last: the operation replaces
    /// stored sessions.
    pub(super) fn forget_all(&mut self) {
        self.cache.clear();
        self.aim = aim::AimStreams::default();
        self.streams = streams::AuxStreams::default();
    }

    /// Recomputes an imported session that another core version derived
    /// (FR-SCO-009, docs/16 §6). The answer of the import comes after it, so
    /// each later read has the values of this core version. A failure keeps
    /// the imported session: the next start recomputes it.
    pub(super) fn recompute_import(&mut self, answer: &Value) {
        if !matches!(
            answer["status"].as_str(),
            Some("imported" | "replaced" | "copied")
        ) {
            return;
        }
        let id = answer["id"].as_str().unwrap_or_default().to_owned();
        let result = recompute::stale_sessions(&self.connection).and_then(|stale| {
            if !stale.contains(&id) {
                return Ok(Value::Null);
            }
            self.handle(&Op::Recompute {
                id: id.clone(),
                control_ms: oosst_core::metrics::default_control_ms(),
            })
        });
        if let Err(message) = result {
            tracing::warn!(%id, %message, "recompute of the imported session failed");
        }
    }
}
