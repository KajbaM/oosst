//! Equipment profiles (FR-PRO-002, FR-CAP-007; docs/16 §4.1, §4.7). The
//! writer thread creates and edits rows. Reads use read-only connections.
//!
//! - `camera_json`: [`crate::camera::EquipmentCamera`].
//! - `detection_json`: a merge patch of the `equip` settings, except
//!   `audio.*` and `shot.*` (docs/08 §11).
//! - `audio_json`: a merge patch of the `audio.*` and `shot.*` settings
//!   (docs/09 §10).
//! - `projectile_mm`: the projectile override, mm, or NULL.

use super::shooters::{invalid, present, Invalid, NAME_MAX, NOTES_MAX};
use super::{error, schema::NOW_UTC, HistoryStore};
use oosst_core::settings::Settings;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::Deserialize;
use serde_json::{json, Value};

/// Values of `gun_type` (docs/16 §4.1), from the core (A2).
pub const GUN_TYPES: [&str; 6] = oosst_core::audio::GunType::NAMES;
/// Top-level settings groups that the audio part holds.
pub const AUDIO_GROUPS: [&str; 2] = ["audio", "shot"];

const COLUMNS: &str = "id,shooter_id,name,gun_type,camera_json,detection_json,audio_json,
    fingerprints_json,projectile_mm,notes,created_utc,updated_utc";

/// The fields of `POST /api/v1/equipment` and `PATCH /api/v1/equipment/{id}`.
/// An absent field keeps the stored value (PATCH) or takes the default
/// (POST). `camera`, `detection` and `audio` replace the stored part.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct EquipmentPatch {
    pub name: Option<String>,
    pub gun_type: Option<String>,
    #[serde(deserialize_with = "present")]
    pub shooter_id: Option<Option<String>>,
    pub notes: Option<String>,
    #[serde(deserialize_with = "present")]
    pub projectile_mm: Option<Option<f64>>,
    pub camera: Option<Value>,
    pub detection: Option<Value>,
    pub audio: Option<Value>,
}

/// Checks a settings part: an object with only `equip` settings of its
/// groups, valid against the schema.
fn check_layer(field: &'static str, layer: &Value, audio: bool) -> Result<(), Invalid> {
    let Value::Object(groups) = layer else {
        return Err(invalid(field, format!("{field} must be an object")));
    };
    if let Some(group) = groups
        .keys()
        .find(|group| AUDIO_GROUPS.contains(&group.as_str()) != audio)
    {
        return Err(invalid(field, format!("{field} must not contain {group}")));
    }
    let (other, _) = Settings::split_patch(layer, "equip");
    if other.as_object().is_some_and(|other| !other.is_empty()) {
        return Err(invalid(
            field,
            format!("{field} holds only equipment settings, not {other}"),
        ));
    }
    Settings::default()
        .apply_patch(layer)
        .map(|_| ())
        .map_err(|e| invalid(field, e.to_string()))
}

impl EquipmentPatch {
    /// Checks the values and trims the name. `create` requires a name.
    pub fn validate(mut self, create: bool) -> Result<Self, Invalid> {
        if let Some(name) = self.name.as_mut() {
            *name = name.trim().to_owned();
        }
        match self.name.as_deref() {
            None if create => return Err(invalid("name", "Enter an equipment name")),
            Some("") => return Err(invalid("name", "The equipment name must not be empty")),
            Some(name) if name.chars().count() > NAME_MAX => {
                return Err(invalid(
                    "name",
                    format!("The equipment name must have {NAME_MAX} characters or fewer"),
                ))
            }
            _ => {}
        }
        if let Some(gun) = self.gun_type.as_deref() {
            if !GUN_TYPES.contains(&gun) {
                return Err(invalid(
                    "gun_type",
                    format!("gun_type must be one of {}", GUN_TYPES.join(", ")),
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
        if let Some(Some(mm)) = self.projectile_mm {
            if !mm.is_finite() || mm <= 0.0 || mm > 20.0 {
                return Err(invalid(
                    "projectile_mm",
                    "The projectile diameter must be more than 0 mm and 20 mm or less",
                ));
            }
        }
        if let Some(camera) = &self.camera {
            crate::camera::EquipmentCamera::deserialize(camera)
                .map_err(|e| invalid("camera", e.to_string()))?;
        }
        if let Some(detection) = &self.detection {
            check_layer("detection", detection, false)?;
        }
        if let Some(audio) = &self.audio {
            check_layer("audio", audio, true)?;
        }
        Ok(self)
    }
}

fn object(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|_| json!({}))
}

/// An equipment row as JSON (the `_json` columns lose their suffix).
fn equipment(row: &Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "id": row.get::<_, String>(0)?,
        "shooter_id": row.get::<_, Option<String>>(1)?,
        "name": row.get::<_, String>(2)?,
        "gun_type": row.get::<_, String>(3)?,
        "camera": object(&row.get::<_, String>(4)?),
        "detection": object(&row.get::<_, String>(5)?),
        "audio": object(&row.get::<_, String>(6)?),
        "fingerprints": object(&row.get::<_, String>(7)?),
        "projectile_mm": row.get::<_, Option<f64>>(8)?,
        "notes": row.get::<_, String>(9)?,
        "created_utc": row.get::<_, String>(10)?,
        "updated_utc": row.get::<_, String>(11)?,
    }))
}

fn read(connection: &Connection, id: &str) -> Result<Option<Value>, String> {
    connection
        .query_row(
            &format!("SELECT {COLUMNS} FROM equipment_profile WHERE id=?1"),
            [id],
            equipment,
        )
        .optional()
        .map_err(error)
}

fn text(value: Option<&Value>) -> Option<String> {
    value.map(Value::to_string)
}

/// Inserts a validated profile and returns its row.
pub(super) fn create(connection: &Connection, patch: &EquipmentPatch) -> Result<Value, String> {
    let id = uuid::Uuid::now_v7().to_string();
    let empty = json!({});
    connection
        .execute(
            &format!(
                "INSERT INTO equipment_profile(id,shooter_id,name,gun_type,camera_json,detection_json,
                audio_json,projectile_mm,notes,created_utc,updated_utc)
                VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,{NOW_UTC},{NOW_UTC})"
            ),
            params![
                id,
                patch.shooter_id.clone().flatten(),
                patch.name.as_deref().unwrap_or_default(),
                patch.gun_type.as_deref().unwrap_or("other"),
                patch.camera.as_ref().unwrap_or(&empty).to_string(),
                patch.detection.as_ref().unwrap_or(&empty).to_string(),
                patch.audio.as_ref().unwrap_or(&empty).to_string(),
                patch.projectile_mm.flatten(),
                patch.notes.as_deref().unwrap_or_default(),
            ],
        )
        .map_err(error)?;
    read(connection, &id)?.ok_or_else(|| "The new equipment profile was not stored".to_owned())
}

/// Applies a validated patch. Returns `Null` for an unknown id.
pub(super) fn update(
    connection: &Connection,
    id: &str,
    patch: &EquipmentPatch,
) -> Result<Value, String> {
    let changed = connection
        .execute(
            &format!(
                "UPDATE equipment_profile SET name=coalesce(?2,name),gun_type=coalesce(?3,gun_type),
                shooter_id=CASE WHEN ?4 THEN ?5 ELSE shooter_id END,notes=coalesce(?6,notes),
                projectile_mm=CASE WHEN ?7 THEN ?8 ELSE projectile_mm END,
                camera_json=coalesce(?9,camera_json),detection_json=coalesce(?10,detection_json),
                audio_json=coalesce(?11,audio_json),updated_utc={NOW_UTC} WHERE id=?1"
            ),
            params![
                id,
                patch.name,
                patch.gun_type,
                patch.shooter_id.is_some(),
                patch.shooter_id.clone().flatten(),
                patch.notes,
                patch.projectile_mm.is_some(),
                patch.projectile_mm.flatten(),
                text(patch.camera.as_ref()),
                text(patch.detection.as_ref()),
                text(patch.audio.as_ref()),
            ],
        )
        .map_err(error)?;
    if changed == 0 {
        return Ok(Value::Null);
    }
    read(connection, id).map(Option::unwrap_or_default)
}

impl HistoryStore {
    /// Equipment profiles ordered by name (FR-PRO-002).
    pub fn equipment_list(&self) -> Result<Vec<Value>, String> {
        let connection = self.reader()?;
        let rows = connection
            .prepare(&format!(
                "SELECT {COLUMNS} FROM equipment_profile ORDER BY name COLLATE NOCASE,id"
            ))
            .map_err(error)?
            .query_map([], equipment)
            .map_err(error)?
            .collect::<Result<_, _>>()
            .map_err(error);
        rows
    }

    /// One equipment profile.
    pub fn equipment(&self, id: &str) -> Result<Option<Value>, String> {
        read(&self.reader()?, id)
    }

    /// The fire mode of the newest session, of the equipment profile
    /// `equipment_id` when given (the source gate set of design decision 6).
    /// `mixed` and an unknown value give `None`.
    pub fn newest_fire_mode(
        &self,
        equipment_id: Option<&str>,
    ) -> Result<Option<oosst_core::audio::FireMode>, String> {
        let mode: Option<Option<String>> = self
            .reader()?
            .query_row(
                "SELECT fire_mode FROM session WHERE status!='discarded'
                    AND (?1 IS NULL OR equipment_id=?1)
                ORDER BY started_utc DESC,id DESC LIMIT 1",
                [equipment_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(error)?;
        Ok(mode
            .flatten()
            .and_then(|mode| serde_json::from_value(Value::String(mode)).ok()))
    }

    /// The default profile: the first one created (docs/16 §4.7a).
    pub fn default_equipment_id(&self) -> Result<Option<String>, String> {
        self.reader()?
            .query_row(
                "SELECT id FROM equipment_profile ORDER BY created_utc,id LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn patch(value: Value) -> EquipmentPatch {
        serde_json::from_value(value).expect("patch")
    }

    #[test]
    fn fr_pro_002_equipment_input_is_validated() {
        let field =
            |value: Value, create: bool| patch(value).validate(create).err().map(|e| e.field);
        assert_eq!(field(json!({"name": " LP10 "}), true), None);
        assert_eq!(field(json!({}), true), Some("name"));
        assert_eq!(field(json!({"gun_type": "bow"}), false), Some("gun_type"));
        assert_eq!(
            field(json!({"projectile_mm": 0}), false),
            Some("projectile_mm")
        );
        assert_eq!(field(json!({"projectile_mm": null}), false), None);
        assert_eq!(field(json!({"camera": {"zoom": 1}}), false), Some("camera"));
        assert_eq!(
            field(json!({"detection": {"station": {"port": 1}}}), false),
            Some("detection")
        );
        assert_eq!(
            field(
                json!({"detection": {"audio": {"refractory_ms": 100}}}),
                false
            ),
            Some("detection")
        );
        assert_eq!(
            field(json!({"audio": {"d1": {"threshold": 90}}}), false),
            Some("audio")
        );
        assert_eq!(
            field(json!({"detection": {"d1": {"threshold": 999}}}), false),
            Some("detection")
        );
        assert!(serde_json::from_value::<EquipmentPatch>(json!({"colour": "red"})).is_err());
    }

    /// FR-PRO-002: a profile stores and returns the camera identity, mode
    /// and control values, the detection and audio settings, the
    /// fingerprints and the projectile override.
    #[tokio::test]
    async fn fr_pro_002_equipment_profile_round_trip() {
        let folder = std::env::temp_dir().join(format!("oosst-equipment-{}", uuid::Uuid::now_v7()));
        let (store, writer) = HistoryStore::open(folder.join("oosst.db")).expect("database");
        let default = store
            .default_equipment_id()
            .expect("read")
            .expect("default");
        let camera = json!({
            "device_id": "usb-1",
            "identity": {"name": "Cam", "vendor_id": "046d", "product_id": "0825", "serial": "S1"},
            "mode": {"fourcc": "GREY", "width": 640, "height": 480,
                "interval_numerator": 1, "interval_denominator": 60},
            "controls": {"10094850": 1, "10094851": 120}
        });
        let detection = json!({"d1": {"threshold": 90}, "gate": {"min_confidence": 0.7}});
        let audio = json!({"audio": {"refractory_ms": 150}, "shot": {"gates": {"recoil": false}}});
        let created = writer
            .equipment_create(
                patch(
                    json!({"name": "LP10", "gun_type": "air_pistol", "camera": camera,
                    "detection": detection, "audio": audio, "projectile_mm": 4.5,
                    "notes": "Steyr"}),
                )
                .validate(true)
                .expect("valid"),
            )
            .await
            .expect("created");
        let id = created["id"].as_str().expect("id").to_owned();
        let stored = store.equipment(&id).expect("read").expect("row");
        assert_eq!(stored, created);
        assert_eq!(stored["camera"], camera);
        assert_eq!(stored["detection"], detection);
        assert_eq!(stored["audio"], audio);
        assert_eq!(stored["projectile_mm"], 4.5);
        assert_eq!(stored["gun_type"], "air_pistol");
        let decoded: crate::camera::EquipmentCamera =
            serde_json::from_value(stored["camera"].clone()).expect("camera");
        assert_eq!(decoded.controls["10094851"], 120);
        assert_eq!(
            decoded.identity.expect("identity").serial.as_deref(),
            Some("S1")
        );
        let edited = writer
            .equipment_update(
                id.clone(),
                patch(json!({"projectile_mm": null, "camera": {"controls": {"10094851": 80}}})),
            )
            .await
            .expect("edited");
        assert_eq!(edited["projectile_mm"], Value::Null);
        assert_eq!(edited["camera"], json!({"controls": {"10094851": 80}}));
        assert_eq!(edited["detection"], detection);
        assert_eq!(edited["name"], "LP10");
        let prints = json!({"air": {"n_shots": 5}});
        writer
            .save_fingerprints(prints.clone())
            .await
            .expect("prints");
        let default_row = store.equipment(&default).expect("read").expect("row");
        assert_eq!(default_row["fingerprints"], prints);
        assert_eq!(store.equipment_list().expect("list").len(), 2);
        assert_eq!(
            writer
                .equipment_update("missing".into(), patch(json!({"name": "X"})))
                .await
                .expect("no error"),
            Value::Null
        );
        drop(writer);
        drop(store);
        let _ = std::fs::remove_dir_all(folder);
    }
}
