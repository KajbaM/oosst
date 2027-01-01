//! The sensors in the REST API: the source list (FR-EXT-002), select and
//! forget (FR-SEN-002), readiness and diagnostics (FR-SEN-006).

use super::{
    manager::{DeviceState, Link, Selection, MAX_SELECTED},
    FoundSensor, Sensors, StreamSpec,
};
use crate::{
    access::Role,
    shooters_api::{store, ApiError},
    sources::{
        ControlDescriptor, DeviceInfo, SourceAdapter, SourceKind, SourceStatus, StreamDescriptor,
    },
    AppState,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use oosst_core::{sensor::clock::ClockStats, settings::SensorSettings};
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::Arc};

/// One sensor of the source list: a selected device, a device that a
/// transport finds, or both. A transport whose search failed is one entry
/// with the error and without a device.
pub struct SensorSource {
    found: Result<Option<FoundSensor>, String>,
    selected: Option<(Arc<DeviceState>, Link)>,
    owner: bool,
}

fn transport_name(sensors: &Sensors, name: &str) -> &'static str {
    let mut names = sensors.adapters().map(|adapter| adapter.transport());
    names.find(|known| *known == name).unwrap_or("none")
}

/// The sensors for `GET /api/v1/devices/sources`. Empty while the sensors
/// are off. Blocks: call it off the async threads.
pub fn sources(sensors: &Sensors, role: Option<Role>) -> Vec<Box<dyn SourceAdapter>> {
    if !sensors.enabled() {
        return Vec::new();
    }
    let owner = role == Some(Role::Owner);
    let mut selected: BTreeMap<String, Arc<DeviceState>> = sensors
        .selected()
        .into_iter()
        .map(|device| (device.id.clone(), device))
        .collect();
    let mut list: Vec<Box<dyn SourceAdapter>> = Vec::new();
    for (_, found) in sensors.discover() {
        match found {
            Ok(found) => {
                for sensor in found {
                    let state = selected.remove(&sensor.device.id);
                    list.push(Box::new(SensorSource {
                        found: Ok(Some(sensor)),
                        selected: state.map(|state| (Arc::clone(&state), state.link())),
                        owner,
                    }));
                }
            }
            Err(error) => list.push(Box::new(SensorSource {
                found: Err(error),
                selected: None,
                owner,
            })),
        }
    }
    // A selected device that no transport finds now stays in the list.
    for state in selected.into_values() {
        let device = DeviceInfo {
            id: state.id.clone(),
            name: state.selection.name.clone(),
            transport: transport_name(sensors, &state.selection.transport),
            available: false,
            capabilities: Vec::new(),
        };
        let link = state.link();
        list.push(Box::new(SensorSource {
            found: Ok(Some(FoundSensor {
                device,
                streams: Vec::new(),
            })),
            selected: Some((state, link)),
            owner,
        }));
    }
    list
}

impl SensorSource {
    /// The streams that the open device gave, else the streams that the
    /// transport knows without an open.
    fn specs(&self) -> Vec<StreamSpec> {
        let open = self.selected.iter().flat_map(|(_, link)| &link.streams);
        let specs: Vec<StreamSpec> = open.map(|stream| stream.spec.clone()).collect();
        match &self.found {
            Ok(Some(found)) if specs.is_empty() => found.streams.clone(),
            _ => specs,
        }
    }
}

impl SourceAdapter for SensorSource {
    fn kind(&self) -> SourceKind {
        SourceKind::Sensor
    }

    fn discover(&self) -> Result<Vec<DeviceInfo>, String> {
        let found = self.found.clone()?;
        let mut devices: Vec<DeviceInfo> = found.map(|found| found.device).into_iter().collect();
        for device in &mut devices {
            device.capabilities = self.specs().iter().map(|spec| spec.kind.id()).collect();
        }
        Ok(devices)
    }

    fn status(&self) -> SourceStatus {
        let Some((_, link)) = &self.selected else {
            return SourceStatus::default();
        };
        SourceStatus {
            connected: link.connected,
            battery_pct: link.battery_pct,
            signal_pct: link.signal_pct,
            errors: link.error.clone().into_iter().collect(),
        }
    }

    fn controls(&self) -> Result<Vec<ControlDescriptor>, String> {
        Ok(Vec::new())
    }

    fn streams(&self) -> Vec<StreamDescriptor> {
        let device = self.found.as_ref().ok().and_then(Option::as_ref);
        self.specs()
            .iter()
            .map(|spec| StreamDescriptor {
                device_id: device.map(|found| found.device.id.clone()),
                kind: spec.kind.descriptor(),
                rate_hz: spec.rate_hz,
            })
            .collect()
    }

    fn sensor(&self) -> Option<Value> {
        let link = self.selected.as_ref().map(|(_, link)| link);
        let streams: Vec<Value> = link
            .iter()
            .flat_map(|link| &link.streams)
            .map(|stream| stream.counters(self.owner))
            .collect();
        Some(json!({
            "selected": link.is_some(),
            "number": self.selected.as_ref().map(|(state, _)| state.number),
            "firmware": link.and_then(|link| link.firmware.clone()),
            "losses": link.map_or(0, |link| link.losses),
            "clock": link.and_then(|link| link.clock.as_ref()).map(clock_json),
            "streams": streams,
        }))
    }
}

/// The clock model of a device (FR-SEN-003, FR-SEN-006).
fn clock_json(clock: &ClockStats) -> Value {
    json!({
        "method": clock.method,
        "quality": clock.quality,
        "offset_known": clock.offset_error_us.is_some(),
        "residual_us": clock.residual_us,
        "drift_ppm": clock.drift_ppm,
        "restarts": clock.restarts,
    })
}

/// The readiness item: a selected sensor that is not connected is a
/// warning, never a failure (FR-SEN-006). `None` without a selected sensor.
pub fn readiness(sensors: &Sensors) -> Option<Value> {
    let selected = sensors.selected();
    if !sensors.enabled() || selected.is_empty() {
        return None;
    }
    let mut missing = false;
    let devices: Vec<Value> = selected
        .iter()
        .map(|device| {
            let link = device.link();
            missing |= !link.connected;
            json!({
                "name": device.selection.name,
                "connected": link.connected,
                "error": link.error,
            })
        })
        .collect();
    let status = if missing { "warn" } else { "ok" };
    Some(json!({"status": status, "devices": devices}))
}

/// The counters for the diagnostics and the bundle, without a device id, a
/// name or a sample value (FR-SEN-006). A support bundle goes to other
/// persons, so it has no record count of a physiological kind. Null while
/// the sensors are off.
pub fn diagnostics(sensors: &Sensors) -> Value {
    if !sensors.enabled() {
        return Value::Null;
    }
    let devices: Vec<Value> = sensors
        .selected()
        .iter()
        .map(|device| {
            let link = device.link();
            let streams: Vec<Value> = link.streams.iter().map(|s| s.counters(false)).collect();
            json!({
                "number": device.number,
                "transport": device.selection.transport,
                "connected": link.connected,
                "error": link.error,
                "losses": link.losses,
                "clock": link.clock.as_ref().map(clock_json),
                "streams": streams,
            })
        })
        .collect();
    json!({"devices": devices})
}

/// `GET /api/v1/devices/sensors`: the ways to connect a sensor that this
/// station has. The UI has no sensor control when the list is empty (A11).
pub async fn transports(State(state): State<AppState>) -> Json<Value> {
    let transports: Vec<&str> = state.sensors.adapters().map(|a| a.transport()).collect();
    Json(json!({"enabled": state.sensors.enabled(), "transports": transports}))
}

/// `PUT /api/v1/devices/sensors/{id}`: selects the sensor and opens it
/// (FR-SEN-002). The library keeps the selection for the next start.
pub async fn select(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let conflict = |message: &str| ApiError::new(StatusCode::CONFLICT, "conflict", message);
    let sensors = Arc::clone(&state.sensors);
    if !sensors.enabled() {
        return Err(conflict("The sensors are off. Turn them on first"));
    }
    let _change = sensors.change.lock().await;
    if sensors.is_selected(&id) {
        return Ok(StatusCode::NO_CONTENT);
    }
    if sensors.selected().len() >= MAX_SELECTED {
        return Err(conflict("16 sensors are selected. Forget one first"));
    }
    let search = Arc::clone(&sensors);
    let found = tokio::task::spawn_blocking(move || search.discover())
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;
    let selection = found.into_iter().find_map(|(transport, found)| {
        let device = found.ok()?.into_iter().find(|s| s.device.id == id)?.device;
        Some(Selection {
            transport: transport.to_owned(),
            name: device.name,
        })
    });
    let Some(selection) = selection else {
        return Err(not_found());
    };
    store(&state)?
        .writer()
        .select_sensor(id.clone(), Some(selection.clone()))
        .await
        .map_err(ApiError::internal)?;
    sensors.select(&id, selection);
    Ok(StatusCode::NO_CONTENT)
}

/// `DELETE /api/v1/devices/sensors/{id}`: closes the sensor and forgets it
/// (FR-SEN-002). It works also for a sensor that is not connected and while
/// the sensors are off.
pub async fn forget(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let sensors = Arc::clone(&state.sensors);
    let _change = sensors.change.lock().await;
    if !sensors.is_selected(&id) {
        return Err(not_found());
    }
    store(&state)?
        .writer()
        .select_sensor(id.clone(), None)
        .await
        .map_err(ApiError::internal)?;
    let closing = Arc::clone(&sensors);
    tokio::task::spawn_blocking(move || closing.forget(&id))
        .await
        .map_err(|error| ApiError::internal(error.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

/// Selects the sensors of a restored library and forgets the others
/// (FR-SET-009), as a start of the station does.
pub async fn reload(state: &AppState) -> Result<(), String> {
    // A hub has no sensors.
    let Some(history) = state.history.clone().filter(|_| state.mode.has_devices()) else {
        return Ok(());
    };
    let sensors = Arc::clone(&state.sensors);
    let _change = sensors.change.lock().await;
    let changing = Arc::clone(&sensors);
    tokio::task::spawn_blocking(move || {
        let stored = history.selected_sensors()?;
        for device in changing.selected() {
            if stored.get(&device.id) != Some(&device.selection) {
                changing.forget(&device.id);
            }
        }
        for (id, selection) in stored {
            changing.select(&id, selection);
        }
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

fn not_found() -> ApiError {
    ApiError::new(StatusCode::NOT_FOUND, "not_found", "Sensor not found")
}

impl Sensors {
    /// Loads the selected sensors of the library and applies the settings:
    /// the start of the station (FR-SEN-002).
    pub fn restore(
        self: &Arc<Self>,
        selected: BTreeMap<String, Selection>,
        settings: &SensorSettings,
    ) {
        for (id, selection) in selected {
            self.select(&id, selection);
        }
        self.apply(settings);
    }
}
