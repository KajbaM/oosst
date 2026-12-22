//! Delete of a shooter or an equipment profile that nothing uses
//! (FR-PRO-001, FR-PRO-002; docs/17 §4.3). The writer thread counts the
//! rows that use the profile and deletes it in one transaction, so a
//! stored session never loses its shooter or its equipment.

use super::{error, HistoryWriter, Op};
use rusqlite::{Connection, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The rows that use a profile. A profile with a use is not deleted.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProfileUse {
    /// Stored sessions of the shooter or with the equipment.
    pub sessions: i64,
    /// Equipment profiles of the shooter.
    pub equipment: i64,
    /// Calibration versions of the equipment. A version is immutable
    /// (docs/10 §8), so its equipment stays.
    pub calibration_versions: i64,
}

/// The result of a delete.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileDelete {
    Deleted,
    NotFound,
    /// The profile stays, because these rows use it.
    InUse(ProfileUse),
    /// The profile stays, because it is the only equipment profile.
    Last,
}

fn count(transaction: &Transaction<'_>, sql: &str, id: &str) -> Result<i64, String> {
    transaction
        .query_row(sql, [id], |row| row.get(0))
        .map_err(error)
}

fn exists(transaction: &Transaction<'_>, sql: &str, id: &str) -> Result<bool, String> {
    transaction
        .query_row(sql, [id], |_| Ok(()))
        .optional()
        .map(|row| row.is_some())
        .map_err(error)
}

/// Deletes the shooter when no session and no equipment profile uses it.
pub(super) fn shooter(connection: &mut Connection, id: &str) -> Result<ProfileDelete, String> {
    let transaction = connection.transaction().map_err(error)?;
    if !exists(&transaction, "SELECT 1 FROM shooter WHERE id=?1", id)? {
        return Ok(ProfileDelete::NotFound);
    }
    let used = ProfileUse {
        sessions: count(
            &transaction,
            "SELECT count(*) FROM session WHERE shooter_id=?1",
            id,
        )?,
        equipment: count(
            &transaction,
            "SELECT count(*) FROM equipment_profile WHERE shooter_id=?1",
            id,
        )?,
        calibration_versions: 0,
    };
    if used != ProfileUse::default() {
        return Ok(ProfileDelete::InUse(used));
    }
    transaction
        .execute("DELETE FROM shooter WHERE id=?1", [id])
        .map_err(error)?;
    transaction.commit().map_err(error)?;
    Ok(ProfileDelete::Deleted)
}

/// Deletes the equipment profile when no session and no calibration
/// version uses it. Its calibration profiles without a version go with it.
/// A session without an `equipment_id` uses the default profile, which is
/// the first one created (docs/16 §4.7a).
pub(super) fn equipment(connection: &mut Connection, id: &str) -> Result<ProfileDelete, String> {
    let transaction = connection.transaction().map_err(error)?;
    if !exists(
        &transaction,
        "SELECT 1 FROM equipment_profile WHERE id=?1",
        id,
    )? {
        return Ok(ProfileDelete::NotFound);
    }
    let used = ProfileUse {
        sessions: count(
            &transaction,
            "SELECT count(*) FROM session WHERE coalesce(equipment_id,
                (SELECT id FROM equipment_profile ORDER BY created_utc,id LIMIT 1))=?1
            OR calibration_profile_id IN
                (SELECT id FROM calibration_profile WHERE equipment_id=?1)",
            id,
        )?,
        equipment: 0,
        calibration_versions: count(
            &transaction,
            "SELECT count(*) FROM calibration_version WHERE profile_id IN
                (SELECT id FROM calibration_profile WHERE equipment_id=?1)",
            id,
        )?,
    };
    if used != ProfileUse::default() {
        return Ok(ProfileDelete::InUse(used));
    }
    if !exists(
        &transaction,
        "SELECT 1 FROM equipment_profile WHERE id!=?1 LIMIT 1",
        id,
    )? {
        return Ok(ProfileDelete::Last);
    }
    for sql in [
        "DELETE FROM calibration_profile WHERE equipment_id=?1",
        "DELETE FROM equipment_profile WHERE id=?1",
    ] {
        transaction.execute(sql, [id]).map_err(error)?;
    }
    transaction.commit().map_err(error)?;
    Ok(ProfileDelete::Deleted)
}

/// The answer of the writer thread for a delete.
pub(super) fn answer(result: ProfileDelete) -> Result<Value, String> {
    serde_json::to_value(result).map_err(error)
}

impl HistoryWriter {
    /// Deletes a shooter that nothing uses (FR-PRO-001).
    pub async fn shooter_delete(&self, id: String) -> Result<ProfileDelete, String> {
        let answer = self.send(Op::ShooterDelete(id)).await?;
        serde_json::from_value(answer).map_err(error)
    }

    /// Deletes an equipment profile that nothing uses (FR-PRO-002).
    pub async fn equipment_delete(&self, id: String) -> Result<ProfileDelete, String> {
        let answer = self.send(Op::EquipmentDelete(id)).await?;
        serde_json::from_value(answer).map_err(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{
        calibration::{NewVersion, VersionReason},
        equipment, shooters, HistoryStore,
    };
    use crate::Snapshot;
    use serde_json::json;

    async fn new_shooter(writer: &HistoryWriter, name: &str) -> String {
        let patch: shooters::ShooterPatch =
            serde_json::from_value(json!({ "name": name })).expect("patch");
        let row = writer.shooter_create(patch).await.expect("shooter");
        row["id"].as_str().expect("id").to_owned()
    }

    async fn new_equipment(writer: &HistoryWriter, body: Value) -> String {
        let patch: equipment::EquipmentPatch = serde_json::from_value(body).expect("patch");
        let row = writer.equipment_create(patch).await.expect("equipment");
        row["id"].as_str().expect("id").to_owned()
    }

    fn session(id: &str, shooter: Option<&str>, equipment: Option<&str>) -> Snapshot {
        Snapshot {
            session_id: Some(id.to_owned()),
            status: "ended".into(),
            target_id: "issf_10m_air_pistol".into(),
            input_mode: "simulator".into(),
            shooter_id: shooter.map(str::to_owned),
            equipment_id: equipment.map(str::to_owned),
            ..Default::default()
        }
    }

    fn in_use(sessions: i64, equipment: i64, calibration_versions: i64) -> ProfileDelete {
        ProfileDelete::InUse(ProfileUse {
            sessions,
            equipment,
            calibration_versions,
        })
    }

    /// FR-PRO-001: a shooter without a session is deleted. A shooter with
    /// a session or an equipment profile stays, archived or not.
    #[tokio::test]
    async fn fr_pro_001_only_an_unused_shooter_is_deleted() {
        let folder = std::env::temp_dir().join(format!("oosst-delete-{}", uuid::Uuid::now_v7()));
        let (store, writer) = HistoryStore::open(folder.join("oosst.db")).expect("database");
        let unused = new_shooter(&writer, "Unused").await;
        let ana = new_shooter(&writer, "Ana").await;
        let bor = new_shooter(&writer, "Bor").await;
        writer
            .save(session("s1", Some(&ana), None), Vec::new())
            .await
            .expect("session");
        new_equipment(&writer, json!({"name": "LP10", "shooter_id": bor})).await;
        let archive: shooters::ShooterPatch =
            serde_json::from_value(json!({"archived": true})).expect("patch");
        writer
            .shooter_update(ana.clone(), archive)
            .await
            .expect("archived");
        for (id, expected) in [
            (&ana, in_use(1, 0, 0)),
            (&bor, in_use(0, 1, 0)),
            (&unused, ProfileDelete::Deleted),
            (&unused, ProfileDelete::NotFound),
        ] {
            assert_eq!(writer.shooter_delete(id.clone()).await, Ok(expected));
        }
        assert!(store.shooter(&unused).expect("read").is_none());
        assert!(store.shooter(&ana).expect("read").is_some());
        assert!(store.shooter(&bor).expect("read").is_some());
        drop(writer);
        drop(store);
        let _ = std::fs::remove_dir_all(folder);
    }

    /// FR-PRO-002: an equipment profile with a session or a calibration
    /// version stays. The default profile also owns the sessions without
    /// an equipment id. A calibration profile without a version does not
    /// keep its equipment.
    #[tokio::test]
    async fn fr_pro_002_only_an_unused_equipment_profile_is_deleted() {
        let folder = std::env::temp_dir().join(format!("oosst-delete-{}", uuid::Uuid::now_v7()));
        let (store, writer) = HistoryStore::open(folder.join("oosst.db")).expect("database");
        let default = store
            .default_equipment_id()
            .expect("read")
            .expect("default");
        assert_eq!(
            writer.equipment_delete(default.clone()).await,
            Ok(ProfileDelete::Last)
        );
        let target = "issf_10m_air_pistol".to_owned();
        let unused = new_equipment(&writer, json!({"name": "Unused"})).await;
        writer
            .calibration_profile(unused.clone(), target.clone())
            .await
            .expect("empty calibration profile");
        let shot = new_equipment(&writer, json!({"name": "Shot"})).await;
        writer
            .save(session("s1", None, Some(&shot)), Vec::new())
            .await
            .expect("session");
        let calibrated = new_equipment(&writer, json!({"name": "Calibrated"})).await;
        writer
            .calibration_version_create(NewVersion {
                equipment_id: calibrated.clone(),
                target_id: target,
                reason: VersionReason::Manual,
                params: Default::default(),
            })
            .await
            .expect("version");
        for (id, expected) in [
            (&shot, in_use(1, 0, 0)),
            (&calibrated, in_use(0, 0, 1)),
            (&unused, ProfileDelete::Deleted),
            (&unused, ProfileDelete::NotFound),
        ] {
            assert_eq!(writer.equipment_delete(id.clone()).await, Ok(expected));
        }
        let left = store.calibration_profiles().expect("profiles");
        assert!(left.iter().all(|row| row["equipment_id"] != json!(unused)));
        assert!(store.equipment(&unused).expect("read").is_none());

        // A session without an equipment id belongs to the default profile.
        writer
            .save(session("s2", None, None), Vec::new())
            .await
            .expect("session");
        assert_eq!(
            writer.equipment_delete(default.clone()).await,
            Ok(in_use(1, 0, 0))
        );
        assert!(store.equipment(&default).expect("read").is_some());
        drop(writer);
        drop(store);
        let _ = std::fs::remove_dir_all(folder);
    }
}
