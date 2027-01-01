//! The metrics of a shot (FR-MET-001/002) and the
//! follow-through of a shot (FR-SHOT-006), from the samples of the live trace.

use super::shots::PATCH_MARGIN_US;
use super::Actor;
use oosst_core::analysis::AnalysisShot;
use oosst_core::audio::FireMode;
use oosst_core::metrics::{shot_centers, shot_metrics, CenterShot, MetricParams, ShotCenters};
use oosst_core::trace::{KeptSamples, TracePoint};
use serde_json::Value;
use std::sync::Arc;

impl Actor {
    /// The 10a0 centre and the group MPI of shot `id` (FR-MET-002, docs/11
    /// §2.2), from the core. A shot that is not in the snapshot yet gets
    /// provisional centres in the match/practice group of the last series;
    /// `patch_mpi_metrics` corrects them when the engine has set its kind.
    fn centers_for(&self, id: u32, x_mm: f64, y_mm: f64) -> ShotCenters {
        let mut shots = super::view::center_shots(&self.snapshot.shots);
        let index = match self.snapshot.shots.iter().position(|shot| shot.id == id) {
            Some(index) => index,
            None => {
                shots.push(CenterShot {
                    x_mm,
                    y_mm,
                    kind: oosst_core::session::ShotKind::Practice,
                    series: shots.last().map_or(0, |last| last.series),
                    valid: true,
                });
                shots.len() - 1
            }
        };
        let params = self.metric_params();
        shot_centers(&shots, params.ten_a_center)[index]
    }

    /// The metric parameters of the session (FR-MET-002): the settings at
    /// its creation, as History and the recompute job use them.
    pub(super) fn metric_params(&self) -> MetricParams {
        match &self.snapshot.metric_settings {
            Some(settings) => settings.params(),
            None => MetricParams::from_settings(&self.settings.metrics, &self.settings.trace),
        }
    }

    /// `trace.post_shot_ms` of the session, µs (FR-TRK-004).
    pub(super) fn post_shot_us(&self) -> i64 {
        let settings = self.snapshot.metric_settings.as_ref();
        settings.map_or_else(oosst_core::trace::post_shot_us, |s| s.post_shot_us())
    }

    /// Gives a test session `settings`, as if it had them at its creation.
    #[cfg(test)]
    pub(super) fn set_session_settings(&mut self, settings: oosst_core::settings::Settings) {
        let metric_settings = oosst_core::metrics::MetricSettings::from_settings(&settings);
        self.snapshot.metric_settings = Some(metric_settings);
        self.settings = Arc::new(settings);
    }

    /// Core shot metrics from all samples of the live trace.
    pub(super) fn compute_metrics(
        &self,
        id: u32,
        t_us: i64,
        (x_mm, y_mm): (f64, f64),
        score: &oosst_core::Score,
        previous_us: Option<i64>,
        fire_mode: Option<FireMode>,
    ) -> Option<Value> {
        let points = self.trace_gate.points();
        self.metrics_for(
            id,
            &points,
            t_us,
            x_mm,
            y_mm,
            score.score_int,
            score.score_tenths,
            score.inner_ten,
            previous_us,
            fire_mode,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn metrics_for(
        &self,
        id: u32,
        points: &[TracePoint],
        t_us: i64,
        x_mm: f64,
        y_mm: f64,
        score_int: u8,
        score_tenths: u16,
        inner_ten: bool,
        previous_us: Option<i64>,
        fire_mode: Option<FireMode>,
    ) -> Option<Value> {
        let centers = self.centers_for(id, x_mm, y_mm);
        self.metrics_with_centers(
            points,
            t_us,
            AnalysisShot {
                x_mm,
                y_mm,
                score_int,
                score_tenths,
                inner_ten,
                counted_int: None,
                counted_tenths: None,
            },
            previous_us,
            centers,
            fire_mode,
        )
    }

    /// Core shot metrics with centres that the caller computed.
    fn metrics_with_centers(
        &self,
        points: &[TracePoint],
        t_us: i64,
        shot: AnalysisShot,
        previous_us: Option<i64>,
        centers: ShotCenters,
        fire_mode: Option<FireMode>,
    ) -> Option<Value> {
        let target = self.face_at(t_us)?;
        let metrics = shot_metrics(
            points,
            target,
            &shot,
            t_us,
            previous_us,
            centers,
            &self.metric_params().for_fire_mode(fire_mode),
        );
        serde_json::to_value(metrics).ok()
    }

    /// `shot.updated` after the post-shot window (FR-SHOT-006, FR-TRK-004):
    /// the follow-through is recorded and its metrics are added.
    pub(crate) fn complete_followthrough(&mut self) {
        self.complete_followthrough_of(false);
    }

    /// Completes every open follow-through with the samples that it has.
    /// Tracking stops when the session ends, so no sample can arrive later,
    /// and the stored ended session does not change after the end.
    pub(crate) fn complete_followthrough_at_end(&mut self) {
        self.complete_followthrough_of(true);
    }

    fn complete_followthrough_of(&mut self, all: bool) {
        let window = self.post_shot_us();
        let due: Vec<usize> = self
            .snapshot
            .shots
            .iter()
            .enumerate()
            .filter(|(_, shot)| !shot.followthrough_complete)
            .filter(|(_, shot)| {
                all || self.last_aim_us >= shot.t_us + window
                    || self.clock_us >= shot.t_us + window + 1_000_000
            })
            .map(|(index, _)| index)
            .collect();
        for index in due {
            let shot = self.snapshot.shots[index].clone();
            let points = self.run_samples(shot.episode_start_us, shot.t_us + window);
            self.observe_drift(&shot, &points);
            let previous_us = self.previous_shot_us(shot.t_us);
            let metrics = if points.iter().any(|p| p.t_us <= shot.t_us) {
                self.metrics_for(
                    shot.id,
                    &points,
                    shot.t_us,
                    shot.x_mm,
                    shot.y_mm,
                    shot.score_int,
                    shot.score_tenths,
                    shot.inner_ten,
                    previous_us,
                    self.snapshot.shot_fire_mode(&shot),
                )
            } else {
                shot.metrics.clone()
            };
            // `patch_mpi_metrics` reads only W[-C, 0] (`center_metrics`).
            let from_us =
                shot.t_us - i64::from(self.metric_params().control_ms) * 1000 - PATCH_MARGIN_US;
            // Compact samples in a new allocation of the exact size: an
            // in-place `collect` keeps the allocation of the whole episode
            // for each shot, and a 2 h session then grows by tens of MB
            // (NFR-REL-002, `shot-work-flat` D7).
            let kept = KeptSamples::keep(&points, from_us, shot.t_us);
            self.shot_points.insert(shot.id, Arc::new(kept));
            self.forget_patch_key(shot.id);
            let view = Arc::make_mut(&mut self.snapshot.shots[index]);
            view.followthrough_complete = true;
            view.metrics = metrics;
            self.emit_shot_record("shot.updated", shot.t_us, index);
            self.mark_changed();
        }
    }
}
