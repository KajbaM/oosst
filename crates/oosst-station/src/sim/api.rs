//! Simulator REST endpoints (docs/17 §4.1, FR-SIM-002, FR-SIM-003).
//!
//! - `GET /api/v1/simulator`: status of the simulated devices, the
//!   scenario time now and the scenario time of session time 0.
//! - `GET /api/v1/simulator/truth?from_ms&to_ms&step_ms`: the ground
//!   truth (`oosst.sim.truth.v1`); with `step_ms`, also the sampled path.
//! - `POST /api/v1/simulator/events`: injects one scenario event. Its
//!   `t_s` is the delay from now.

use crate::{AppState, Command};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use oosst_core::simulator::scenario::Event;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use tokio::{sync::oneshot, time};

fn simulator(state: &AppState) -> Result<&Arc<super::SimDevices>, (StatusCode, String)> {
    state.camera_settings.simulator().ok_or((
        StatusCode::NOT_FOUND,
        "The station does not run with simulated devices (start it with --simulate)".to_owned(),
    ))
}

/// Scenario time of session time 0, µs, when a session clock runs.
pub(crate) async fn session_origin_us(
    state: &AppState,
    simulator: &super::SimDevices,
) -> Option<i64> {
    let (reply, result) = oneshot::channel();
    state
        .commands
        .send(Command::ClockOrigin(reply))
        .await
        .ok()?;
    let origin = time::timeout(Duration::from_millis(250), result)
        .await
        .ok()?
        .ok()??;
    Some(simulator.scenario_us(origin))
}

/// [`session_origin_us`] for the offline commands (`record-raw`,
/// `replay`): it asks again for up to 30 s. The actor answers in order, and in
/// these commands it waits for each write, so a slow disk can delay the
/// answer for some seconds.
pub(crate) async fn session_origin_us_waiting(
    state: &AppState,
    simulator: &super::SimDevices,
) -> Option<i64> {
    for _ in 0..120 {
        if let Some(origin) = session_origin_us(state, simulator).await {
            return Some(origin);
        }
    }
    None
}

pub async fn status(State(state): State<AppState>) -> Json<Value> {
    let Some(simulator) = state.camera_settings.simulator() else {
        return Json(json!({"active": false}));
    };
    let mut status = simulator.status_json();
    status["session_origin_us"] = json!(session_origin_us(&state, simulator).await);
    Json(status)
}

/// The times have 32 bits (24 days), so that the time in µs has no overflow.
#[derive(Deserialize)]
pub struct TruthQuery {
    from_ms: Option<i32>,
    to_ms: Option<i32>,
    step_ms: Option<i32>,
}

pub async fn truth(
    State(state): State<AppState>,
    Query(query): Query<TruthQuery>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let simulator = simulator(&state)?;
    let path = match query.step_ms {
        Some(step_ms) if step_ms >= 1 => Some((
            i64::from(query.from_ms.unwrap_or(0)) * 1000,
            query.to_ms.map_or_else(
                || simulator.scenario.duration_us(),
                |ms| i64::from(ms) * 1000,
            ),
            i64::from(step_ms) * 1000,
        )),
        Some(_) => {
            return Err((
                StatusCode::BAD_REQUEST,
                "step_ms must be at least 1".to_owned(),
            ))
        }
        None => None,
    };
    let origin = session_origin_us(&state, simulator).await;
    let mut truth = serde_json::to_value(simulator.truth(path))
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;
    truth["session_origin_us"] = json!(origin);
    Ok(Json(truth))
}

pub async fn inject(
    State(state): State<AppState>,
    Json(event): Json<Event>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let simulator = simulator(&state)?;
    let event = simulator
        .inject(event)
        .map_err(|error| (StatusCode::BAD_REQUEST, error))?;
    tracing::info!(?event, "simulator event injected");
    Ok(Json(
        json!({"event": event, "status": simulator.status_json()}),
    ))
}
