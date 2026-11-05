//! `POST /api/v1/session/zero`: manual zero nudge and numeric zero entry
//! (FR-CAL-012, FR-LIVE-007) with a calibration scope (FR-CAL-014).
//!
//! The zero change is planned by the core (`oosst_core::correction::
//! plan_zero_change`) and applied by the session actor through the same
//! translation + re-scoring path as a last-shot correction
//! (`POST /api/v1/session/correct-shot`), so a nudge is a correction whose
//! Δ comes from the nudge arrow instead of a click. Camera sessions keep Z
//! in the camera calibration of the selected device and target; simulator
//! sessions keep it in the session (docs/10 §6.6–6.7).

use crate::{
    camera, history, Actor, AppState, Command, CorrectionRecord, ServerEvent, SERIES_SIZE,
};
use axum::{extract::State, http::StatusCode, Json};
use oosst_core::{
    correction::{
        plan_zero_change, rescore, zero_after_change, CorrectionPlan, CorrectionScope,
        CorrectionShot, ZeroChange,
    },
    AimPosition,
};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::oneshot;

#[derive(Deserialize)]
pub struct ZeroRequest {
    pub change: ZeroChange,
    /// `from_now` (default `calibration.default_scope`), `series` or
    /// `session`. `from_shot` is treated as `from_now`.
    #[serde(default)]
    pub scope: Option<CorrectionScope>,
}

fn default_scope(state: &AppState) -> CorrectionScope {
    use oosst_core::settings::CalibrationScope;
    match state.app_settings.current().calibration.default_scope {
        CalibrationScope::FromNow => CorrectionScope::FromNow,
        CalibrationScope::Series => CorrectionScope::Series,
        CalibrationScope::Session => CorrectionScope::Session,
    }
}

/// Applies a manual zero change to the running session.
pub async fn change_zero(
    State(state): State<AppState>,
    Json(request): Json<ZeroRequest>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let unavailable = || {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            "Station is unavailable".to_owned(),
        )
    };
    let scope = request.scope.unwrap_or_else(|| default_scope(&state));
    let current = crate::session(State(state.clone()))
        .await
        .map_err(|status| (status, "Could not read session".to_owned()))?
        .0;
    if current.session_id.is_none() {
        return Err((StatusCode::CONFLICT, "No session is active".to_owned()));
    }
    // Z of a camera session lives in the camera calibration.
    let settings = state.camera_settings.snapshot();
    let camera = if current.input_mode == "camera" {
        let device = settings
            .selected_device_id
            .clone()
            .ok_or_else(|| (StatusCode::CONFLICT, "No camera is selected".to_owned()))?;
        let calibration = settings
            .calibrations
            .get(&format!("{device}|{}", current.target_id))
            .ok_or_else(|| {
                (
                    StatusCode::CONFLICT,
                    "The camera has no calibration for this target".to_owned(),
                )
            })?;
        Some((device, calibration.zero_x_mm, calibration.zero_y_mm))
    } else {
        None
    };
    let zero_old = camera.as_ref().map_or(
        AimPosition {
            x_mm: current.zero_x_mm,
            y_mm: current.zero_y_mm,
        },
        |(_, x_mm, y_mm)| AimPosition {
            x_mm: *x_mm,
            y_mm: *y_mm,
        },
    );
    let zero_new = zero_after_change(zero_old, request.change).map_err(|error| {
        (
            StatusCode::BAD_REQUEST,
            format!("Invalid zero change: {error:?}"),
        )
    })?;
    let (reply, result) = oneshot::channel();
    state
        .commands
        .send(Command::ChangeZero {
            zero_old,
            zero_new,
            scope,
            reply,
        })
        .await
        .map_err(|_| unavailable())?;
    let plan = result
        .await
        .map_err(|_| unavailable())?
        .map_err(|message| (StatusCode::CONFLICT, message))?;
    let mut camera_zero = Value::Null;
    if let Some((device, _, _)) = camera {
        let updated = camera::set_zero(
            &device,
            &current.target_id,
            plan.zero_x_mm,
            plan.zero_y_mm,
            &state.camera_settings,
        )
        .map_err(|error| (StatusCode::CONFLICT, error))?;
        camera_zero = json!({"zero_x_mm": updated.zero_x_mm, "zero_y_mm": updated.zero_y_mm});
    }
    let session = crate::session(State(state.clone()))
        .await
        .map_err(|status| (status, "Could not read session".to_owned()))?
        .0;
    Ok(Json(
        json!({"correction": plan, "camera_zero": camera_zero, "session": session}),
    ))
}

impl Actor {
    /// Plans and applies a zero change in the actor (A5): shots in scope
    /// move by Δ and are re-scored, stored and buffered samples in scope
    /// move, future simulated aims use the new zero, and the change is
    /// audited and broadcast as a `correction` event.
    pub(crate) fn change_zero(
        &mut self,
        zero_old: AimPosition,
        zero_new: AimPosition,
        scope: CorrectionScope,
    ) -> Result<CorrectionPlan, String> {
        if self.snapshot.session_id.is_none() {
            return Err("No session is active".to_owned());
        }
        self.refresh_elapsed();
        let target = self
            .target
            .as_ref()
            .ok_or_else(|| "No target is selected".to_owned())?;
        let shots: Vec<_> = self
            .snapshot
            .shots
            .iter()
            .map(|shot| CorrectionShot {
                number: shot.number,
                episode_start_us: shot.episode_start_us,
                x_mm: shot.x_mm,
                y_mm: shot.y_mm,
            })
            .collect();
        let plan = plan_zero_change(
            target,
            zero_old,
            zero_new,
            &shots,
            scope,
            SERIES_SIZE,
            self.snapshot.elapsed_us,
        )
        .map_err(|error| format!("Invalid zero change: {error:?}"))?;
        self.apply_correction_plan(&plan)?;
        Ok(plan)
    }

    /// The shared application path of a planned zero change.
    pub(crate) fn apply_correction_plan(&mut self, plan: &CorrectionPlan) -> Result<(), String> {
        let target = self
            .target
            .as_ref()
            .ok_or_else(|| "No target is selected".to_owned())?;
        let mut moved = Vec::new();
        for shot in self
            .snapshot
            .shots
            .iter()
            .filter(|shot| plan.moves_shot(shot.number))
        {
            let position = plan.apply(AimPosition {
                x_mm: shot.x_mm,
                y_mm: shot.y_mm,
            });
            let score = rescore(target, position)
                .map_err(|error| format!("Could not score corrected shot: {error:?}"))?;
            moved.push((shot.number, position, score));
        }
        for (number, position, score) in moved {
            if let Some(shot) = self
                .snapshot
                .shots
                .iter_mut()
                .find(|shot| shot.number == number)
            {
                shot.x_mm = position.x_mm;
                shot.y_mm = position.y_mm;
                shot.score_int = score.score_int;
                shot.score_tenths = score.score_tenths;
                shot.inner_ten = score.inner_ten;
            }
        }
        self.trace_gate
            .translate_from(plan.dx_mm, plan.dy_mm, plan.from_us);
        for recorded in &mut self.recorded_points {
            if plan.moves_sample(recorded.point.t_us) {
                recorded.point.x_mm += plan.dx_mm;
                recorded.point.y_mm += plan.dy_mm;
            }
        }
        self.pending_shifts.push(history::SampleShift {
            from_us: plan.from_us,
            dx_mm: plan.dx_mm,
            dy_mm: plan.dy_mm,
        });
        if self.snapshot.input_mode != "camera" {
            self.snapshot.zero_x_mm = plan.zero_x_mm;
            self.snapshot.zero_y_mm = plan.zero_y_mm;
        }
        self.snapshot.corrections.push(CorrectionRecord {
            shot_number: plan.shot_number,
            scope: plan.scope,
            dx_mm: plan.dx_mm,
            dy_mm: plan.dy_mm,
            from_us: plan.from_us,
            first_shot: plan.first_shot,
            applied_us: self.snapshot.elapsed_us,
            applied_unix_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_millis()),
        });
        self.shot_seq += 1;
        let _ = self.events.send(ServerEvent {
            kind: "correction",
            ch: "shot",
            seq: self.shot_seq,
            t_us: self.snapshot.elapsed_us,
            data: serde_json::to_value(plan).unwrap_or(Value::Null),
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{default_target, ShotView};
    use oosst_core::correction::NudgeArrow;
    use tokio::sync::broadcast;

    #[test]
    fn fr_cal_012_nudge_moves_future_simulated_aim_and_keeps_recorded_shots() {
        let (events, mut received) = broadcast::channel(64);
        let mut actor = Actor::new(events);
        actor
            .new_session("nudge".into(), default_target(), "simulator".into())
            .expect("session");
        actor.snapshot.shots = vec![ShotView {
            episode_start_us: 0,
            t_us: 4_000_000,
            timing_approx: false,
            number: 1,
            x_mm: 3.0,
            y_mm: -1.0,
            score_int: 10,
            score_tenths: 105,
            inner_ten: true,
            pos_approx: false,
        }];
        let zero_old = AimPosition {
            x_mm: actor.snapshot.zero_x_mm,
            y_mm: actor.snapshot.zero_y_mm,
        };
        let nudge = ZeroChange::Nudge {
            direction: NudgeArrow::Up,
            step_mm: 0.5,
        };
        let zero_new = zero_after_change(zero_old, nudge).expect("nudge");
        let plan = actor
            .change_zero(zero_old, zero_new, CorrectionScope::FromNow)
            .expect("plan");
        assert_eq!((plan.dx_mm, plan.dy_mm), (0.0, 0.5));
        assert_eq!(plan.scope, CorrectionScope::FromNow);
        assert_eq!(actor.snapshot.zero_y_mm, zero_old.y_mm + 0.5);
        // From now: the recorded shot keeps its place.
        assert_eq!(actor.snapshot.shots[0].y_mm, -1.0);
        assert_eq!(actor.snapshot.corrections.len(), 1);
        let mut kinds = Vec::new();
        while let Ok(event) = received.try_recv() {
            kinds.push(event.kind);
        }
        assert!(kinds.contains(&"correction"));
        // Later simulated aims use the new zero.
        let motion = oosst_core::simulator_aim(actor.target.as_ref().expect("target"), 30_000_000);
        let aim = actor.publish_simulator_aim_at(30_000_000).expect("aim");
        assert_eq!(aim.y_mm, motion.y_mm + zero_new.y_mm);
        // Whole session: the shot moves by Δ and is re-scored.
        let right = AimPosition {
            x_mm: zero_new.x_mm - 3.0,
            y_mm: zero_new.y_mm + 0.5,
        };
        actor
            .change_zero(zero_new, right, CorrectionScope::Session)
            .expect("session");
        let shot = &actor.snapshot.shots[0];
        assert_eq!((shot.x_mm, shot.y_mm), (0.0, -0.5));
        assert_eq!(shot.score_tenths, 109);
        assert_eq!(actor.snapshot.corrections.len(), 2);
    }
}
