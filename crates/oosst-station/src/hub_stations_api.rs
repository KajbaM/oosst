//! The station list routes of the hub (FR-HUB-002, docs/17 §4.9,
//! ADR-023).
//!
//! - `GET /api/v1/hub/stations` (`read`) gives the stations sorted by the
//!   lane number, and the state of the mDNS browse.
//! - In station mode the routes give 409 `not_supported_in_station_mode`
//!   and open no connection (NFR-SEC-002).

use crate::{hub_discovery::Discovery, shooters_api::ApiError, AppState};
use axum::{extract::State, http::StatusCode, Json};
use serde_json::{json, Value};
use std::sync::Arc;

/// The rejection code of a hub route on a station.
pub const STATION_MODE_CODE: &str = "not_supported_in_station_mode";

/// The discovery of the hub, else 409 `not_supported_in_station_mode`.
fn discovery(state: &AppState) -> Result<&Arc<Discovery>, ApiError> {
    state.stations.as_ref().ok_or_else(|| {
        state.stats.hub_mode_refused();
        tracing::warn!("hub station route refused in station mode");
        ApiError::new(
            StatusCode::CONFLICT,
            STATION_MODE_CODE,
            "the station list is a hub route: start the station with --hub",
        )
    })
}

/// `GET /api/v1/hub/stations`.
pub async fn list(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let discovery = discovery(&state)?;
    Ok(Json(json!({
        "stations": discovery.stations(),
        "discovery": discovery.state_json(),
    })))
}
