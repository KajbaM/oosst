//! Saves and deletes a session.

#[cfg(test)]
use super::Extra;
use super::{
    calibration, error, rows, schema, session_settings_json, stored, LightWrite, SaveRequest,
    Writer,
};
#[cfg(test)]
use crate::Snapshot;
use rusqlite::{params, Connection, OptionalExtension};
use std::{sync::atomic::Ordering, time::Instant};

pub(super) fn delete(connection: &mut Connection, id: &str) -> Result<(), String> {
    let transaction = connection.transaction().map_err(error)?;
    // `aim_sample` (version 1) has no cascade; the docs/16 rows cascade.
    transaction
        .execute("DELETE FROM aim_sample WHERE session_id=?1", [id])
        .map_err(error)?;
    transaction
        .execute("DELETE FROM session WHERE id=?1", [id])
        .map_err(error)?;
    transaction.commit().map_err(error)
}

pub(super) fn save(writer: &mut Writer, request: &SaveRequest) -> Result<(), String> {
    if let Some(light) = request.light {
        return save_light(writer, request, light);
    }
    let snapshot = &*request.snapshot;
    let Some(id) = snapshot.session_id.as_ref() else {
        return Ok(());
    };
    let text = rows::snapshot_json(snapshot, &mut writer.cache)?;
    writer
        .stats
        .snapshot_bytes
        .store(text.len() as u64, Ordering::Relaxed);
    debug_assert_eq!(
        Some(&text),
        stored::text(snapshot).ok().as_ref(),
        "snapshot_json without the shot list"
    );
    let summary = snapshot
        .summary
        .as_ref()
        .map(serde_json::to_string)
        .transpose()
        .map_err(error)?;
    // The discard commits after the undo window (docs/16 §4.6).
    let discard_after = (snapshot.status == "discarded")
        .then_some(snapshot.discard_at_us)
        .flatten()
        .map(|at| {
            format!(
                "+{:.3} seconds",
                (at - snapshot.now_us).max(0) as f64 / 1_000_000.0
            )
        });
    let transaction = writer.connection.transaction().map_err(error)?;
    let exists = transaction
        .query_row("SELECT 1 FROM session WHERE id=?1", [id], |_| Ok(()))
        .optional()
        .map_err(error)?
        .is_some();
    if !exists {
        // The row keeps its copy: the user can delete a custom target
        // after the session, while later writes of the session come.
        let target =
            crate::target_data(&snapshot.target_id).ok_or("Unknown target while saving history")?;
        // The preset that the engine runs (FR-MOD-005). A later change of
        // a custom preset in `mode_preset` does not change the copy.
        let preset = request.preset_json.clone().or_else(|| {
            snapshot
                .preset_id
                .as_deref()
                .and_then(crate::presets::document)
                .map(|preset| preset.to_string())
        });
        transaction
            .execute(
                "INSERT INTO session(id,title,target_id,input_mode,status,duration_us,snapshot_json,target_json,
                    core_version,mode_preset_json,settings_json,shooter_id,equipment_id,discipline_id,fire_mode)
                VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
                params![
                    id,
                    snapshot.title,
                    snapshot.target_id,
                    snapshot.input_mode,
                    snapshot.status,
                    snapshot.elapsed_us,
                    text,
                    target,
                    env!("CARGO_PKG_VERSION"),
                    preset,
                    session_settings_json(&request.settings)?,
                    snapshot.shooter_id,
                    snapshot.equipment_id,
                    snapshot.discipline_id,
                    snapshot.fire_mode.map(oosst_core::audio::SessionFireMode::as_str)
                ],
            )
            .map_err(error)?;
    }
    transaction
        .execute(
            &format!(
                "UPDATE session SET title=?2,status=?3,duration_us=?4,snapshot_json=?5,
                updated_utc={now},preview=?6,projectile_mm=?7,summary_json=?8,computed_with=?9,
                notes=?11,tags_json=?12,conditions_json=?13,shooter_id=?14,
                ended_utc=CASE WHEN ?3 IN ('ended','recovered') THEN coalesce(ended_utc,{now}) END,
                discard_after_utc=CASE WHEN ?10 IS NULL THEN NULL ELSE strftime('%Y-%m-%dT%H:%M:%fZ','now',?10) END
                WHERE id=?1",
                now = schema::NOW_UTC
            ),
            params![
                id,
                snapshot.title,
                snapshot.status,
                snapshot.elapsed_us,
                text,
                snapshot.preview,
                snapshot.projectile_mm,
                summary,
                oosst_core::VERSION,
                discard_after,
                snapshot.notes,
                serde_json::to_string(&snapshot.tags).map_err(error)?,
                serde_json::to_string(&snapshot.conditions).map_err(error)?,
                snapshot.shooter_id
            ],
        )
        .map_err(error)?;
    // Events first: shots and chunks resolve their version from them.
    calibration::insert_events(&transaction, id, &request.calibration_events)?;
    rows::sync(
        &transaction,
        id,
        snapshot,
        &request.extra,
        &mut writer.cache,
    )?;
    calibration::resolve_shots(&transaction, id)?;
    writer.aim.write(&transaction, request)?;
    writer.streams.write(&transaction, request)?;
    // A retroactive zero correction of the live session copies the
    // versions in its scope with Z + Δ, so a recompute from raw
    // detections gives the moved samples (docs/16 §4.7a).
    for shift in &request.shifts {
        let Some(applied_us) = shift.applied_us else {
            continue;
        };
        if shift.from_us.is_some_and(|from| from >= applied_us) {
            continue;
        }
        calibration::derive_in_scope(
            &transaction,
            id,
            shift.from_us,
            Some(applied_us),
            calibration::VersionReason::LastShot,
            |params| {
                let mut params = params.clone();
                params.zero_mm[0] += shift.dx_mm;
                params.zero_mm[1] += shift.dy_mm;
                params
            },
        )?;
    }
    for snippet in &request.snippets {
        rows::insert_snippet(&transaction, id, snippet)?;
    }
    writer.commit_started = Some(Instant::now());
    transaction.commit().map_err(error)
}

/// The light periodic write (FR-DATA-002, docs/16 §5): the new stream
/// samples, `duration_us` and `updated_utc` in one transaction. It does not
/// write `snapshot_json` or the rows of the snapshot. The actor sends it
/// only when the session state did not change since its last full write,
/// so the request has no shift, snippet or calibration event.
pub(super) fn save_light(
    writer: &mut Writer,
    request: &SaveRequest,
    light: LightWrite,
) -> Result<(), String> {
    debug_assert!(
        request.shifts.is_empty()
            && request.snippets.is_empty()
            && request.calibration_events.is_empty(),
        "a light write carries only stream samples"
    );
    let Some(id) = request.snapshot.session_id.as_ref() else {
        return Ok(());
    };
    let transaction = writer.connection.transaction().map_err(error)?;
    writer.aim.write(&transaction, request)?;
    writer.streams.write(&transaction, request)?;
    transaction
        .execute(
            &format!(
                "UPDATE session SET duration_us=?2,updated_utc={now} WHERE id=?1",
                now = schema::NOW_UTC
            ),
            params![id, light.duration_us],
        )
        .map_err(error)?;
    writer.commit_started = Some(Instant::now());
    transaction.commit().map_err(error)
}

/// The time in ms of the row compare of a full write (`rows::sync` with a
/// filled row cache, so no row changes), for the actor load test
/// (NFR-REL-002, `shot-work-flat` design D1). It writes in a transaction
/// that it rolls back.
#[cfg(test)]
pub(crate) fn row_compare_ms(path: &std::path::Path, snapshot: &Snapshot, extra: &Extra) -> f64 {
    let Some(id) = snapshot.session_id.as_deref() else {
        return 0.0;
    };
    let mut connection = Connection::open(path).expect("row compare connection");
    let transaction = connection.transaction().expect("transaction");
    let mut cache = rows::RowCache::default();
    rows::sync(&transaction, id, snapshot, extra, &mut cache).expect("fill the row cache");
    let started = std::time::Instant::now();
    rows::sync(&transaction, id, snapshot, extra, &mut cache).expect("row compare");
    started.elapsed().as_secs_f64() * 1000.0
}

/// Runs the row sync of a full write for each snapshot of `snapshots`,
/// with one row cache, and commits. Returns the number of formatted shot
/// rows of each sync (`shot-work-flat` D5).
#[cfg(test)]
pub(crate) fn shot_formats(
    path: &std::path::Path,
    snapshots: &[&Snapshot],
    extra: &Extra,
) -> Vec<usize> {
    let mut connection = Connection::open(path).expect("row sync connection");
    let transaction = connection.transaction().expect("transaction");
    let mut cache = rows::RowCache::default();
    let mut formats = Vec::new();
    for snapshot in snapshots {
        let id = snapshot.session_id.as_deref().expect("stored session");
        let before = cache.shot_formats;
        rows::sync(&transaction, id, snapshot, extra, &mut cache).expect("row sync");
        formats.push(cache.shot_formats - before);
    }
    transaction.commit().expect("commit");
    formats
}

/// Runs the row sync of a full write for each snapshot of `snapshots`,
/// with one row cache, and commits after each sync. Returns the number of
/// shot rows that wait for an episode or sound event link after each sync
/// (`shot-work-flat` task 4.1).
#[cfg(test)]
pub(crate) fn link_waits(
    path: &std::path::Path,
    snapshots: &[&Snapshot],
    extra: &Extra,
) -> Vec<usize> {
    let mut connection = Connection::open(path).expect("row sync connection");
    let mut cache = rows::RowCache::default();
    let mut waits = Vec::new();
    for snapshot in snapshots {
        let id = snapshot.session_id.as_deref().expect("stored session");
        let transaction = connection.transaction().expect("transaction");
        rows::sync(&transaction, id, snapshot, extra, &mut cache).expect("row sync");
        transaction.commit().expect("commit");
        waits.push(cache.unlinked_count());
    }
    waits
}

/// The `snapshot_json` text of each snapshot of `snapshots`, made with one
/// row cache as a sequence of full writes makes it (`shot-work-flat` task
/// 4.1).
#[cfg(test)]
pub(crate) fn snapshot_texts(snapshots: &[&Snapshot]) -> Vec<String> {
    let mut cache = rows::RowCache::default();
    snapshots
        .iter()
        .map(|snapshot| rows::snapshot_json(snapshot, &mut cache).expect("snapshot json"))
        .collect()
}

/// The time in ms of `snapshot_json` of a full write with a filled row
/// cache (no shot changed), for the actor load test (NFR-REL-002,
/// `shot-work-flat` task 4.1).
#[cfg(test)]
pub(crate) fn snapshot_json_ms(snapshot: &Snapshot) -> f64 {
    let mut cache = rows::RowCache::default();
    rows::snapshot_json(snapshot, &mut cache).expect("fill the text cache");
    let started = std::time::Instant::now();
    rows::snapshot_json(snapshot, &mut cache).expect("snapshot json");
    started.elapsed().as_secs_f64() * 1000.0
}

/// Writes every normalised row of the stored session again with an empty
/// row cache, as the first write of a session does (`shot-work-flat` task
/// 2.1). The upserts keep the row ids.
#[cfg(test)]
pub(crate) fn full_row_rewrite(path: &std::path::Path, snapshot: &Snapshot, extra: &Extra) {
    let id = snapshot.session_id.as_deref().expect("stored session");
    let mut connection = Connection::open(path).expect("rewrite connection");
    let transaction = connection.transaction().expect("transaction");
    rows::sync(
        &transaction,
        id,
        snapshot,
        extra,
        &mut rows::RowCache::default(),
    )
    .expect("full rewrite");
    transaction.commit().expect("commit");
}
