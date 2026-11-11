//! Shooter profiles (FR-PRO-001; docs/16 §4.1, docs/17 §4.3). The writer
//! thread creates and edits rows. Reads use read-only connections. An
//! archived shooter keeps its row, so its sessions stay readable.

use super::{error, schema::NOW_UTC, HistoryStore};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Deserializer};
use serde_json::{json, Map, Value};

/// Maximum length of a shooter name, in characters.
pub const NAME_MAX: usize = 80;
/// Maximum length of the shooter notes, in characters.
pub const NOTES_MAX: usize = 2000;
/// Values of `handedness` and `dominant_eye` (docs/16 §4.1).
pub const SIDES: [&str; 2] = ["right", "left"];

const COLUMNS: &str =
    "id,name,handedness,dominant_eye,birth_year,notes,prefs_json,created_utc,archived";

/// Keeps `null` apart from an absent field in a PATCH body.
pub(super) fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(deserializer).map(Some)
}

/// The fields of `POST /api/v1/shooters` and `PATCH /api/v1/shooters/{id}`.
/// An absent field keeps the stored value (PATCH) or takes the default
/// (POST). Unknown fields are refused (A10).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShooterPatch {
    pub name: Option<String>,
    pub handedness: Option<String>,
    pub dominant_eye: Option<String>,
    #[serde(deserialize_with = "present")]
    pub birth_year: Option<Option<i64>>,
    pub notes: Option<String>,
    pub prefs: Option<Map<String, Value>>,
    pub archived: Option<bool>,
}

/// A refused shooter field: the field name and the reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invalid {
    pub field: &'static str,
    pub message: String,
}

pub(super) fn invalid(field: &'static str, message: impl Into<String>) -> Invalid {
    Invalid {
        field,
        message: message.into(),
    }
}

impl ShooterPatch {
    /// Checks the values and trims the name. `create` requires a name.
    pub fn validate(mut self, create: bool) -> Result<Self, Invalid> {
        if let Some(name) = self.name.as_mut() {
            *name = name.trim().to_owned();
        }
        match self.name.as_deref() {
            None if create => return Err(invalid("name", "Enter a shooter name")),
            Some("") => return Err(invalid("name", "The shooter name must not be empty")),
            Some(name) if name.chars().count() > NAME_MAX => {
                return Err(invalid(
                    "name",
                    format!("The shooter name must have {NAME_MAX} characters or fewer"),
                ))
            }
            _ => {}
        }
        for (field, value) in [
            ("handedness", &self.handedness),
            ("dominant_eye", &self.dominant_eye),
        ] {
            if let Some(value) = value {
                if !SIDES.contains(&value.as_str()) {
                    return Err(invalid(field, format!("{field} must be right or left")));
                }
            }
        }
        if let Some(Some(year)) = self.birth_year {
            if !(1900..=2100).contains(&year) {
                return Err(invalid(
                    "birth_year",
                    "The birth year must be from 1900 to 2100",
                ));
            }
        }
        if self
            .notes
            .as_ref()
            .is_some_and(|notes| notes.chars().count() > NOTES_MAX)
        {
            return Err(invalid(
                "notes",
                format!("The notes must have {NOTES_MAX} characters or fewer"),
            ));
        }
        if create && self.archived == Some(true) {
            return Err(invalid("archived", "A new shooter cannot be archived"));
        }
        Ok(self)
    }
}

/// A shooter row as JSON (`prefs_json` becomes `prefs`, `archived` a bool).
fn shooter(row: &Row<'_>) -> rusqlite::Result<Value> {
    let prefs: String = row.get(6)?;
    Ok(json!({
        "id": row.get::<_, String>(0)?,
        "name": row.get::<_, String>(1)?,
        "handedness": row.get::<_, String>(2)?,
        "dominant_eye": row.get::<_, String>(3)?,
        "birth_year": row.get::<_, Option<i64>>(4)?,
        "notes": row.get::<_, String>(5)?,
        "prefs": serde_json::from_str::<Value>(&prefs).unwrap_or_else(|_| json!({})),
        "created_utc": row.get::<_, String>(7)?,
        "archived": row.get::<_, i64>(8)? != 0,
    }))
}

fn read(connection: &Connection, id: &str) -> Result<Option<Value>, String> {
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM shooter WHERE id=?1"),
            [id],
            shooter,
        )
        .optional()
        .map_err(error)
}

/// Inserts a validated shooter and returns its row.
pub(super) fn create(connection: &Connection, patch: &ShooterPatch) -> Result<Value, String> {
    let id = uuid::Uuid::now_v7().to_string();
    let prefs = Value::Object(patch.prefs.clone().unwrap_or_default()).to_string();
    connection
        .execute(
            &format!(
                "INSERT INTO shooter(id,name,handedness,dominant_eye,birth_year,notes,prefs_json,created_utc,archived)
                VALUES(?1,?2,?3,?4,?5,?6,?7,{NOW_UTC},0)"
            ),
            params![
                id,
                patch.name.as_deref().unwrap_or_default(),
                patch.handedness.as_deref().unwrap_or(SIDES[0]),
                patch.dominant_eye.as_deref().unwrap_or(SIDES[0]),
                patch.birth_year.flatten(),
                patch.notes.as_deref().unwrap_or_default(),
                prefs,
            ],
        )
        .map_err(error)?;
    read(connection, &id)?.ok_or_else(|| "The new shooter was not stored".to_owned())
}

/// Applies a validated patch. Returns `Null` for an unknown id.
pub(super) fn update(
    connection: &Connection,
    id: &str,
    patch: &ShooterPatch,
) -> Result<Value, String> {
    let prefs = patch
        .prefs
        .as_ref()
        .map(|prefs| Value::Object(prefs.clone()).to_string());
    let changed = connection
        .execute(
            "UPDATE shooter SET name=coalesce(?2,name),handedness=coalesce(?3,handedness),
            dominant_eye=coalesce(?4,dominant_eye),birth_year=CASE WHEN ?5 THEN ?6 ELSE birth_year END,
            notes=coalesce(?7,notes),prefs_json=coalesce(?8,prefs_json),archived=coalesce(?9,archived)
            WHERE id=?1",
            params![
                id,
                patch.name,
                patch.handedness,
                patch.dominant_eye,
                patch.birth_year.is_some(),
                patch.birth_year.flatten(),
                patch.notes,
                prefs,
                patch.archived,
            ],
        )
        .map_err(error)?;
    if changed == 0 {
        return Ok(Value::Null);
    }
    read(connection, id).map(Option::unwrap_or_default)
}

impl HistoryStore {
    /// Shooters ordered by name. Archived shooters only when
    /// `include_archived` is set (FR-PRO-001).
    pub fn shooters(&self, include_archived: bool) -> Result<Value, String> {
        let connection = self.reader()?;
        let rows: Vec<Value> = connection
            .prepare(&format!(
                "SELECT {COLUMNS} FROM shooter WHERE ?1 OR archived=0
                ORDER BY name COLLATE NOCASE,id"
            ))
            .map_err(error)?
            .query_map([include_archived], shooter)
            .map_err(error)?
            .collect::<Result<_, _>>()
            .map_err(error)?;
        Ok(json!({ "shooters": rows }))
    }

    /// One shooter, archived or not.
    pub fn shooter(&self, id: &str) -> Result<Option<Value>, String> {
        read(&self.reader()?, id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Snapshot;

    fn patch(value: Value) -> ShooterPatch {
        serde_json::from_value(value).expect("patch")
    }

    #[test]
    fn fr_pro_001_shooter_input_is_validated() {
        let ok = patch(json!({"name": "  Ana  ", "handedness": "left"}))
            .validate(true)
            .expect("valid");
        assert_eq!(ok.name.as_deref(), Some("Ana"));
        let field =
            |value: Value, create: bool| patch(value).validate(create).err().map(|e| e.field);
        assert_eq!(field(json!({}), true), Some("name"));
        assert_eq!(field(json!({}), false), None);
        assert_eq!(field(json!({"name": "   "}), false), Some("name"));
        assert_eq!(field(json!({"name": "x".repeat(81)}), true), Some("name"));
        assert_eq!(
            field(json!({"name": "A", "handedness": "both"}), true),
            Some("handedness")
        );
        assert_eq!(
            field(json!({"dominant_eye": "centre"}), false),
            Some("dominant_eye")
        );
        assert_eq!(
            field(json!({"birth_year": 1800}), false),
            Some("birth_year")
        );
        assert_eq!(field(json!({"birth_year": null}), false), None);
        assert_eq!(
            field(json!({"name": "A", "archived": true}), true),
            Some("archived")
        );
        assert!(serde_json::from_value::<ShooterPatch>(json!({"colour": "red"})).is_err());
    }

    /// FR-PRO-001: create, edit, archive and unarchive. The archived
    /// shooter leaves the default list and its sessions stay readable.
    #[tokio::test]
    async fn fr_pro_001_archived_shooter_keeps_its_sessions_readable() {
        let folder = std::env::temp_dir().join(format!("oosst-shooters-{}", uuid::Uuid::now_v7()));
        let path = folder.join("oosst.db");
        let (store, writer) = HistoryStore::open(path.clone()).expect("database");
        let ana = writer
            .shooter_create(patch(json!({"name": "Ana", "birth_year": 2004})))
            .await
            .expect("created");
        assert_eq!(ana["handedness"], "right");
        assert_eq!(ana["archived"], false);
        let id = ana["id"].as_str().expect("id").to_owned();
        let edited = writer
            .shooter_update(
                id.clone(),
                patch(json!({"name": "Ana K.", "dominant_eye": "left", "birth_year": null})),
            )
            .await
            .expect("edited");
        assert_eq!(edited["name"], "Ana K.");
        assert_eq!(edited["dominant_eye"], "left");
        assert_eq!(edited["birth_year"], Value::Null);
        assert_eq!(edited["created_utc"], ana["created_utc"]);
        let session = Snapshot {
            session_id: Some("ana-session".into()),
            status: "ended".into(),
            title: "Ana training".into(),
            target_id: "issf_10m_air_pistol".into(),
            input_mode: "simulator".into(),
            ..Default::default()
        };
        writer.save(session, Vec::new()).await.expect("session");
        Connection::open(&path)
            .expect("database")
            .execute("UPDATE session SET shooter_id=?1", [&id])
            .expect("link");
        let archived = writer
            .shooter_update(id.clone(), patch(json!({"archived": true})))
            .await
            .expect("archived");
        assert_eq!(archived["archived"], true);
        assert_eq!(store.shooters(false).expect("list")["shooters"], json!([]));
        assert_eq!(store.shooters(true).expect("list")["shooters"][0]["id"], id);
        assert_eq!(
            store.shooter(&id).expect("read").expect("row")["archived"],
            true
        );
        let filter = super::super::query::SessionFilter {
            shooter_id: Some(id.clone()),
            ..Default::default()
        };
        let sessions = store.list_sessions(&filter).expect("sessions");
        assert_eq!(sessions["sessions"][0]["id"], "ana-session");
        assert!(store.session("ana-session").expect("read").is_some());
        let restored = writer
            .shooter_update(id.clone(), patch(json!({"archived": false})))
            .await
            .expect("unarchived");
        assert_eq!(restored["archived"], false);
        assert_eq!(
            store.shooters(false).expect("list")["shooters"][0]["id"],
            id
        );
        assert_eq!(
            writer
                .shooter_update("missing".into(), patch(json!({"name": "X"})))
                .await
                .expect("no error"),
            Value::Null
        );
        drop(writer);
        drop(store);
        let _ = std::fs::remove_dir_all(folder);
    }
}
