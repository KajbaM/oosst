//! Per-shot metrics (FR-MET-001, docs/11 §2), built from the analyzer
//! registry (FR-EXT-003, docs/18 §5) and described by the metric registry
//! (FR-MET-009). Also the timeline, shift curve and timing analysis.

mod analyzers;
pub mod angles;
mod centers;
mod hold;
mod presets;
mod registry;
mod release;
mod scope;
mod stats;
mod window;

pub use analyzers::{
    run_analyzers, run_center_analyzers, AnalysisWindow, FollowThrough, Hold, HoldZone, Position,
    ShotAnalyzer, ShotContext, Speed, Timing, ANALYZERS, CENTER_ANALYZERS,
};
pub use centers::{kind_center, shot_centers, CenterShot, ShotCenters};
pub use presets::{metric_presets, MetricPreset, DEFAULT_PRESET, PRESET_SETS, SHOT_TABLE_COLUMNS};
pub use registry::{
    analyzer_ids, default_visible_keys, definition, definitions, is_follow_through,
    MetricDefinition, MetricValue, MetricValues, ShotMetrics, DEFINITIONS, FLAGS, RECOIL,
};
pub use release::Release;
pub use scope::{
    mean_shift, probability, scope_curves, MeanShift, Probability, ScopeCurves, ScopeTrace,
    ScoreShare,
};
pub use stats::{bucket_means, correlation, histogram, BucketMean, Correlation, HistogramBin};

use crate::settings::{self, MetricsSettings, Settings};
use crate::stream::StreamKind;
use crate::{
    analysis::AnalysisShot, interpolate_aim, score_shot, trace::TracePoint, AimPosition, Target,
};
use serde::{Deserialize, Serialize};
pub(crate) use window::max_gap;
use window::Samples;

/// Metric window parameters, derived from the settings schema so no window
/// length is restated here (A3). Implements FR-MET-002 (docs/11 §2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetricParams {
    /// Control interval C before the shot (`metrics.control_time_ms`).
    pub control_ms: u32,
    /// S2 window (`metrics.s2_window_ms`).
    pub s2_window_ms: u32,
    /// Centred moving-average width for path/speed (`metrics.speed_smoothing_ms`).
    pub speed_smoothing_ms: u32,
    /// Invisible time that ends an aiming episode (`trace.trace_gap_ms`); used
    /// to find where aiming time T starts.
    pub episode_gap_ms: u32,
    /// Follow-through window W[0, +followthrough_ms] for ft_speed and
    /// ft_return (`metrics.followthrough_ms`, docs/11 §2.5).
    pub followthrough_ms: u32,
    /// Weights of the experimental `release_quality`
    /// (`metrics.release_quality_weights`, docs/11 §3.2).
    pub release_weights: settings::ReleaseQualityWeights,
    /// Compute the extended metrics of docs/11 §3 (FR-MET-003). The live
    /// trace metrics turn this off: the live view shows none of them, and
    /// they double the time per call.
    pub extended: bool,
    /// Aiming-zone start of T (`metrics.aiming_zone`, docs/11 §2.1).
    pub aiming_zone: settings::AimingZone,
    /// 10a0 centre (`metrics.ten_a_center`, docs/11 §2.2).
    pub ten_a_center: settings::TenACenter,
    /// DA definition (`metrics.da_mode`, docs/11 §2.3).
    pub da_mode: settings::DaMode,
    /// The shot is live fire with recoil (`cartridge`, docs/11 §2.5). The
    /// row gets the flag `recoil`, and the averages leave out its
    /// follow-through values. It is a property of the shot, not a setting.
    pub recoil: bool,
}

impl MetricParams {
    pub fn from_settings(metrics: &MetricsSettings, trace: &settings::TraceSettings) -> Self {
        Self {
            control_ms: metrics.control_time_ms,
            s2_window_ms: metrics.s2_window_ms,
            speed_smoothing_ms: metrics.speed_smoothing_ms,
            episode_gap_ms: trace.trace_gap_ms,
            followthrough_ms: metrics.followthrough_ms,
            release_weights: metrics.release_quality_weights,
            extended: true,
            aiming_zone: metrics.aiming_zone,
            ten_a_center: metrics.ten_a_center,
            da_mode: metrics.da_mode,
            recoil: false,
        }
    }

    /// The parameters of a settings document (`oosst.settings.v2`) or of
    /// a [`MetricSettings`] document. A client uses it for the live trace
    /// metrics (FR-MET-002). A missing key has its schema default.
    pub fn from_settings_json(json: &str) -> Result<Self, String> {
        MetricSettings::from_json(json).map(|settings| settings.params())
    }

    /// Returns these parameters for a shot with `fire_mode`: only a
    /// `cartridge` shot has recoil (docs/11 §2.5). A shot without a fire
    /// mode has no flag.
    pub fn for_fire_mode(self, fire_mode: Option<crate::audio::FireMode>) -> Self {
        Self {
            recoil: fire_mode == Some(crate::audio::FireMode::Cartridge),
            ..self
        }
    }

    /// Returns these parameters with another control window, validated
    /// against `metrics.control_time_ms` in the schema.
    pub fn with_control_ms(self, control_ms: u32) -> Result<Self, String> {
        Settings::validate_leaf("metrics.control_time_ms", &serde_json::json!(control_ms))
            .map_err(|e| e.to_string())?;
        Ok(Self { control_ms, ..self })
    }
}

/// The settings that the metrics of a session use: a part of the settings
/// document, with the same names. The session keeps the values of its
/// creation (docs/appendix A, scope Session), and the `state` message gives
/// them to the clients (docs/17 §3.4).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MetricSettings {
    pub metrics: MetricsSettings,
    pub trace: MetricTraceSettings,
}

/// The `trace` keys of [`MetricSettings`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MetricTraceSettings {
    pub trace_gap_ms: u32,
    /// The length of the trace after a shot (FR-TRK-004).
    pub post_shot_ms: u32,
}

impl Default for MetricTraceSettings {
    fn default() -> Self {
        let trace = settings::TraceSettings::default();
        Self {
            trace_gap_ms: trace.trace_gap_ms,
            post_shot_ms: trace.post_shot_ms,
        }
    }
}

impl MetricSettings {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            metrics: settings.metrics.clone(),
            trace: MetricTraceSettings {
                trace_gap_ms: settings.trace.trace_gap_ms,
                post_shot_ms: settings.trace.post_shot_ms,
            },
        }
    }

    /// Reads a settings document or a `MetricSettings` document. A missing
    /// key has its schema default.
    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    /// `trace.post_shot_ms` in µs.
    pub fn post_shot_us(&self) -> i64 {
        i64::from(self.trace.post_shot_ms) * 1000
    }

    pub fn params(&self) -> MetricParams {
        MetricParams::from_settings(
            &self.metrics,
            &settings::TraceSettings {
                trace_gap_ms: self.trace.trace_gap_ms,
                ..settings::TraceSettings::default()
            },
        )
    }
}

impl Default for MetricParams {
    fn default() -> Self {
        let defaults = Settings::default();
        Self::from_settings(&defaults.metrics, &defaults.trace)
    }
}

/// The hold metrics of a stored non-shot episode (FR-MET-008, docs/11
/// §3.4): over its last C ms, over its steadiest C ms and over its whole
/// duration.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EpisodeMetrics {
    pub duration_s: f64,
    /// C in ms.
    pub control_ms: u32,
    pub last: MetricValues,
    /// The C ms with the smallest hold radius. The last C ms often have the
    /// movement of the gun off the target. `None` when no C ms have samples.
    pub steadiest: Option<MetricValues>,
    pub whole: MetricValues,
}

/// Computes [`EpisodeMetrics`] for the episode [start_us, end_us]. C is
/// `params.control_ms`. The whole-duration values have no length limit.
pub fn episode_metrics(
    points: &[TracePoint],
    target: &Target,
    start_us: i64,
    end_us: i64,
    params: &MetricParams,
) -> EpisodeMetrics {
    let samples = Samples::new(points);
    let part = |from: i64, to: i64| {
        let mut out = MetricValues::default();
        hold::window_hold(&samples, target, from.max(start_us), to, &mut out);
        out.sort_by_registry();
        out
    };
    let length_us = i64::from(params.control_ms) * 1000;
    EpisodeMetrics {
        duration_s: (end_us - start_us) as f64 / 1_000_000.0,
        control_ms: params.control_ms,
        last: part(end_us - length_us, end_us),
        steadiest: hold::steadiest_start(&samples, start_us, end_us, length_us)
            .map(|from| part(from, from + length_us)),
        whole: part(start_us, end_us),
    }
}

/// Metrics of a brushed time window (FR-MET-010, docs/13 §6.2), with the
/// docs/11 §1 rules: time weights, coverage and smoothed path length.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct WindowMetrics {
    pub covered_ms: f64,
    pub mean_distance_mm: Option<f64>,
    /// Share of the covered time in the 10.0 zone (%).
    pub p10_pct: Option<f64>,
    pub speed_mm_s: Option<f64>,
    pub length_mm: Option<f64>,
}

/// Computes [`WindowMetrics`] over W[from_us, to_us] (absolute times).
pub fn window_metrics(
    points: &[TracePoint],
    target: &Target,
    from_us: i64,
    to_us: i64,
    smoothing_ms: u32,
) -> WindowMetrics {
    let samples = Samples::new(points);
    let sums = window::window(&samples, target, from_us, to_us, (0.0, 0.0), smoothing_ms);
    let covered = sums.covered;
    let some = |value: f64| (covered > 0).then_some(value);
    WindowMetrics {
        covered_ms: covered as f64 / 1000.0,
        mean_distance_mm: window::weighted_mean_distance(&samples, from_us, to_us, (0.0, 0.0)),
        p10_pct: some(100.0 * sums.p10 as f64 / covered.max(1) as f64),
        speed_mm_s: some(sums.path * 1_000_000.0 / covered.max(1) as f64),
        length_mm: some(sums.path),
    }
}

/// The default control window (`metrics.control_time_ms`).
pub fn default_control_ms() -> u32 {
    MetricsSettings::default().control_time_ms
}

/// The History analysis view preferences (`oosst.v1.view.analysis.preferences`).
/// The History session page shows the session values only in the info
/// panel (FR-PAR-007), so the preferences have no switch for the former
/// group and timing grids. A stored value with these keys still loads.
#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AnalysisPreferences {
    pub control_ms: u32,
    pub visible_metrics: Vec<String>,
    pub visible_graphs: Vec<String>,
    pub show_raw_metrics: bool,
}
impl Default for AnalysisPreferences {
    fn default() -> Self {
        Self {
            control_ms: default_control_ms(),
            visible_metrics: default_visible_keys(),
            visible_graphs: ["score_time", "distance"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            show_raw_metrics: false,
        }
    }
}
impl AnalysisPreferences {
    pub fn validate(&self) -> Result<(), String> {
        MetricParams::default().with_control_ms(self.control_ms)?;
        if self
            .visible_metrics
            .iter()
            .any(|key| !definitions().iter().any(|definition| definition.key == key))
        {
            return Err("Invalid metric selection".into());
        }
        if self.visible_graphs.iter().any(|key| {
            ![
                "score_time",
                "distance",
                "speed",
                "xy",
                "score",
                "shift",
                "intervals",
            ]
            .contains(&key.as_str())
        }) {
            return Err("Invalid graph selection".into());
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub struct TimelinePoint {
    pub t_us: i64,
    pub relative_s: f64,
    pub x_mm: f64,
    pub y_mm: f64,
    pub distance_mm: f64,
    pub speed_mm_s: Option<f64>,
    /// Display-smoothed path speed (`live::DISPLAY_SPEED_HALF_WINDOW_US`),
    /// the same series the live graph and speed colours use.
    pub speed_smooth_mm_s: Option<f64>,
    pub score_tenths: u16,
    pub break_before: bool,
}

#[derive(Serialize)]
pub struct ShiftPoint {
    pub offset_ms: i64,
    pub score_tenths: Option<u16>,
}

pub fn shift_curve(points: &[TracePoint], target: &Target, shot_us: i64) -> Vec<ShiftPoint> {
    shift_curve_of(&Samples::new(points), target, shot_us)
}

fn shift_curve_of(samples: &Samples<'_>, target: &Target, shot_us: i64) -> Vec<ShiftPoint> {
    let (points, gap) = (samples.points, samples.gap);
    (-1000..=100)
        .step_by(10)
        .map(|offset| {
            let at = shot_us + offset * 1000;
            let right = points.partition_point(|point| point.t_us < at);
            let score = if let Some(point) = points.get(right).filter(|point| point.t_us == at) {
                score_shot(
                    target,
                    point.x_mm,
                    point.y_mm,
                    target.default_projectile_diameter_mm,
                )
                .ok()
            } else if right > 0 && right < points.len() {
                let before = points[right - 1];
                let after = points[right];
                let dt = after.t_us - before.t_us;
                if after.break_before || dt <= 0 || dt > gap {
                    None
                } else {
                    interpolate_aim(
                        &AimPosition {
                            x_mm: before.x_mm,
                            y_mm: before.y_mm,
                        },
                        &AimPosition {
                            x_mm: after.x_mm,
                            y_mm: after.y_mm,
                        },
                        (at - before.t_us) as u64,
                        dt as u64,
                    )
                    .ok()
                    .and_then(|aim| {
                        score_shot(
                            target,
                            aim.x_mm,
                            aim.y_mm,
                            target.default_projectile_diameter_mm,
                        )
                        .ok()
                    })
                }
            } else {
                None
            };
            ShiftPoint {
                offset_ms: offset,
                score_tenths: score.map(|score| score.score_tenths),
            }
        })
        .collect()
}

#[derive(Serialize)]
pub struct TimingAnalysis {
    pub duration_s: f64,
    pub average_interval_s: Option<f64>,
    pub interval_sd_s: Option<f64>,
    pub interval_stability_pct: Option<f64>,
    pub intervals_s: Vec<f64>,
}

pub fn timing_analysis(times: &[i64]) -> TimingAnalysis {
    let intervals: Vec<f64> = times
        .windows(2)
        .filter(|pair| pair[1] >= pair[0])
        .map(|pair| (pair[1] - pair[0]) as f64 / 1_000_000.0)
        .collect();
    let average =
        (!intervals.is_empty()).then(|| intervals.iter().sum::<f64>() / intervals.len() as f64);
    let deviation = (intervals.len() > 1).then(|| {
        let mean = average.unwrap_or(0.0);
        libm::sqrt(
            intervals
                .iter()
                .map(|value| (value - mean) * (value - mean))
                .sum::<f64>()
                / (intervals.len() - 1) as f64,
        )
    });
    TimingAnalysis {
        duration_s: times
            .last()
            .zip(times.first())
            .map_or(0.0, |(last, first)| {
                (last - first).max(0) as f64 / 1_000_000.0
            }),
        average_interval_s: average,
        interval_sd_s: deviation,
        interval_stability_pct: average
            .filter(|mean| *mean > 0.0)
            .zip(deviation)
            .map(|(mean, sd)| 100.0 * (1.0 - sd / mean).max(0.0)),
        intervals_s: intervals,
    }
}

/// The time of the previous shot of the shot at `t_us`, for `interval_s`:
/// the latest shot before it that counts in the results (docs/11 §2,
/// Q-MET-5). A deleted, excluded, rejected or calibration shot is not a
/// previous shot. `shots` gives the time and the counting state of each
/// shot of the session, in any order. The live session, the History reads
/// and the recompute job use this one rule (A2, FR-MET-002).
pub fn previous_shot_us(shots: impl IntoIterator<Item = (i64, bool)>, t_us: i64) -> Option<i64> {
    shots
        .into_iter()
        .filter(|&(shot_us, counts)| counts && shot_us < t_us)
        .map(|(shot_us, _)| shot_us)
        .max()
}

/// The metrics of one shot: runs every registered analyzer on the aim
/// trace (FR-MET-001, FR-EXT-003). `center` is the absolute-ten centre for
/// 10a0 (docs/11 §2.2).
pub fn shot_metrics(
    points: &[TracePoint],
    target: &Target,
    shot: &AnalysisShot,
    shot_us: i64,
    previous_us: Option<i64>,
    centers: impl Into<ShotCenters>,
    params: &MetricParams,
) -> ShotMetrics {
    let ctx = ShotContext::new(points, target, shot, shot_us, previous_us, centers, params);
    ShotMetrics {
        control_ms: params.control_ms,
        values: run_analyzers(&ctx, &[StreamKind::Aim]),
    }
}

/// The metrics of one shot that depend on its centres: the analyzers of
/// `CENTER_ANALYZERS` only, with the same values as `shot_metrics`. The
/// live session computes them again for each earlier shot when the MPI
/// moves (`shot.metrics_patch`, docs/17 §3.6). The other analyzers do not
/// run, so the work per shot is small (NFR-REL-002).
pub fn center_metrics(
    points: &[TracePoint],
    target: &Target,
    shot: &AnalysisShot,
    shot_us: i64,
    previous_us: Option<i64>,
    centers: impl Into<ShotCenters>,
    params: &MetricParams,
) -> ShotMetrics {
    let ctx = ShotContext::new(points, target, shot, shot_us, previous_us, centers, params);
    ShotMetrics {
        control_ms: params.control_ms,
        values: analyzers::run_center_analyzers(&ctx),
    }
}

pub fn timeline(points: &[TracePoint], target: &Target, shot_us: i64) -> Vec<TimelinePoint> {
    let gap = max_gap(points);
    let vertices: Vec<_> = points
        .iter()
        .enumerate()
        .map(|(index, point)| crate::live::SpeedVertex {
            x_mm: point.x_mm,
            y_mm: point.y_mm,
            t_us: point.t_us,
            break_before: point.break_before
                || index == 0
                || point.t_us - points[index - 1].t_us > gap,
        })
        .collect();
    let smooth = crate::live::smoothed_speeds(&vertices, crate::live::DISPLAY_SPEED_HALF_WINDOW_US);
    points
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let speed = if index == 0 {
                None
            } else {
                let before = points[index - 1];
                let dt = point.t_us - before.t_us;
                if dt <= 0 || dt > gap || point.break_before {
                    None
                } else {
                    let dx = point.x_mm - before.x_mm;
                    let dy = point.y_mm - before.y_mm;
                    Some(libm::sqrt(dx * dx + dy * dy) * 1_000_000.0 / dt as f64)
                }
            };
            TimelinePoint {
                t_us: point.t_us,
                relative_s: (point.t_us - shot_us) as f64 / 1_000_000.0,
                x_mm: point.x_mm,
                y_mm: point.y_mm,
                distance_mm: libm::sqrt(point.x_mm * point.x_mm + point.y_mm * point.y_mm),
                speed_mm_s: speed,
                speed_smooth_mm_s: smooth[index],
                score_tenths: score_shot(
                    target,
                    point.x_mm,
                    point.y_mm,
                    target.default_projectile_diameter_mm,
                )
                .map_or(0, |score| score.score_tenths),
                break_before: point.break_before || speed.is_none(),
            }
        })
        .collect()
}

#[cfg(test)]
mod props;
#[cfg(test)]
mod registry_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_centers;
#[cfg(test)]
mod tests_previous;
