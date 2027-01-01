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
//! - Version 5: `calibration_profile`, `calibration_version` and
//!   `calibration_event` (docs/16 §4.1, §4.7a; FR-CAL-015). Each equipment ×
//!   target pair of the stored sessions gets version zero.
//! - Version 6: `shot.interp_json` holds the interpolation record (docs/09
//!   §7 step 5; FR-SHOT-008): `seq_a`, `seq_b` and `weight`. Shots stored
//!   before it get `null` for the three keys.
//! - Version 7: `paired_client`, the paired LAN clients (docs/16 §4.5;
//!   FR-NET-003, ADR-012). It holds the SHA-256 of each client token,
//!   never the token. A downgrade loses only the pairings.
//! - Version 8: `mode_preset`, the custom and imported session presets
//!   (docs/16 §4.2; FR-MOD-005). The built-in presets stay in the
//!   application bundle. A downgrade does not read the table.
//! - Version 9: `annotation`, the notes and quick tags on a shot or at a
//!   session time (docs/16 §4.3; FR-COACH-005). A downgrade does not read
//!   the table.
//! - Version 10: `target_definition`, the custom targets (docs/16 §4.2;
//!   FR-SCO-008). The built-in targets stay in the application bundle. A
//!   downgrade does not read the table; saved sessions keep their own copy
//!   of the target.
//! - Version 11: `shot.fire_mode` and the fingerprints by fire kind.
//! - Version 12: `paired_client` also accepts the role `owner`, for the
//!   owner claim of a `--headless` station (FR-NET-003, Q-PI-4). The
//!   table is made again with the new check and keeps its rows.
//! - Version 13: the shot rows hold the only stored copy of the shot texts
//!   (ADR-024, `session-shots-from-rows`). `session.snapshot_json` has an
//!   empty shot list. A session with a shot that has no shot row keeps its
//!   shot list, and the read accepts both forms.
//! - Version 14: indexes on `attachment.session_id` and `stream.session_id`
//!   (`history-large-library`, NFR-PERF-013). No data changes.

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde_json::{Map, Value};
use std::path::Path;

/// `PRAGMA application_id` = "OOST" (docs/16 §1.6).
pub const APPLICATION_ID: u32 = 0x4F4F_5354;
/// Schema version written by this build.
pub const LATEST_VERSION: u32 = 14;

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

/// Version 5: calibration profiles, immutable versions and the version
/// events of the session stream (docs/16 §4.1, §4.7a; FR-CAL-015).
const V5_CALIBRATION: &str = "
    CREATE TABLE calibration_profile (
        id TEXT PRIMARY KEY, equipment_id TEXT NOT NULL, target_id TEXT NOT NULL,
        distance_m REAL, print_scale REAL, current_version_id TEXT, created_utc TEXT NOT NULL);
    CREATE UNIQUE INDEX calibration_profile_key ON calibration_profile(
        equipment_id, target_id, ifnull(distance_m,-1), ifnull(print_scale,-1));
    CREATE TABLE calibration_version (
        id TEXT PRIMARY KEY, profile_id TEXT NOT NULL REFERENCES calibration_profile(id),
        created_utc TEXT NOT NULL,
        reason TEXT NOT NULL CHECK(reason IN ('wizard','nudge','last_shot','mpi','hole','manual','import')),
        params_json TEXT NOT NULL, parent_id TEXT REFERENCES calibration_version(id));
    CREATE INDEX calibration_version_profile ON calibration_version(profile_id);
    CREATE TRIGGER calibration_version_no_update BEFORE UPDATE ON calibration_version
        BEGIN SELECT RAISE(ABORT,'calibration versions are immutable'); END;
    CREATE TRIGGER calibration_version_no_delete BEFORE DELETE ON calibration_version
        BEGIN SELECT RAISE(ABORT,'calibration versions are immutable'); END;
    CREATE TABLE calibration_event (
        id TEXT PRIMARY KEY, session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
        t_us INTEGER NOT NULL, version_id TEXT NOT NULL REFERENCES calibration_version(id));
    CREATE INDEX calibration_event_time ON calibration_event(session_id, t_us);
";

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
    migrate_to(connection, path, from, LATEST_VERSION)
}

/// Brings a copy to [`LATEST_VERSION`]: a restored backup or a session
/// file. Its source stays, so it gets no pre-migration backup. Before
/// `backup-room`, a restore of an old backup replaced the pre-migration
/// backup of the library.
pub fn migrate_copy(connection: &mut Connection, from: u32) -> Result<(), String> {
    steps(connection, from, LATEST_VERSION)
}

/// Brings the database from version `from` to version `to`. Tests use it
/// to make libraries of earlier versions.
pub(super) fn migrate_to(
    connection: &mut Connection,
    path: &Path,
    from: u32,
    to: u32,
) -> Result<(), String> {
    if from > 0 && from < to {
        super::backups::before_migration(connection, path, from)?;
    }
    steps(connection, from, to)
}

fn steps(connection: &mut Connection, from: u32, to: u32) -> Result<(), String> {
    for version in (from + 1)..=to {
        let transaction = connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(error)?;
        match version {
            1 => transaction.execute_batch(V1).map_err(error)?,
            2 => to_v2(&transaction)?,
            3 => transaction.execute_batch(V3_SHOOTER).map_err(error)?,
            4 => transaction.execute_batch(V4_EQUIPMENT).map_err(error)?,
            5 => to_v5(&transaction)?,
            6 => transaction.execute_batch(V6_INTERP).map_err(error)?,
            7 => transaction.execute_batch(V7_PAIRED_CLIENT).map_err(error)?,
            8 => transaction.execute_batch(V8_MODE_PRESET).map_err(error)?,
            9 => transaction.execute_batch(V9_ANNOTATION).map_err(error)?,
            10 => transaction
                .execute_batch(V10_TARGET_DEFINITION)
                .map_err(error)?,
            11 => to_v11(&transaction)?,
            12 => transaction.execute_batch(V12_PAIRED_OWNER).map_err(error)?,
            13 => to_v13(&transaction)?,
            14 => transaction
                .execute_batch(V14_SESSION_INDEXES)
                .map_err(error)?,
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

/// Adds the column `shot.fire_mode` of version 11 when it is missing. The
/// step to version 2 adds it first, because the row writer of this build
/// fills the shot rows there.
fn add_shot_fire_mode(transaction: &Transaction<'_>) -> Result<(), String> {
    let present: i64 = transaction
        .query_row(
            "SELECT count(*) FROM pragma_table_info('shot') WHERE name='fire_mode'",
            [],
            |row| row.get(0),
        )
        .map_err(error)?;
    if present == 0 {
        transaction
            .execute_batch("ALTER TABLE shot ADD COLUMN fire_mode TEXT;")
            .map_err(error)?;
    }
    Ok(())
}

/// Version 11 (change `simple-shot-trigger`, A12): the column
/// `shot.fire_mode` (NULL reads as the session fire mode, FR-SHOT-015) and
/// the fingerprints of each equipment profile by fire kind (FR-SHOT-005,
/// core `migrate_fingerprints`). The station logs each moved and each
/// retired template (A10).
fn to_v11(transaction: &Transaction<'_>) -> Result<(), String> {
    add_shot_fire_mode(transaction)?;
    let profiles: Vec<(String, String, String)> = transaction
        .prepare("SELECT id,gun_type,fingerprints_json FROM equipment_profile ORDER BY id")
        .map_err(error)?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    for (id, gun_type, text) in profiles {
        let mut prints: Value = match serde_json::from_str(&text) {
            Ok(prints) => prints,
            Err(err) => {
                tracing::warn!(profile = %id, error = %err, "shot fingerprints not converted");
                continue;
            }
        };
        let gun = oosst_core::audio::GunType::parse(&gun_type);
        let live = oosst_core::audio::GunType::live_fire_mode_of(gun);
        let changes = oosst_core::settings::migrate_fingerprints(&mut prints, live);
        if changes.is_empty() {
            continue;
        }
        for change in &changes {
            if change.new_key == "live" {
                tracing::info!(profile = %id, old_key = %change.old_key, new_key = %change.new_key,
                    "moved a shot fingerprint");
            } else {
                tracing::info!(profile = %id, old_key = %change.old_key, new_key = %change.new_key,
                    "retired a shot fingerprint: it is kept and not used");
            }
        }
        transaction
            .execute(
                "UPDATE equipment_profile SET fingerprints_json=?1 WHERE id=?2",
                params![prints.to_string(), id],
            )
            .map_err(error)?;
    }
    Ok(())
}

/// Version 13 (`session-shots-from-rows` design D5, ADR-024): for each
/// session with a shot list, each shot text of the session text goes into
/// its shot row, and the session text gets an empty shot list. The session
/// text is the reference copy: in version 12 the History jobs wrote it
/// first. A session with a shot that has no shot row, with shots that are
/// not in the order of the read, or with a text that does not parse, keeps
/// its shot list (design D6). The station logs these
/// sessions (A10).
fn to_v13(transaction: &Transaction<'_>) -> Result<(), String> {
    let sessions: Vec<(String, String)> = transaction
        .prepare("SELECT id,snapshot_json FROM session ORDER BY id")
        .map_err(error)?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    let (mut moved, mut kept) = (0_usize, 0_usize);
    let mut update = transaction
        .prepare("UPDATE shot SET snapshot_json=?3 WHERE session_id=?1 AND number=?2")
        .map_err(error)?;
    for (id, text) in sessions {
        let mut snapshot: crate::Snapshot = match serde_json::from_str(&text) {
            Ok(snapshot) => snapshot,
            Err(err) => {
                tracing::warn!(session = %id, error = %err,
                    "schema 13: session text not read; it keeps its shot list");
                kept += 1;
                continue;
            }
        };
        if snapshot.shots.is_empty() {
            continue;
        }
        if !super::rows::shots_in_read_order(&snapshot.shots) {
            tracing::warn!(session = %id,
                "schema 13: shots not in time order; the session keeps its shot list");
            kept += 1;
            continue;
        }
        let mut missing = 0_usize;
        for shot in &snapshot.shots {
            let shot_text = serde_json::to_string(&**shot).map_err(error)?;
            let number = i64::try_from(shot.number).map_err(error)?;
            if update
                .execute(params![id, number, shot_text])
                .map_err(error)?
                == 0
            {
                missing += 1;
            }
        }
        if missing > 0 {
            tracing::warn!(session = %id, missing,
                "schema 13: shots without a shot row; the session keeps its shot list");
            kept += 1;
            continue;
        }
        snapshot.shots.clear();
        transaction
            .execute(
                "UPDATE session SET snapshot_json=?2 WHERE id=?1",
                params![id, serde_json::to_string(&snapshot).map_err(error)?],
            )
            .map_err(error)?;
        moved += 1;
    }
    tracing::info!(
        moved,
        kept,
        "schema 13: the shot rows hold the shot texts of the moved sessions"
    );
    Ok(())
}

/// Version 6: the interpolation record keys of `shot.interp_json`
/// (FR-SHOT-008). Earlier shots have no record: the keys are `null`.
const V6_INTERP: &str = "
    UPDATE shot SET interp_json=json_set(coalesce(interp_json,'{}'),
        '$.seq_a',NULL,'$.seq_b',NULL,'$.weight',NULL)
    WHERE json_type(coalesce(interp_json,'{}'),'$.weight') IS NULL;";

/// Version 7: the paired LAN clients (docs/16 §4.5, FR-NET-003). The
/// role is never `owner`. `token_hash` is the SHA-256 of the client token.
const V7_PAIRED_CLIENT: &str = "
    CREATE TABLE paired_client (
        client_id TEXT PRIMARY KEY, client_name TEXT NOT NULL,
        role TEXT NOT NULL CHECK(role IN ('coach','viewer')),
        token_hash BLOB NOT NULL UNIQUE CHECK(typeof(token_hash)='blob' AND length(token_hash)=32),
        created_utc TEXT NOT NULL, last_seen_utc TEXT NOT NULL);";

/// Version 12: the role `owner` of a claimed owner client of a
/// `--headless` station (FR-NET-003, Q-PI-4). SQLite cannot change a
/// check, so the table is made again; the rows stay.
const V12_PAIRED_OWNER: &str = "
    CREATE TABLE paired_client_v12 (
        client_id TEXT PRIMARY KEY, client_name TEXT NOT NULL,
        role TEXT NOT NULL CHECK(role IN ('owner','coach','viewer')),
        token_hash BLOB NOT NULL UNIQUE CHECK(typeof(token_hash)='blob' AND length(token_hash)=32),
        created_utc TEXT NOT NULL, last_seen_utc TEXT NOT NULL);
    INSERT INTO paired_client_v12(client_id,client_name,role,token_hash,created_utc,last_seen_utc)
        SELECT client_id,client_name,role,token_hash,created_utc,last_seen_utc FROM paired_client;
    DROP TABLE paired_client;
    ALTER TABLE paired_client_v12 RENAME TO paired_client;";

/// Version 8: the custom and imported session presets (docs/16 §4.2,
/// FR-MOD-005). `json` is the `oosst.preset.v1` document; its `id` is the
/// row id (`custom_<uuid>`).
const V8_MODE_PRESET: &str = "
    CREATE TABLE mode_preset (
        id TEXT PRIMARY KEY, name TEXT NOT NULL,
        source TEXT NOT NULL CHECK(source IN ('custom','imported')),
        json TEXT NOT NULL, created_utc TEXT NOT NULL, updated_utc TEXT NOT NULL);";

/// Version 9: the annotations of a session (docs/16 §4.3, FR-COACH-005).
/// `author_role` comes from the role of the client. A shot row that goes
/// away keeps its annotations without the shot link.
const V9_ANNOTATION: &str = "
    CREATE TABLE annotation (
        id TEXT PRIMARY KEY,
        session_id TEXT NOT NULL REFERENCES session(id) ON DELETE CASCADE,
        shot_id TEXT REFERENCES shot(id) ON DELETE SET NULL, t_us INTEGER,
        author_role TEXT NOT NULL CHECK(author_role IN ('shooter','coach','viewer')),
        client_name TEXT NOT NULL, text TEXT NOT NULL, created_utc TEXT NOT NULL);
    CREATE INDEX annotation_session ON annotation(session_id, created_utc);";

/// Version 10: the custom targets (docs/16 §4.2, FR-SCO-008). `json` is the
/// validated `oosst.target.v1` document; its `id` is the row id
/// (`custom_<uuid>`). `version` starts at 1 and grows with each change.
const V10_TARGET_DEFINITION: &str = "
    CREATE TABLE target_definition (
        id TEXT PRIMARY KEY, name TEXT NOT NULL, json TEXT NOT NULL,
        version INTEGER NOT NULL CHECK(version >= 1),
        created_utc TEXT NOT NULL, updated_utc TEXT NOT NULL);";

/// Version 14 (`history-large-library`, NFR-PERF-013): the attachments and
/// the streams of a session. Without an index, a count of them and each
/// delete of a session read all rows of the library, also the pages of the
/// audio snippets.
const V14_SESSION_INDEXES: &str = "
    CREATE INDEX attachment_session ON attachment(session_id);
    CREATE INDEX stream_session ON stream(session_id);";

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
    // The row writer of this build writes `shot.fire_mode` of version 11.
    add_shot_fire_mode(transaction)?;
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

/// The calibration values that a session recorded before version 5 used:
/// `orientation`, `calibration.scale_mode`, `calibration.scale_locked_px_per_mm`,
/// `calibration.roll_deg`, `calibration.zero_mm`, `lens` and `av_offset_us`
/// of `session.settings_json`. Missing or invalid values take the settings
/// defaults. `calibration.reference_px` is a retired key: it goes to the log.
fn stored_params(settings_json: Option<&str>) -> oosst_core::geometry::CalibrationParams {
    use oosst_core::{geometry::CalibrationParams, settings::Settings};
    let Some(stored) = settings_json.and_then(|text| serde_json::from_str::<Value>(text).ok())
    else {
        return CalibrationParams::default();
    };
    let mut patch = Map::new();
    for key in ["orientation", "lens", "av_offset_us"] {
        if let Some(value) = stored.get(key) {
            patch.insert(key.to_owned(), value.clone());
        }
    }
    let calibration: Map<String, Value> = [
        "scale_mode",
        "scale_locked_px_per_mm",
        "roll_deg",
        "zero_mm",
        "reference_px",
    ]
    .into_iter()
    .filter_map(|key| Some((key.to_owned(), stored.get("calibration")?.get(key)?.clone())))
    .collect();
    patch.insert("calibration".to_owned(), Value::Object(calibration));
    let mut patch = Value::Object(patch);
    // A12: a stored snapshot can have retired keys, for example `lens.k1`.
    crate::app_settings::log_retired("session settings", &mut patch);
    Settings::default()
        .apply_patch(&patch)
        .map(|settings| CalibrationParams::from_settings(&settings))
        .unwrap_or_default()
}

/// Creates the calibration tables and version zero (FR-CAL-015). Sources,
/// all in the library:
/// - The pairs: every equipment × target of the stored sessions. A session
///   without `equipment_id` uses the default equipment profile.
/// - The values: [`stored_params`] of the newest session of the pair.
///
/// Version zero has the reason `import` and the time of the first session
/// of the pair. Each session gets its profile, one `calibration_event` at
/// t = 0, and the version id on its shots and `aim.*` chunks. The camera
/// calibrations of the settings file are not in the library; this
/// migration does not read them.
fn to_v5(transaction: &Transaction<'_>) -> Result<(), String> {
    transaction.execute_batch(V5_CALIBRATION).map_err(error)?;
    let default: Option<String> = transaction
        .query_row(
            "SELECT id FROM equipment_profile ORDER BY created_utc,id LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(error)?;
    let pairs: Vec<(String, String, String, Option<String>)> = transaction
        .prepare(
            "SELECT e, target_id, min(started_utc),
                (SELECT settings_json FROM session n WHERE coalesce(n.equipment_id,?1)=e
                    AND n.target_id=s.target_id ORDER BY n.started_utc DESC, n.id DESC LIMIT 1)
            FROM (SELECT *, coalesce(equipment_id,?1) AS e FROM session) s
            WHERE e IS NOT NULL GROUP BY e, target_id ORDER BY e, target_id",
        )
        .map_err(error)?
        .query_map([&default], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    for (equipment, target, first_utc, settings) in pairs {
        let profile = uuid::Uuid::now_v7().to_string();
        let version = uuid::Uuid::now_v7().to_string();
        let params = serde_json::to_string(&stored_params(settings.as_deref())).map_err(error)?;
        transaction
            .execute(
                "INSERT INTO calibration_profile(id,equipment_id,target_id,current_version_id,created_utc)
                VALUES(?1,?2,?3,?4,?5)",
                params![profile, equipment, target, version, first_utc],
            )
            .map_err(error)?;
        transaction
            .execute(
                "INSERT INTO calibration_version(id,profile_id,created_utc,reason,params_json)
                VALUES(?1,?2,?3,'import',?4)",
                params![version, profile, first_utc, params],
            )
            .map_err(error)?;
        let sessions = "SELECT id FROM session WHERE coalesce(equipment_id,?1)=?2 AND target_id=?3";
        transaction
            .execute(
                &format!("UPDATE session SET calibration_profile_id=?4 WHERE id IN ({sessions})"),
                params![default, equipment, target, profile],
            )
            .map_err(error)?;
        let ids: Vec<String> = transaction
            .prepare(sessions)
            .map_err(error)?
            .query_map(params![default, equipment, target], |row| row.get(0))
            .map_err(error)?
            .collect::<Result<_, _>>()
            .map_err(error)?;
        for id in ids {
            transaction
                .execute(
                    "INSERT INTO calibration_event(id,session_id,t_us,version_id) VALUES(?1,?2,0,?3)",
                    params![uuid::Uuid::now_v7().to_string(), id, version],
                )
                .map_err(error)?;
            transaction
                .execute(
                    "UPDATE shot SET calib_version_id=?2 WHERE session_id=?1",
                    params![id, version],
                )
                .map_err(error)?;
            transaction
                .execute(
                    "UPDATE stream_chunk SET calib_version_id=?2 WHERE stream_id IN
                    (SELECT id FROM stream WHERE session_id=?1 AND kind LIKE 'aim.%')",
                    params![id, version],
                )
                .map_err(error)?;
        }
    }
    Ok(())
}
