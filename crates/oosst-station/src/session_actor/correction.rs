//! The correction of the shot placement and of the zero (FR-CAL-011/014).

use super::Actor;
use crate::history;
use oosst_core::correction::{
    add, subtract, zero_lag, CorrectionPlan, CorrectionScope, CorrectionShot,
};
use oosst_core::session::{Command as EngineCommand, ShotInput, ShotScore};
use oosst_core::AimPosition;
use serde_json::Value;
use std::sync::Arc;

const NO_LAG: AimPosition = AimPosition {
    x_mm: 0.0,
    y_mm: 0.0,
};

impl Actor {
    /// Refuses a correction of `shot_number` when another shot is the last
    /// one that counts (FR-CAL-011): a new shot came, or a shot was excluded
    /// or deleted, after the user started the correction.
    pub(crate) fn expect_last_shot(&self, shot_number: Option<usize>) -> Result<(), String> {
        let last = self
            .snapshot
            .shots
            .iter()
            .rfind(|shot| shot.counts_in_statistics())
            .map(|shot| shot.number);
        match (shot_number, last) {
            (Some(expected), Some(last)) if expected != last => {
                Err("Another shot is the last shot now. Start the correction again.".to_owned())
            }
            _ => Ok(()),
        }
    }

    /// Moves the last shot to the clicked position and applies the zero
    /// change Δ to the shots and samples in `scope` and to all future
    /// simulated aims (FR-CAL-011, FR-CAL-014, docs/10 §6.6–6.7).
    /// `zero_old` is Z of a camera session, which is in the camera
    /// calibration; `None` uses Z of the session.
    pub(crate) fn correct_last_shot(
        &mut self,
        zero_old: Option<oosst_core::AimPosition>,
        x_mm: f64,
        y_mm: f64,
        scope: oosst_core::correction::CorrectionScope,
    ) -> Result<oosst_core::correction::CorrectionPlan, String> {
        use oosst_core::correction::plan_last_shot_correction;
        if self.snapshot.session_id.is_none() {
            return Err("No session is active".to_owned());
        }
        self.expect_no_zeroing()?;
        self.refresh_clock();
        let target = self
            .target
            .as_ref()
            .ok_or_else(|| "No target is selected".to_owned())?;
        // Each target has its own zero (docs/12 §3.4): a shot on the former
        // target does not give the zero of the target in use.
        let shots = &self.snapshot.shots;
        let last = shots.iter().rfind(|shot| shot.counts_in_statistics());
        if last.is_some_and(|shot| shot.target_id != self.snapshot.target_id) {
            return Err("No shot on this target to correct".to_owned());
        }
        // Deleted shots are not corrected (they keep their recorded place).
        let shots: Vec<_> = self
            .snapshot
            .shots
            .iter()
            .filter(|shot| shot.counts_in_statistics())
            .map(|shot| shot.correction_shot())
            .collect();
        let zero_now = zero_old.unwrap_or(oosst_core::AimPosition {
            x_mm: self.snapshot.zero_x_mm,
            y_mm: self.snapshot.zero_y_mm,
        });
        // The click is for the zero of the last shot, not for a later zero.
        let lag = shots.last().map_or(NO_LAG, |shot| self.zero_lag(shot));
        let plan = plan_last_shot_correction(
            target,
            subtract(zero_now, lag),
            &shots,
            oosst_core::AimPosition { x_mm, y_mm },
            scope,
        )
        .map_err(|error| match error {
            oosst_core::correction::CorrectionError::NoShot => "No shot to correct".to_owned(),
            other => format!("Invalid correction: {other:?}"),
        })?;
        self.apply_with_lag(&plan, lag)?;
        Ok(plan)
    }

    /// The zero changes of this session that `shot` does not have
    /// (FR-CAL-010, FR-CAL-011, docs/10 §6.6).
    pub(super) fn zero_lag(&self, shot: &CorrectionShot) -> AimPosition {
        let applied: Vec<_> = self
            .snapshot
            .corrections
            .iter()
            .map(super::view::CorrectionRecord::applied)
            .collect();
        let shots = &self.snapshot.shots;
        zero_lag(shot.t_us, shot.number, &applied, |number| {
            let found = shots.iter().find(|shot| shot.number == number);
            found.map(|shot| shot.t_us)
        })
    }

    /// Applies a plan that starts from `Z_now − lag`. The shots in its scope
    /// move by Δ of the plan. The later samples move by Δ − lag: they already
    /// have the zero changes of `lag`. A second change from now does this.
    pub(super) fn apply_with_lag(
        &mut self,
        plan: &CorrectionPlan,
        lag: AimPosition,
    ) -> Result<(), String> {
        self.apply_correction_plan(plan)?;
        if lag == NO_LAG {
            return Ok(());
        }
        let zero = AimPosition {
            x_mm: plan.zero_x_mm,
            y_mm: plan.zero_y_mm,
        };
        self.change_zero(add(zero, lag), zero, CorrectionScope::FromNow)
            .map(|_| ())
    }

    /// Plans and applies a manual zero change (FR-CAL-012) with a
    /// calibration scope (FR-CAL-014). The core plans it
    /// (`plan_zero_change`); the actor applies it through the same path as
    /// a last-shot correction.
    pub(crate) fn change_zero(
        &mut self,
        zero_old: AimPosition,
        zero_new: AimPosition,
        scope: CorrectionScope,
    ) -> Result<CorrectionPlan, String> {
        let plan = self.plan_zero(zero_old, zero_new, scope)?;
        self.apply_correction_plan(&plan)?;
        Ok(plan)
    }

    /// Plans a zero change and changes nothing.
    pub(super) fn plan_zero(
        &mut self,
        zero_old: AimPosition,
        zero_new: AimPosition,
        scope: CorrectionScope,
    ) -> Result<CorrectionPlan, String> {
        use oosst_core::correction::plan_zero_change;
        if self.snapshot.session_id.is_none() {
            return Err("No session is active".to_owned());
        }
        self.expect_no_zeroing()?;
        self.refresh_clock();
        let target = self
            .target
            .as_ref()
            .ok_or_else(|| "No target is selected".to_owned())?;
        let shots: Vec<_> = self
            .snapshot
            .shots
            .iter()
            .filter(|shot| shot.counts_in_statistics())
            .map(|shot| shot.correction_shot())
            .collect();
        plan_zero_change(
            target,
            zero_old,
            zero_new,
            &shots,
            scope,
            self.next_shot_series(),
            self.clock_us,
        )
        .map_err(|error| format!("Invalid zero change: {error:?}"))
    }

    /// Moves the samples in memory from `from_us` (all when `None`) by Δ.
    fn move_samples(&mut self, dx_mm: f64, dy_mm: f64, from_us: Option<i64>) {
        let moves = |t_us: i64| from_us.is_none_or(|from| t_us >= from);
        self.trace_gate.translate_from(dx_mm, dy_mm, from_us);
        for recorded in self.recorded_points.iter_mut().chain(&mut self.run_points) {
            if moves(recorded.point.t_us) {
                recorded.point.x_mm += dx_mm;
                recorded.point.y_mm += dy_mm;
            }
        }
        for frame in &mut self.recorded_frames {
            if moves(frame.t_us) {
                if let Some((x, y)) = &mut frame.aim_mm {
                    *x += dx_mm;
                    *y += dy_mm;
                }
            }
        }
        // The moved samples change the patch inputs of all shots.
        self.patch_keys.clear();
        for kept in self.shot_points.values_mut() {
            let kept = Arc::make_mut(kept);
            let shot_us = kept.shot_us;
            for point in kept
                .points
                .iter_mut()
                .filter(|p| moves(shot_us + i64::from(p.dt_us)))
            {
                point.x_mm += dx_mm;
                point.y_mm += dy_mm;
            }
        }
    }

    /// Takes back the corrections that a failed write did not store: the
    /// samples in memory move back, and no later write moves the stored
    /// samples (NFR-REL-001, FR-CAL-014). The rollback of the snapshot
    /// takes back the shots, the scores and the zero.
    pub(super) fn take_back_shifts(&mut self) {
        for shift in std::mem::take(&mut self.pending_shifts).into_iter().rev() {
            self.move_samples(-shift.dx_mm, -shift.dy_mm, shift.from_us);
            // A camera sample after the correction still has the old zero:
            // the station stores the new zero after the commit.
            if let Some(applied_us) = shift.applied_us {
                if self.snapshot.input_mode == "camera" {
                    self.move_samples(shift.dx_mm, shift.dy_mm, Some(applied_us + 1));
                }
            }
        }
    }

    /// The one application path of a planned zero change (last-shot
    /// correction or manual zero change): shots in scope move by Δ and are
    /// re-scored, samples in scope move, the zero and the audit entry are
    /// stored, and a `correction` event goes to the clients.
    fn apply_correction_plan(
        &mut self,
        plan: &oosst_core::correction::CorrectionPlan,
    ) -> Result<(), String> {
        use oosst_core::correction::rescore;
        let mut moved = Vec::new();
        for shot in self
            .snapshot
            .shots
            .iter()
            .filter(|shot| shot.moved_by(plan))
        {
            let position = plan.apply(oosst_core::AimPosition {
                x_mm: shot.x_mm,
                y_mm: shot.y_mm,
            });
            let target = self
                .face_of(shot)
                .ok_or_else(|| "No target is selected".to_owned())?;
            let score = rescore(target, position)
                .map_err(|error| format!("Could not score corrected shot: {error:?}"))?;
            moved.push((shot.id, position, score));
        }
        // Refused before the first change: a moved shot without its new score
        // in the engine would not agree with the totals (FR-CAL-011).
        if !moved.is_empty() {
            if let Some(engine) = &self.engine {
                engine
                    .check_shot_edit()
                    .map_err(|error| error.to_string())?;
            }
        }
        // The moved shots get their metrics from the stored samples after
        // the next full write (`live-metrics-consistency` D1).
        for (id, _, _) in &moved {
            self.metrics_stale.insert(*id);
        }
        // A refused rescore sends no `shot.updated`; the station sends it
        // for the moved shot (FR-NET-010, design D3).
        let mut unsent = Vec::new();
        for (id, position, score) in moved {
            if let Some(shot) = self
                .snapshot
                .shots
                .iter_mut()
                .map(Arc::make_mut)
                .find(|shot| shot.id == id)
            {
                shot.x_mm = position.x_mm;
                shot.y_mm = position.y_mm;
                shot.score_int = score.score_int;
                shot.score_tenths = score.score_tenths;
                shot.inner_ten = score.inner_ten;
            }
            // Rescoring is an engine input: totals come from the core.
            let rescore = EngineCommand::Rescore {
                shot_id: oosst_core::session::ShotId(id),
                input: ShotInput {
                    score: Some(ShotScore::from(&score)),
                    position_mm: Some([position.x_mm, position.y_mm]),
                },
            };
            // An accepted rescore sends `shot.updated` for the shot with
            // its new place and score (`on_shot_updated`).
            if let Err(error) = self.apply_command(rescore) {
                tracing::warn!(id, %error, "rescore after correction refused");
                unsent.push(id);
            }
        }
        let t_us = self.clock_us;
        for id in unsent {
            if let Some(index) = self.snapshot.shots.iter().position(|shot| shot.id == id) {
                self.emit_shot_record("shot.updated", t_us, index);
            }
        }
        self.move_samples(plan.dx_mm, plan.dy_mm, plan.from_us);
        self.snapshot.move_sound_events(plan);
        self.pending_shifts.push(history::SampleShift {
            from_us: plan.from_us,
            dx_mm: plan.dx_mm,
            dy_mm: plan.dy_mm,
            applied_us: Some(self.clock_us),
        });
        // A version event of this session that follows the correction
        // comes after it, so the writer does not copy that version.
        if let Some(last_us) = self.calibration_event_us.as_mut() {
            *last_us = (*last_us).max(self.clock_us);
        }
        if self.snapshot.input_mode != "camera" {
            self.snapshot.zero_x_mm = plan.zero_x_mm;
            self.snapshot.zero_y_mm = plan.zero_y_mm;
        }
        self.snapshot
            .corrections
            .push(super::view::CorrectionRecord {
                shot_number: plan.shot_number,
                scope: plan.scope,
                dx_mm: plan.dx_mm,
                dy_mm: plan.dy_mm,
                from_us: plan.from_us,
                first_shot: plan.first_shot,
                applied_us: self.clock_us,
                applied_unix_ms: super::view::unix_ms(),
            });
        let t_us = self.clock_us;
        self.emit(
            "correction",
            "shot",
            t_us,
            serde_json::to_value(*plan).unwrap_or(Value::Null),
        );
        self.mark_changed();
        self.want_metrics_patch();
        Ok(())
    }
}
