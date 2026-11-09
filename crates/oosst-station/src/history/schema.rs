//! Library schema and numbered, forward-only migrations (docs/16 §1.6,
//! §4; FR-DATA-001, NFR-DATA-001, A12).
//!
//! `PRAGMA user_version` holds the schema version. Each migration runs in
//! one transaction with the version bump, so a crash leaves the database at
//! the old or the new version, never between them. Before the station
//! migrates an existing library, it writes a copy to
//! `backups/pre-migration-v<old>.db` next to the database.
//!
//! - Version 1: the first station schema (`session` with the snapshot JSON,
//!   `shot`, `aim_sample`).
//! - Version 2: the docs/16 tables (§4.3–§4.5). Episodes, phases, series,
//!   sound events and audit entries move from the snapshot JSON into rows.
//!   Version-1 traces stay in `aim_sample` (read-only); new sessions store
//!   `aim.v1` stream chunks.
//! - Version 3: the `shooter` table (docs/16 §4.1, FR-PRO-001).
//! - Version 4: `equipment_profile.projectile_mm`, the projectile override
//!   of the equipment (docs/16 §4.7a, FR-PRO-002).

use rusqlite::{params, Connection, Transaction};
use std::path::Path;

/// `PRAGMA application_id` = "OOST" (docs/16 §1.6).
pub const APPLICATION_ID: u32 = 0x4F4F_5354;
/// Schema version written by this build.
pub const LATEST_VERSION: u32 = 4;

/// Version 1, as the first station release created it. Never change it:
/// fixture databases of that release depend on it (NFR-DATA-001).
const V1: &str = "
    CREATE TABLE IF NOT EXISTS session (
        id TEXT PRIMARY KEY,title TEXT NOT NULL,target_id TEXT NOT NULL,input_mode TEXT NOT NULL,status TEXT NOT NULL,
        started_utc TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
        updated_utc TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
        duration_us INTEGER NOT NULL,snapshot_json TEXT NOT NULL,target_json TEXT NOT NULL,core_version TEXT NOT NULL);
    CREATE TABLE IF NOT EXISTS shot (session_id TEXT NOT NULL REFERENCES session(id),number INTEGER NOT NULL,
        t_us INTEGER NOT NULL,episode_start_us INTEGER NOT NULL,snapshot_json TEXT NOT NULL,PRIMARY KEY(session_id,number));
    CREATE TABLE IF NOT EXISTS aim_sample (session_id TEXT NOT NULL REFERENCES session(id),seq INTEGER NOT NULL,
        t_us INTEGER NOT NULL,episode_start_us INTEGER NOT NULL,x_mm REAL NOT NULL,y_mm REAL NOT NULL,
        break_before INTEGER NOT NULL,PRIMARY KEY(session_id,seq));
    CREATE INDEX IF NOT EXISTS aim_episode_time ON aim_sample(session_id,episode_start_us,t_us);
    PRAGMA application_id=1330598740;";

/// Version 2 tables (docs/16 §4.1, §4.3–§4.5). Station key columns that
/// docs/16 does not list are listed in docs/16 §4.7a.
const V2_TABLES: &str = r#"
    CREATE TABLE schema_migration (version INTEGER PRIMARY KEY, applied_utc TEXT NOT NULL);
    ALTER TABLE session ADD COLUMN shooter_id TEXT;
    ALTER TABLE session ADD COLUMN equipment_id TEXT;
    ALTER TABLE session ADD COLUMN calibration_profile_id TEXT;
    ALTER TABLE session ADD COLUMN discipline_id TEXT;
    ALTER TABLE session ADD COLUMN distance_m REAL;
    ALTER TABLE session ADD COLUMN print_scale REAL;
    ALTER TABLE session ADD COLUMN projectile_mm REAL;
    ALTER TABLE session ADD COLUMN fire_mode TEXT;
    ALTER TABLE session ADD COLUMN mode_preset_json TEXT;
    ALTER TABLE session ADD COLUMN settings_json TEXT;
    ALTER TABLE session ADD COLUMN mono_origin_ns INTEGER;
    ALTER TABLE session ADD COLUMN ended_utc TEXT;
    ALTER TABLE session ADD COLUMN preview INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE session ADD COLUMN discard_after_utc TEXT;
    ALTER TABLE session ADD COLUMN notes TEXT NOT NULL DEFAULT '';
    ALTER TABLE session ADD COLUMN tags_json TEXT NOT NULL DEFAULT '[]';
    ALTER TABLE session ADD COLUMN conditions_json TEXT NOT NULL DEFAULT '{}';
    ALTER TABLE session ADD COLUMN summary_json TEXT;
    ALTER TABLE session ADD COLUMN computed_with TEXT;
    UPDATE session SET computed_with=core_version,
        projectile_mm=json_extract(snapshot_json,'$.projectile_mm'),
        preview=coalesce(json_extract(snapshot_json,'$.preview'),0),
        summary_json=json_extract(snapshot_json,'$.summary'),
        ended_utc=CASE WHEN status IN ('ended','recovered') THEN updated_utc END;

    ALTER TABLE shot RENAME TO shot_v1;
    CREATE TABLE shot (
        id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
        series_id TEXT, episode_id TEXT, number INTEGER NOT NULL, number_in_series INTEGER,
        display_number INTEGER, kind TEXT NOT NULL, status TEXT NOT NULL, out_of_window INTEGER NOT NULL,
        target_id TEXT NOT NULL, source TEXT NOT NULL, sound_event_id TEXT, t_shot_us INTEGER NOT NULL,
        t_onset_us INTEGER, av_offset_us INTEGER, interp_json TEXT, calib_version_id TEXT,
        x_mm REAL NOT NULL, y_mm REAL NOT NULL, score_int INTEGER NOT NULL, score_tenths INTEGER NOT NULL,
        counted_tenths INTEGER NOT NULL, counted_int INTEGER NOT NULL, inner_ten INTEGER NOT NULL,
        ring INTEGER, direction_deg REAL, dist_mm REAL, created_utc TEXT NOT NULL,
        episode_start_us INTEGER NOT NULL, snapshot_json TEXT NOT NULL, UNIQUE(session_id, number));
    CREATE TABLE shot_metric (
        shot_id TEXT NOT NULL REFERENCES shot(id) ON DELETE CASCADE, key TEXT NOT NULL,
        value REAL NOT NULL, computed_with TEXT NOT NULL, PRIMARY KEY(shot_id, key));
    CREATE TABLE phase (
        id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
        kind TEXT NOT NULL, "index" INTEGER NOT NULL, target_id TEXT, t_start_us INTEGER,
        t_end_us INTEGER, params_json TEXT NOT NULL, UNIQUE(session_id, "index"));
    CREATE TABLE pause_interval (
        id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
        t_start_us INTEGER NOT NULL, t_end_us INTEGER, UNIQUE(session_id, t_start_us));
    CREATE TABLE series (
        id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
        phase_id TEXT, run INTEGER NOT NULL, "index" INTEGER NOT NULL, kind TEXT NOT NULL,
        window_index INTEGER, t_start_us INTEGER, t_end_us INTEGER, summary_json TEXT NOT NULL,
        UNIQUE(session_id, run, kind, "index"));
    CREATE TABLE episode (
        id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
        number INTEGER NOT NULL, t_start_us INTEGER NOT NULL, t_end_us INTEGER NOT NULL, shot_id TEXT,
        kind TEXT NOT NULL, stored INTEGER NOT NULL, quality_json TEXT NOT NULL, UNIQUE(session_id, number));
    CREATE TABLE sound_event (
        id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
        number INTEGER NOT NULL, t_onset_us INTEGER NOT NULL, features_json TEXT NOT NULL,
        similarity REAL, decision TEXT NOT NULL, reason TEXT, shot_id TEXT, snippet_attachment_id TEXT,
        detail_json TEXT NOT NULL, UNIQUE(session_id, number));
    CREATE TABLE audit_entry (
        id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
        ref TEXT NOT NULL, created_utc TEXT NOT NULL, actor TEXT NOT NULL, action TEXT NOT NULL,
        payload_json TEXT NOT NULL, UNIQUE(session_id, ref));
    CREATE TABLE attachment (
        id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
        kind TEXT NOT NULL, t_us INTEGER, mime TEXT NOT NULL, meta_json TEXT NOT NULL, data BLOB NOT NULL);
    CREATE TABLE stream (
        id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
        kind TEXT NOT NULL, source_json TEXT NOT NULL, layout TEXT NOT NULL, rate_hz REAL,
        meta_json TEXT NOT NULL, clock_json TEXT NOT NULL, created_utc TEXT NOT NULL);
    CREATE TABLE stream_chunk (
        stream_id TEXT NOT NULL REFERENCES stream(id) ON DELETE CASCADE, chunk_index INTEGER NOT NULL,
        t0_us INTEGER NOT NULL, t1_us INTEGER NOT NULL, n INTEGER NOT NULL, codec TEXT NOT NULL,
        calib_version_id TEXT, data BLOB NOT NULL, PRIMARY KEY(stream_id, chunk_index));
    CREATE INDEX stream_chunk_time ON stream_chunk(stream_id, t0_us);
    CREATE TABLE equipment_profile (
        id TEXT PRIMARY KEY, shooter_id TEXT, name TEXT NOT NULL, gun_type TEXT NOT NULL,
        camera_json TEXT NOT NULL DEFAULT '{}', detection_json TEXT NOT NULL DEFAULT '{}',
        audio_json TEXT NOT NULL DEFAULT '{}', fingerprints_json TEXT NOT NULL DEFAULT '{}',
        notes TEXT NOT NULL DEFAULT '', created_utc TEXT NOT NULL, updated_utc TEXT NOT NULL);
    CREATE TABLE app_setting (key TEXT PRIMARY KEY, value_json TEXT NOT NULL, updated_utc TEXT NOT NULL);
"#;

/// Version 3: shooter profiles (docs/16 §4.1, FR-PRO-001). An archived
/// shooter keeps its row, so its sessions stay readable.
const V3_SHOOTER: &str = "
    CREATE TABLE shooter (
        id TEXT PRIMARY KEY, name TEXT NOT NULL,
        handedness TEXT NOT NULL DEFAULT 'right' CHECK(handedness IN ('right','left')),
        dominant_eye TEXT NOT NULL DEFAULT 'right' CHECK(dominant_eye IN ('right','left')),
        birth_year INTEGER, notes TEXT NOT NULL DEFAULT '', prefs_json TEXT NOT NULL DEFAULT '{}',
        created_utc TEXT NOT NULL, archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN (0,1)));
";

/// Version 4: the projectile override of an equipment profile, mm. NULL
/// means no override (FR-PRO-002).
const V4_EQUIPMENT: &str = "ALTER TABLE equipment_profile ADD COLUMN projectile_mm REAL;";

/// `strftime` expression for ISO-8601 UTC now (docs/16 §4).
pub const NOW_UTC: &str = "strftime('%Y-%m-%dT%H:%M:%fZ','now')";

fn error(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// Checks that the file is an OOSST library this build can open. Returns
/// its schema version (0 for a new, empty file).
pub fn check(connection: &Connection) -> Result<u32, String> {
    let version: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(error)?;
    let application: u32 = connection
        .pragma_query_value(None, "application_id", |row| row.get(0))
        .map_err(error)?;
    let tables: u32 = connection
        .query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            [],
            |row| row.get(0),
        )
        .map_err(error)?;
    if (application != 0 && application != APPLICATION_ID) || (application == 0 && tables != 0) {
        return Err("Unsupported or unrelated history database; no changes made".to_owned());
    }
    if version > LATEST_VERSION {
        return Err(format!(
            "The history database has schema version {version}; this station reads versions up to {LATEST_VERSION}. Install a newer station. No changes made"
        ));
    }
    if version >= 1 {
        for probe in [
            "SELECT snapshot_json,target_json,core_version FROM session LIMIT 0",
            "SELECT episode_start_us,seq,break_before FROM aim_sample LIMIT 0",
        ] {
            connection
                .prepare(probe)
                .map_err(|_| "Incompatible OOSST history schema; no changes made".to_owned())?;
        }
    }
    Ok(version)
}

/// Brings the database to [`LATEST_VERSION`]. `path` locates the
/// pre-migration backup of an existing library.
pub fn migrate(connection: &mut Connection, path: &Path, from: u32) -> Result<(), String> {
    if from > 0 && from < LATEST_VERSION {
        backup(connection, path, from)?;
    }
    for version in (from + 1)..=LATEST_VERSION {
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(error)?;
        match version {
            1 => transaction.execute_batch(V1).map_err(error)?,
            2 => to_v2(&transaction)?,
            3 => transaction.execute_batch(V3_SHOOTER).map_err(error)?,
            4 => transaction.execute_batch(V4_EQUIPMENT).map_err(error)?,
            _ => return Err(format!("No migration to schema version {version}")),
        }
        transaction
            .pragma_update(None, "user_version", version)
            .map_err(error)?;
        if version >= 2 {
            transaction
                .execute(
                    &format!("INSERT OR REPLACE INTO schema_migration(version,applied_utc) VALUES(?1,{NOW_UTC})"),
                    [version],
                )
                .map_err(error)?;
        }
        transaction.commit().map_err(error)?;
    }
    Ok(())
}

/// Writes a consistent copy of the library before it is migrated.
fn backup(connection: &Connection, path: &Path, from: u32) -> Result<(), String> {
    let Some(folder) = path.parent().map(|parent| parent.join("backups")) else {
        return Ok(());
    };
    std::fs::create_dir_all(&folder).map_err(error)?;
    let target = folder.join(format!("pre-migration-v{from}.db"));
    if target.exists() {
        std::fs::remove_file(&target).map_err(error)?;
    }
    connection
        .execute("VACUUM INTO ?1", [target.to_string_lossy()])
        .map_err(|e| format!("Could not back up the history database before migration: {e}"))?;
    Ok(())
}

fn to_v2(transaction: &Transaction<'_>) -> Result<(), String> {
    transaction.execute_batch(V2_TABLES).map_err(error)?;
    transaction
        .execute(
            &format!(
                "INSERT INTO schema_migration(version,applied_utc)
                VALUES(1,coalesce((SELECT min(started_utc) FROM session),{NOW_UTC}))"
            ),
            [],
        )
        .map_err(error)?;
    // Shot rows keep their snapshot JSON; the columns come from it. Rows
    // get UUID v7 ids in shot order (docs/16 §4).
    let rows: Vec<i64> = transaction
        .prepare("SELECT rowid FROM shot_v1 ORDER BY session_id, number")
        .map_err(error)?
        .query_map([], |row| row.get(0))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    {
        let mut insert = transaction
            .prepare(
                "INSERT INTO shot(id,session_id,number,number_in_series,display_number,kind,status,
                    out_of_window,target_id,source,sound_event_id,t_shot_us,t_onset_us,av_offset_us,interp_json,
                    x_mm,y_mm,score_int,score_tenths,counted_tenths,counted_int,inner_ten,ring,created_utc,
                    episode_start_us,snapshot_json)
                SELECT ?1,s.session_id,s.number,json_extract(s.snapshot_json,'$.number_in_series'),
                    json_extract(s.snapshot_json,'$.display_number'),
                    coalesce(json_extract(s.snapshot_json,'$.kind'),'practice'),
                    coalesce(json_extract(s.snapshot_json,'$.status'),'valid'),
                    coalesce(json_extract(s.snapshot_json,'$.out_of_window'),0),
                    coalesce(nullif(json_extract(s.snapshot_json,'$.target_id'),''),p.target_id),
                    CASE p.input_mode WHEN 'simulator' THEN 'simulator' ELSE 'manual' END,
                    NULL,s.t_us,s.t_us,0,
                    json_object('pos_approx',json(CASE WHEN json_extract(s.snapshot_json,'$.pos_approx') THEN 'true' ELSE 'false' END),
                        'timing_approx',json(CASE WHEN json_extract(s.snapshot_json,'$.timing_approx') THEN 'true' ELSE 'false' END)),
                    json_extract(s.snapshot_json,'$.x_mm'),json_extract(s.snapshot_json,'$.y_mm'),
                    json_extract(s.snapshot_json,'$.score_int'),json_extract(s.snapshot_json,'$.score_tenths'),
                    coalesce(json_extract(s.snapshot_json,'$.counted_tenths'),0),
                    coalesce(json_extract(s.snapshot_json,'$.counted_int'),0),
                    coalesce(json_extract(s.snapshot_json,'$.inner_ten'),0),
                    json_extract(s.snapshot_json,'$.score_int'),p.started_utc,s.episode_start_us,s.snapshot_json
                FROM shot_v1 s JOIN session p ON p.id=s.session_id WHERE s.rowid=?2",
            )
            .map_err(error)?;
        for rowid in rows {
            insert
                .execute(params![uuid::Uuid::now_v7().to_string(), rowid])
                .map_err(error)?;
        }
    }
    transaction
        .execute_batch("DROP TABLE shot_v1;")
        .map_err(error)?;
    transaction
        .execute(
            &format!(
                "INSERT INTO equipment_profile(id,name,gun_type,created_utc,updated_utc)
                VALUES(?1,'Default','other',{NOW_UTC},{NOW_UTC})"
            ),
            [uuid::Uuid::now_v7().to_string()],
        )
        .map_err(error)?;
    // Episodes, phases, series, sound events and audit entries of every
    // stored session move from the snapshot JSON into rows. The row writer
    // of this build fills them; a later migration that changes those rows
    // must copy this step with frozen SQL.
    let sessions: Vec<(String, String)> = transaction
        .prepare("SELECT id,snapshot_json FROM session")
        .map_err(error)?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    for (id, text) in sessions {
        let snapshot: crate::Snapshot = serde_json::from_str(&text).map_err(error)?;
        super::rows::sync(
            transaction,
            &id,
            &snapshot,
            &super::rows::Extra::default(),
            &mut super::rows::RowCache::default(),
        )?;
    }
    Ok(())
}
