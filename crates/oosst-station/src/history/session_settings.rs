//! The settings snapshot of a stored session.

use super::{aim, error};
use oosst_core::settings::Settings;
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

/// The settings of the stored session `id`, with the former shot keys
/// converted (A12, design decision 6): the source gate set is the session
/// fire mode; the live delay is the one of the gun type of the session
/// equipment profile, else of the session fire mode. A stored session
/// keeps each value (A9).
pub(crate) fn stored_session_settings(
    connection: &Connection,
    id: &str,
) -> Result<Option<Settings>, String> {
    use oosst_core::audio::{FireMode, GunType};
    let row: Option<(Option<String>, Option<String>, Option<String>)> = connection
        .query_row(
            "SELECT s.settings_json,s.fire_mode,e.gun_type FROM session s
                LEFT JOIN equipment_profile e ON e.id=s.equipment_id WHERE s.id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(error)?;
    let Some((Some(text), fire_mode, gun_type)) = row else {
        return Ok(None);
    };
    let session_mode: Option<FireMode> =
        fire_mode.and_then(|mode| serde_json::from_value(Value::String(mode)).ok());
    let live_fire_mode = match (gun_type.as_deref().and_then(GunType::parse), session_mode) {
        (Some(gun), _) => gun.live_fire_mode(),
        (None, Some(mode @ (FireMode::Air | FireMode::Cartridge))) => mode,
        (None, _) => FireMode::Air,
    };
    let context = oosst_core::settings::MigrateContext {
        source_fire_mode: session_mode.unwrap_or(FireMode::Dry),
        live_fire_mode,
        keep_defaults: true,
    };
    // FR-DET-008: the former px detection settings convert with the image
    // width of the session frames, which the calibration of the session
    // used, so a recompute gives the same px values (A9).
    let image_width = aim::raw_frame(connection, id)?.map(|(_, frame)| frame.width_px);
    Ok(crate::app_settings::stored_settings(
        "session settings",
        &text,
        context,
        image_width,
    ))
}

/// The settings snapshot of a new session (docs/16 §4.3). The lane name
/// is the resolved lane name of the session start (FR-PAR-019): a null
/// `station.lane_name` becomes the host name. The snapshot stays a valid
/// settings document.
pub(super) fn session_settings_json(settings: &Settings) -> Result<String, String> {
    let mut snapshot = settings.clone();
    snapshot.station.lane_name = Some(crate::network::lane(&settings.station).name);
    serde_json::to_string(&snapshot).map_err(error)
}

/// The metric parameters of the stored session `id` (FR-MET-002): the
/// `metrics` and `trace` objects of `settings_json`, or the schema defaults
/// when the column is `NULL` or an object does not parse, with the control
/// time `control_ms`.
pub(crate) fn stored_metric_params(
    connection: &Connection,
    id: &str,
    control_ms: u32,
) -> Result<oosst_core::metrics::MetricParams, String> {
    let text: Option<String> = connection
        .query_row(
            "SELECT settings_json FROM session WHERE id=?1",
            [id],
            |row| row.get(0),
        )
        .optional()
        .map_err(error)?
        .flatten();
    let stored: Value = text
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null);
    fn part<T: serde::de::DeserializeOwned + Default>(stored: &Value, key: &str, id: &str) -> T {
        match stored
            .get(key)
            .map(|value| serde_json::from_value(value.clone()))
        {
            Some(Ok(value)) => value,
            Some(Err(problem)) => {
                tracing::warn!(session = id, key, %problem, "stored settings ignored; defaults used");
                T::default()
            }
            None => T::default(),
        }
    }
    let metrics: oosst_core::settings::MetricsSettings = part(&stored, "metrics", id);
    let trace: oosst_core::settings::TraceSettings = part(&stored, "trace", id);
    oosst_core::metrics::MetricParams::from_settings(&metrics, &trace).with_control_ms(control_ms)
}
