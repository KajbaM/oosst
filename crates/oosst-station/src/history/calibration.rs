//! Calibration profiles and immutable calibration versions (FR-CAL-015;
//! docs/10 §8–§9, docs/16 §4.1). The writer thread creates the rows.
//! Reads use read-only connections.
//!
//! - A profile belongs to an equipment profile and a target. `distance_m`
//!   and `print_scale` stay NULL until sessions record a range setup.
//! - A version is never changed or deleted (database triggers). A change
//!   appends a version whose parent is the current version, and then moves
//!   `calibration_profile.current_version_id`.
//! - `params_json` holds one [`CalibrationParams`] value.

use super::{error, schema::NOW_UTC, HistoryStore};
use oosst_core::geometry::CalibrationParams;
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Why a calibration version was made (`calibration_version.reason`,
/// docs/16 §4.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionReason {
    Wizard,
    Nudge,
    LastShot,
    Mpi,
    Hole,
    Manual,
    Import,
}

impl VersionReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wizard => "wizard",
            Self::Nudge => "nudge",
            Self::LastShot => "last_shot",
            Self::Mpi => "mpi",
            Self::Hole => "hole",
            Self::Manual => "manual",
            Self::Import => "import",
        }
    }
}

/// A new version of the profile of an equipment and a target.
#[derive(Clone, Debug)]
pub struct NewVersion {
    pub equipment_id: String,
    pub target_id: String,
    pub reason: VersionReason,
    pub params: CalibrationParams,
}

/// A calibration version change of the session stream at `t_us` on the
/// session clock (`calibration_event`, docs/10 §8).
#[derive(Clone, Debug, PartialEq)]
pub struct CalibrationEvent {
    pub t_us: i64,
    pub version_id: String,
}

/// Stores the version changes of a session. The first one also sets the
/// calibration profile of the session.
pub(super) fn insert_events(
    transaction: &Transaction<'_>,
    session_id: &str,
    events: &[CalibrationEvent],
) -> Result<(), String> {
    for event in events {
        transaction
            .execute(
                "INSERT INTO calibration_event(id,session_id,t_us,version_id) VALUES(?1,?2,?3,?4)",
                params![
                    uuid::Uuid::now_v7().to_string(),
                    session_id,
                    event.t_us,
                    event.version_id
                ],
            )
            .map_err(error)?;
        transaction
            .execute(
                "UPDATE session SET calibration_profile_id=(SELECT profile_id FROM calibration_version
                WHERE id=?2) WHERE id=?1 AND calibration_profile_id IS NULL",
                params![session_id, event.version_id],
            )
            .map_err(error)?;
    }
    Ok(())
}

/// Sets the version of the new shots of a session: the version of the
/// last event with `t_us` ≤ `t_shot_us` (docs/16 §4.7a).
pub(super) fn resolve_shots(transaction: &Transaction<'_>, session_id: &str) -> Result<(), String> {
    transaction
        .execute(
            "UPDATE shot SET calib_version_id=(SELECT e.version_id FROM calibration_event e
                WHERE e.session_id=shot.session_id AND e.t_us<=shot.t_shot_us
                ORDER BY e.t_us DESC,e.rowid DESC LIMIT 1)
            WHERE session_id=?1 AND calib_version_id IS NULL
                AND EXISTS(SELECT 1 FROM calibration_event WHERE session_id=?1)",
            [session_id],
        )
        .map(|_| ())
        .map_err(error)
}

/// A stored version change of a session with the parameters of its
/// version.
pub(super) struct StoredEvent {
    pub t_us: i64,
    pub version_id: String,
    pub params: CalibrationParams,
}

/// The version changes of a session in resolution order (`t_us`, then
/// insertion).
pub(super) fn session_events(
    transaction: &Transaction<'_>,
    session_id: &str,
) -> Result<Vec<StoredEvent>, String> {
    let rows: Vec<(i64, String, String)> = transaction
        .prepare(
            "SELECT e.t_us,e.version_id,v.params_json FROM calibration_event e
            JOIN calibration_version v ON v.id=e.version_id WHERE e.session_id=?1
            ORDER BY e.t_us,e.rowid",
        )
        .map_err(error)?
        .query_map([session_id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .map_err(error)?
        .collect::<Result<_, _>>()
        .map_err(error)?;
    rows.into_iter()
        .map(|(t_us, version_id, params)| {
            let params = serde_json::from_str(&params)
                .map_err(|e| format!("Calibration version {version_id}: {e}"))?;
            Ok(StoredEvent {
                t_us,
                version_id,
                params,
            })
        })
        .collect()
}

/// Appends a version derived from `parent_id` to the profile of the parent
/// and records it in the session at `t_us`. The current version of the
/// profile does not change: the correction of a stored session does not
/// change the live calibration (docs/16 §4.7a). Returns the version row.
pub(super) fn derive_version(
    transaction: &Transaction<'_>,
    session_id: &str,
    t_us: i64,
    parent_id: &str,
    reason: VersionReason,
    params: &CalibrationParams,
) -> Result<Value, String> {
    let id = uuid::Uuid::now_v7().to_string();
    transaction
        .execute(
            &format!(
                "INSERT INTO calibration_version(id,profile_id,created_utc,reason,params_json,parent_id)
                SELECT ?1,profile_id,{NOW_UTC},?2,?3,id FROM calibration_version WHERE id=?4"
            ),
            params![
                id,
                reason.as_str(),
                serde_json::to_string(params).map_err(error)?,
                parent_id
            ],
        )
        .map_err(error)?;
    insert_events(
        transaction,
        session_id,
        &[CalibrationEvent {
            t_us,
            version_id: id.clone(),
        }],
    )?;
    find_version(transaction, &id)?
        .ok_or_else(|| "The derived calibration version was not stored".to_owned())
}

/// The events of the versions in force at or after the cut `from_us` (all
/// when `None`) and before `before_us`, each with its time in the scope: the
/// time of the event, or the cut when that is later. Of the events at one
/// time, only the last one is in force. Each correction adds an event at the
/// time of an earlier one, so a copy of all events would double their number
/// with each correction.
pub(super) fn in_scope(
    events: Vec<StoredEvent>,
    from_us: Option<i64>,
    before_us: Option<i64>,
) -> Vec<StoredEvent> {
    let mut scope: Vec<StoredEvent> = Vec::new();
    for mut event in events {
        if before_us.is_some_and(|before| event.t_us >= before) {
            break;
        }
        event.t_us = event.t_us.max(from_us.unwrap_or(event.t_us));
        if scope.last().is_some_and(|last| last.t_us == event.t_us) {
            scope.pop();
        }
        scope.push(event);
    }
    scope
}

/// Adds a copy of each version in force in the scope (see [`in_scope`]),
/// with the parameters `change` gives, and an event for it (docs/16
/// §4.7a). Then resolves the session again. Returns the new version rows.
pub(super) fn derive_in_scope(
    transaction: &Transaction<'_>,
    session_id: &str,
    from_us: Option<i64>,
    before_us: Option<i64>,
    reason: VersionReason,
    change: impl Fn(&CalibrationParams) -> CalibrationParams,
) -> Result<Vec<Value>, String> {
    let events = session_events(transaction, session_id)?;
    let versions = in_scope(events, from_us, before_us)
        .into_iter()
        .map(|event| {
            derive_version(
                transaction,
                session_id,
                event.t_us,
                &event.version_id,
                reason,
                &change(&event.params),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    if !versions.is_empty() {
        resolve_all(transaction, session_id)?;
    }
    Ok(versions)
}

/// Resolves the version of every shot and every `aim.*` chunk of a session
/// again, after new events (docs/16 §4.7a).
pub(super) fn resolve_all(transaction: &Transaction<'_>, session_id: &str) -> Result<(), String> {
    const LAST_EVENT: &str = "(SELECT e.version_id FROM calibration_event e WHERE e.session_id=?1
        AND e.t_us<=TIME ORDER BY e.t_us DESC,e.rowid DESC LIMIT 1)";
    transaction
        .execute(
            &format!(
                "UPDATE shot SET calib_version_id={} WHERE session_id=?1",
                LAST_EVENT.replace("TIME", "shot.t_shot_us")
            ),
            [session_id],
        )
        .map_err(error)?;
    transaction
        .execute(
            &format!(
                "UPDATE stream_chunk SET calib_version_id={} WHERE stream_id IN
                (SELECT id FROM stream WHERE session_id=?1 AND kind LIKE 'aim.%')",
                LAST_EVENT.replace("TIME", "stream_chunk.t0_us")
            ),
            [session_id],
        )
        .map(|_| ())
        .map_err(error)
}

const PROFILE_COLUMNS: &str =
    "id,equipment_id,target_id,distance_m,print_scale,current_version_id,created_utc";
const VERSION_COLUMNS: &str = "id,profile_id,created_utc,reason,params_json,parent_id";

fn profile_row(row: &Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": row.get::<_, String>(0)?,
        "equipment_id": row.get::<_, String>(1)?,
        "target_id": row.get::<_, String>(2)?,
        "distance_m": row.get::<_, Option<f64>>(3)?,
        "print_scale": row.get::<_, Option<f64>>(4)?,
        "current_version_id": row.get::<_, Option<String>>(5)?,
        "created_utc": row.get::<_, String>(6)?,
    }))
}

/// A version row as JSON; `params_json` becomes `params`.
fn version_row(row: &Row<'_>) -> rusqlite::Result<Value> {
    let params = serde_json::from_str(&row.get::<_, String>(4)?).unwrap_or(Value::Null);
    Ok(json!({
        "id": row.get::<_, String>(0)?,
        "profile_id": row.get::<_, String>(1)?,
        "created_utc": row.get::<_, String>(2)?,
        "reason": row.get::<_, String>(3)?,
        "params": params,
        "parent_id": row.get::<_, Option<String>>(5)?,
    }))
}

fn find_profile(
    connection: &Connection,
    equipment_id: &str,
    target_id: &str,
) -> Result<Option<Value>, String> {
    connection
        .query_row(
            &format!(
                "SELECT {PROFILE_COLUMNS} FROM calibration_profile WHERE equipment_id=?1
                AND target_id=?2 AND distance_m IS NULL AND print_scale IS NULL"
            ),
            [equipment_id, target_id],
            profile_row,
        )
        .optional()
        .map_err(error)
}

fn find_version(connection: &Connection, id: &str) -> Result<Option<Value>, String> {
    connection
        .query_row(
            &format!("SELECT {VERSION_COLUMNS} FROM calibration_version WHERE id=?1"),
            [id],
            version_row,
        )
        .optional()
        .map_err(error)
}

/// Returns the profile of the equipment and the target. Creates an empty
/// profile when none exists (FR-CAL-015).
pub(super) fn profile(
    connection: &Connection,
    equipment_id: &str,
    target_id: &str,
) -> Result<Value, String> {
    if let Some(found) = find_profile(connection, equipment_id, target_id)? {
        return Ok(found);
    }
    let known = connection
        .query_row(
            "SELECT 1 FROM equipment_profile WHERE id=?1",
            [equipment_id],
            |_| Ok(()),
        )
        .optional()
        .map_err(error)?
        .is_some();
    if !known {
        return Err(format!("Unknown equipment profile {equipment_id}"));
    }
    connection
        .execute(
            &format!(
                "INSERT INTO calibration_profile(id,equipment_id,target_id,created_utc)
                VALUES(?1,?2,?3,{NOW_UTC})"
            ),
            params![uuid::Uuid::now_v7().to_string(), equipment_id, target_id],
        )
        .map_err(error)?;
    find_profile(connection, equipment_id, target_id)?
        .ok_or_else(|| "The new calibration profile was not stored".to_owned())
}

/// Appends a version to the profile and makes it current, in one
/// transaction. Returns the version row.
pub(super) fn create_version(
    connection: &mut Connection,
    version: &NewVersion,
) -> Result<Value, String> {
    let transaction = connection.transaction().map_err(error)?;
    let profile = profile(&transaction, &version.equipment_id, &version.target_id)?;
    let id = uuid::Uuid::now_v7().to_string();
    transaction
        .execute(
            &format!(
                "INSERT INTO calibration_version(id,profile_id,created_utc,reason,params_json,parent_id)
                VALUES(?1,?2,{NOW_UTC},?3,?4,?5)"
            ),
            params![
                id,
                profile["id"].as_str(),
                version.reason.as_str(),
                serde_json::to_string(&version.params).map_err(error)?,
                profile["current_version_id"].as_str(),
            ],
        )
        .map_err(error)?;
    transaction
        .execute(
            "UPDATE calibration_profile SET current_version_id=?2 WHERE id=?1",
            params![profile["id"].as_str(), id],
        )
        .map_err(error)?;
    let row = find_version(&transaction, &id)?;
    transaction.commit().map_err(error)?;
    row.ok_or_else(|| "The new calibration version was not stored".to_owned())
}

impl HistoryStore {
    /// All calibration profiles, ordered by equipment and target.
    pub fn calibration_profiles(&self) -> Result<Vec<Value>, String> {
        let connection = self.reader()?;
        let rows = connection
            .prepare(&format!(
                "SELECT {PROFILE_COLUMNS} FROM calibration_profile ORDER BY equipment_id,target_id,id"
            ))
            .map_err(error)?
            .query_map([], profile_row)
            .map_err(error)?
            .collect::<Result<_, _>>()
            .map_err(error);
        rows
    }

    /// One calibration profile.
    pub fn calibration_profile(&self, id: &str) -> Result<Option<Value>, String> {
        self.reader()?
            .query_row(
                &format!("SELECT {PROFILE_COLUMNS} FROM calibration_profile WHERE id=?1"),
                [id],
                profile_row,
            )
            .optional()
            .map_err(error)
    }

    /// The versions of a profile, oldest first.
    pub fn calibration_versions(&self, profile_id: &str) -> Result<Vec<Value>, String> {
        let connection = self.reader()?;
        let rows = connection
            .prepare(&format!(
                "SELECT {VERSION_COLUMNS} FROM calibration_version WHERE profile_id=?1 ORDER BY rowid"
            ))
            .map_err(error)?
            .query_map([profile_id], version_row)
            .map_err(error)?
            .collect::<Result<_, _>>()
            .map_err(error);
        rows
    }

    /// The targets for which the equipment has a calibration version
    /// (FR-CAL-016), sorted.
    pub fn calibrated_targets(&self, equipment_id: &str) -> Result<Vec<String>, String> {
        let connection = self.reader()?;
        let rows = connection
            .prepare(
                "SELECT DISTINCT target_id FROM calibration_profile
                 WHERE equipment_id=?1 AND current_version_id IS NOT NULL ORDER BY target_id",
            )
            .map_err(error)?
            .query_map([equipment_id], |row| row.get::<_, String>(0))
            .map_err(error)?
            .collect::<Result<_, _>>()
            .map_err(error);
        rows
    }

    /// `{profile, version}` for the equipment and the target. `version` is
    /// `null` for an empty profile. `None` when no profile exists.
    pub fn calibration_current(
        &self,
        equipment_id: &str,
        target_id: &str,
    ) -> Result<Option<Value>, String> {
        let connection = self.reader()?;
        let Some(profile) = find_profile(&connection, equipment_id, target_id)? else {
            return Ok(None);
        };
        let version = match profile["current_version_id"].as_str() {
            Some(id) => find_version(&connection, id)?,
            None => None,
        };
        Ok(Some(json!({"profile": profile, "version": version})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::HistoryStore;
    use oosst_core::settings::ScaleMode;

    /// FR-CAL-015: each change appends a version with its parent and moves
    /// the current version. Earlier versions stay readable and unchanged.
    #[tokio::test]
    async fn fr_cal_015_every_change_creates_an_immutable_version() {
        let folder =
            std::env::temp_dir().join(format!("oosst-calibration-{}", uuid::Uuid::now_v7()));
        let path = folder.join("oosst.db");
        let (store, writer) = HistoryStore::open(path.clone()).expect("database");
        let equipment = store
            .default_equipment_id()
            .expect("read")
            .expect("default");
        let target = "issf_10m_air_pistol".to_owned();

        // An unknown pair gets an empty profile, once.
        let empty = writer
            .calibration_profile(equipment.clone(), target.clone())
            .await
            .expect("profile");
        assert_eq!(empty["current_version_id"], Value::Null);
        let again = writer
            .calibration_profile(equipment.clone(), target.clone())
            .await
            .expect("profile");
        assert_eq!(again, empty);
        assert_eq!(
            store
                .calibration_current(&equipment, &target)
                .expect("read")
                .expect("profile")["version"],
            Value::Null
        );

        let locked = CalibrationParams {
            scale: oosst_core::geometry::ScaleParams {
                mode: ScaleMode::Locked,
                s_locked: Some(2.0),
                ..oosst_core::geometry::ScaleParams::default()
            },
            ..CalibrationParams::default()
        };
        let first = writer
            .calibration_version_create(NewVersion {
                equipment_id: equipment.clone(),
                target_id: target.clone(),
                reason: VersionReason::Wizard,
                params: locked.clone(),
            })
            .await
            .expect("first version");
        assert_eq!(first["parent_id"], Value::Null);
        assert_eq!(first["reason"], "wizard");
        assert_eq!(first["profile_id"], empty["id"]);
        let nudged = CalibrationParams {
            zero_mm: [0.5, 0.0],
            ..locked
        };
        let second = writer
            .calibration_version_create(NewVersion {
                equipment_id: equipment.clone(),
                target_id: target.clone(),
                reason: VersionReason::Nudge,
                params: nudged.clone(),
            })
            .await
            .expect("second version");
        assert_eq!(second["parent_id"], first["id"]);
        assert_ne!(second["id"], first["id"]);

        let current = store
            .calibration_current(&equipment, &target)
            .expect("read")
            .expect("profile");
        assert_eq!(current["version"], second);
        assert_eq!(current["profile"]["current_version_id"], second["id"]);
        let params: CalibrationParams =
            serde_json::from_value(current["version"]["params"].clone()).expect("params");
        assert_eq!(params, nudged);
        let profile_id = empty["id"].as_str().expect("id");
        let versions = store.calibration_versions(profile_id).expect("versions");
        assert_eq!(versions, vec![first.clone(), second]);
        assert_eq!(store.calibration_profiles().expect("list").len(), 1);

        // The database refuses to change or delete a version.
        let connection = rusqlite::Connection::open(&path).expect("open");
        let id = first["id"].as_str().expect("id");
        assert!(connection
            .execute(
                "UPDATE calibration_version SET params_json='{}' WHERE id=?1",
                [id]
            )
            .is_err());
        assert!(connection
            .execute("DELETE FROM calibration_version WHERE id=?1", [id])
            .is_err());
        assert_eq!(
            store.calibration_versions(profile_id).expect("versions")[0],
            first
        );

        // A version needs a known equipment profile.
        assert!(writer
            .calibration_version_create(NewVersion {
                equipment_id: "missing".to_owned(),
                target_id: target,
                reason: VersionReason::Manual,
                params: CalibrationParams::default(),
            })
            .await
            .is_err());
        drop((store, writer, connection));
        let _ = std::fs::remove_dir_all(folder);
    }
}
