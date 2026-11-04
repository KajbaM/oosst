use crate::settings::{self, MetricsSettings, Settings};
use crate::{
    analysis::AnalysisShot, interpolate_aim, score_shot, trace::TracePoint, AimPosition, Target,
};
use serde::{Deserialize, Serialize};

/// Metric window parameters, derived from the settings schema so no window
/// length is restated here (A3). Implements FR-MET-002 (docs/11 §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
}

impl MetricParams {
    pub fn from_settings(metrics: &MetricsSettings, trace: &settings::TraceSettings) -> Self {
        Self {
            control_ms: metrics.control_time_ms,
            s2_window_ms: metrics.s2_window_ms,
            speed_smoothing_ms: metrics.speed_smoothing_ms,
            episode_gap_ms: trace.trace_gap_ms,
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

impl Default for MetricParams {
    fn default() -> Self {
        let defaults = Settings::default();
        Self::from_settings(&defaults.metrics, &defaults.trace)
    }
}

/// The default control window (`metrics.control_time_ms`).
pub fn default_control_ms() -> u32 {
    MetricsSettings::default().control_time_ms
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AnalysisPreferences {
    pub control_ms: u32,
    pub visible_metrics: Vec<String>,
    pub visible_graphs: Vec<String>,
    pub show_group_stats: bool,
    pub show_timing_stats: bool,
    pub show_raw_metrics: bool,
}
impl Default for AnalysisPreferences {
    fn default() -> Self {
        Self {
            control_ms: default_control_ms(),
            visible_metrics: ["aiming_time_s", "p10_0", "p10a0", "s1_mm_s", "aap_dev_mm"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            visible_graphs: ["score_time", "distance"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            show_group_stats: true,
            show_timing_stats: false,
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
pub struct MetricDefinition {
    pub key: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
}

pub fn definitions() -> Vec<MetricDefinition> {
    [
        ("aiming_time_s", "Aiming time", "s"),
        ("p10_0", "10.0 hold", "%"),
        ("p10a0", "10a0 hold", "%"),
        ("p10_5", "10.5 hold", "%"),
        ("p10a5", "10a5 hold", "%"),
        ("s1_mm_s", "S1 speed", "mm/s"),
        ("s2_mm_s", "S2 speed", "mm/s"),
        ("l_mm", "L path", "mm"),
        ("l250_mm", "L250 path", "mm"),
        ("da_mm", "Distance to center", "mm"),
        ("aap_dev_mm", "AAP to shot", "mm"),
        ("aap_off_mm", "AAP to center", "mm"),
        ("hold_mr_mm", "Hold mean radius", "mm"),
        ("interval_s", "Shot interval", "s"),
        ("coverage_pct", "Control coverage", "%"),
        ("s2_coverage_pct", "S2 coverage", "%"),
        ("followthrough_mm", "Follow-through displacement", "mm"),
    ]
    .into_iter()
    .map(|(key, label, unit)| MetricDefinition { key, label, unit })
    .collect()
}

#[derive(Serialize)]
pub struct ShotMetrics {
    pub aiming_time_s: Option<f64>,
    pub p10_0: Option<f64>,
    pub p10a0: Option<f64>,
    pub p10_5: Option<f64>,
    pub p10a5: Option<f64>,
    pub s1_mm_s: Option<f64>,
    pub s2_mm_s: Option<f64>,
    pub l_mm: f64,
    pub l250_mm: f64,
    pub da_mm: f64,
    pub aap_x_mm: Option<f64>,
    pub aap_y_mm: Option<f64>,
    pub aap_dev_mm: Option<f64>,
    pub aap_off_mm: Option<f64>,
    /// Mean radius of the control-interval hold around the AAP, using the
    /// same duration weights as the AAP (docs/11 §3.1 `hold_mr`).
    pub hold_mr_mm: Option<f64>,
    pub interval_s: Option<f64>,
    pub coverage_pct: f64,
    pub s2_coverage_pct: f64,
    pub low_coverage: bool,
    pub followthrough_mm: Option<f64>,
    pub control_ms: u32,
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
    let gap = max_gap(points);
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

/// Duration-weighted mean distance from `center` over W[start, end], with
/// the forward-hold weighting and gap rules used for the AAP.
fn weighted_mean_distance(
    points: &[TracePoint],
    start: i64,
    end: i64,
    center: (f64, f64),
) -> Option<f64> {
    let gap = max_gap(points);
    let mut covered = 0_i64;
    let mut sum = 0.0;
    for pair in points.windows(2) {
        let (before, after) = (pair[0], pair[1]);
        if after.t_us - before.t_us <= 0 {
            continue;
        }
        let duration =
            after.t_us.min(before.t_us.saturating_add(gap)).min(end) - before.t_us.max(start);
        if duration <= 0 {
            continue;
        }
        let dx = before.x_mm - center.0;
        let dy = before.y_mm - center.1;
        covered += duration;
        sum += libm::sqrt(dx * dx + dy * dy) * duration as f64;
    }
    (covered > 0).then(|| sum / covered as f64)
}

fn max_gap(points: &[TracePoint]) -> i64 {
    let mut periods: Vec<_> = points
        .windows(2)
        .filter(|pair| !pair[1].break_before && pair[1].t_us > pair[0].t_us)
        .map(|pair| pair[1].t_us - pair[0].t_us)
        .collect();
    periods.sort_unstable();
    periods
        .get(periods.len() / 2)
        .copied()
        .unwrap_or(10_000)
        .saturating_mul(5)
        / 2
}

struct Window {
    covered: i64,
    path: f64,
    x: f64,
    y: f64,
    p10: i64,
    p10a: i64,
    p105: i64,
    p10a5: i64,
}

fn window(
    points: &[TracePoint],
    target: &Target,
    start: i64,
    end: i64,
    center: (f64, f64),
    smoothing_ms: u32,
) -> Window {
    let gap = max_gap(points);
    let smoothing_half_us = i64::from(smoothing_ms) * 500;
    let mut result = Window {
        covered: 0,
        path: 0.0,
        x: 0.0,
        y: 0.0,
        p10: 0,
        p10a: 0,
        p105: 0,
        p10a5: 0,
    };
    let mut within: Vec<_> = points
        .iter()
        .copied()
        .filter(|point| point.t_us >= start && point.t_us <= end)
        .collect();
    for boundary in [start, end] {
        let right = points.partition_point(|point| point.t_us < boundary);
        if right == 0 || right >= points.len() || points[right].t_us == boundary {
            continue;
        }
        let before = points[right - 1];
        let after = points[right];
        let dt = after.t_us - before.t_us;
        if after.break_before || dt <= 0 || dt > gap {
            continue;
        }
        if let Ok(aim) = interpolate_aim(
            &AimPosition {
                x_mm: before.x_mm,
                y_mm: before.y_mm,
            },
            &AimPosition {
                x_mm: after.x_mm,
                y_mm: after.y_mm,
            },
            (boundary - before.t_us) as u64,
            dt as u64,
        ) {
            within.push(TracePoint {
                x_mm: aim.x_mm,
                y_mm: aim.y_mm,
                t_us: boundary,
                break_before: false,
                ..after
            });
        }
    }
    within.sort_by_key(|point| point.t_us);
    let smoothed: Vec<_> = within
        .iter()
        .enumerate()
        .map(|(index, point)| {
            let half = smoothing_half_us
                .min(point.t_us - start)
                .min(end - point.t_us);
            let mut left = index;
            let mut right = index;
            while left > 0
                && !within[left].break_before
                && point.t_us - within[left - 1].t_us <= half
            {
                left -= 1;
            }
            while right + 1 < within.len()
                && !within[right + 1].break_before
                && within[right + 1].t_us - point.t_us <= half
            {
                right += 1;
            }
            let count = (right - left + 1) as f64;
            AimPosition {
                x_mm: within[left..=right]
                    .iter()
                    .map(|point| point.x_mm)
                    .sum::<f64>()
                    / count,
                y_mm: within[left..=right]
                    .iter()
                    .map(|point| point.y_mm)
                    .sum::<f64>()
                    / count,
            }
        })
        .collect();
    for pair in points.windows(2) {
        let before = pair[0];
        let after = pair[1];
        let dt = after.t_us - before.t_us;
        if dt <= 0 {
            continue;
        }
        let duration =
            after.t_us.min(before.t_us.saturating_add(gap)).min(end) - before.t_us.max(start);
        if duration <= 0 {
            continue;
        }
        result.covered += duration;
        result.x += before.x_mm * duration as f64;
        result.y += before.y_mm * duration as f64;
        let score = score_shot(
            target,
            before.x_mm,
            before.y_mm,
            target.default_projectile_diameter_mm,
        )
        .map_or(0, |score| score.score_tenths);
        let absolute = score_shot(
            target,
            before.x_mm - center.0,
            before.y_mm - center.1,
            target.default_projectile_diameter_mm,
        )
        .map_or(0, |score| score.score_tenths);
        if score >= 100 {
            result.p10 += duration;
        }
        if score >= 105 {
            result.p105 += duration;
        }
        if absolute >= 100 {
            result.p10a += duration;
        }
        if absolute >= 105 {
            result.p10a5 += duration;
        }
    }
    for (index, pair) in within.windows(2).enumerate() {
        let dt = pair[1].t_us - pair[0].t_us;
        if pair[1].break_before || dt <= 0 || dt > gap {
            continue;
        }
        let dx = smoothed[index + 1].x_mm - smoothed[index].x_mm;
        let dy = smoothed[index + 1].y_mm - smoothed[index].y_mm;
        result.path += libm::sqrt(dx * dx + dy * dy);
    }
    result
}

pub fn shot_metrics(
    points: &[TracePoint],
    target: &Target,
    shot: &AnalysisShot,
    shot_us: i64,
    previous_us: Option<i64>,
    center: (f64, f64),
    params: &MetricParams,
) -> ShotMetrics {
    let control_ms = params.control_ms;
    let smoothing = params.speed_smoothing_ms;
    let control = window(
        points,
        target,
        shot_us - i64::from(control_ms) * 1000,
        shot_us,
        center,
        smoothing,
    );
    // S1 is defined over W[-1000, 0] (docs/11 §2.1).
    let s1 = window(
        points,
        target,
        shot_us - 1_000_000,
        shot_us,
        center,
        smoothing,
    );
    let s2_us = i64::from(params.s2_window_ms) * 1000;
    let s2 = window(points, target, shot_us - s2_us, shot_us, center, smoothing);
    // ft_disp is defined over W[0, +250] (docs/11 §2.5).
    let follow = window(
        points,
        target,
        shot_us,
        shot_us + 250_000,
        center,
        smoothing,
    );
    let episode_gap_us = i64::from(params.episode_gap_ms) * 1000;
    let aap = (control.covered > 0).then(|| {
        (
            control.x / control.covered as f64,
            control.y / control.covered as f64,
        )
    });
    let mut entry = None;
    for point in points.iter().filter(|point| point.t_us <= shot_us).rev() {
        let inside = target.card.width_mm > 0.0
            && target.card.height_mm > 0.0
            && point.x_mm.abs() <= target.card.width_mm / 2.0
            && point.y_mm.abs() <= target.card.height_mm / 2.0;
        if !inside {
            break;
        }
        if entry.is_some_and(|last: i64| last - point.t_us > episode_gap_us) {
            break;
        }
        entry = Some(point.t_us);
    }
    let distance = |x: f64, y: f64| libm::sqrt(x * x + y * y);
    let coverage = control.covered as f64 / (f64::from(control_ms) * 10.0);
    let percent = |duration: i64| {
        (control.covered > 0).then(|| 100.0 * duration as f64 / control.covered as f64)
    };
    ShotMetrics {
        aiming_time_s: entry.map(|start| (shot_us - start) as f64 / 1_000_000.0),
        p10_0: percent(control.p10),
        p10a0: percent(control.p10a),
        p10_5: percent(control.p105),
        p10a5: percent(control.p10a5),
        s1_mm_s: (s1.covered > 0).then(|| s1.path * 1_000_000.0 / s1.covered as f64),
        s2_mm_s: (s2.covered > 0).then(|| s2.path * 1_000_000.0 / s2.covered as f64),
        l_mm: control.path,
        l250_mm: s2.path,
        da_mm: distance(shot.x_mm, shot.y_mm),
        aap_x_mm: aap.map(|value| value.0),
        aap_y_mm: aap.map(|value| value.1),
        aap_dev_mm: aap.map(|value| distance(value.0 - shot.x_mm, value.1 - shot.y_mm)),
        aap_off_mm: aap.map(|value| distance(value.0, value.1)),
        hold_mr_mm: aap.and_then(|value| {
            weighted_mean_distance(
                points,
                shot_us - i64::from(control_ms) * 1000,
                shot_us,
                value,
            )
        }),
        interval_s: previous_us
            .filter(|previous| *previous <= shot_us)
            .map(|previous| (shot_us - previous) as f64 / 1_000_000.0),
        coverage_pct: coverage,
        s2_coverage_pct: s2.covered as f64 / (f64::from(params.s2_window_ms) * 10.0),
        low_coverage: coverage < 80.0,
        control_ms,
        followthrough_mm: (follow.covered > 0).then(|| {
            distance(
                follow.x / follow.covered as f64 - shot.x_mm,
                follow.y / follow.covered as f64 - shot.y_mm,
            )
        }),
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
mod tests {
    use super::*;
    fn target() -> Target {
        serde_json::from_str(include_str!(
            "../../../oosst-spec/data/targets/issf_10m_air_rifle.json"
        ))
        .expect("target")
    }
    #[test]
    fn fr_met_001_stationary_and_linear_vectors_match_spec_forward_hold_weighting() {
        let target = target();
        let shot = AnalysisShot {
            x_mm: 0.0,
            y_mm: 0.0,
            score_int: 10,
            score_tenths: 109,
            inner_ten: true,
        };
        let mut points: Vec<_> = (0..=200)
            .map(|index| TracePoint {
                x_mm: 0.0,
                y_mm: 0.0,
                t_us: index * 10_000,
                seq: index as u64,
                break_before: index == 0,
            })
            .collect();
        let metrics = shot_metrics(
            &points,
            &target,
            &shot,
            2_000_000,
            None,
            (0.0, 0.0),
            &MetricParams::default(),
        );
        // MV1: stationary at the centre.
        assert_eq!(metrics.p10_0, Some(100.0));
        assert_eq!(metrics.p10a0, Some(100.0));
        assert_eq!(metrics.s1_mm_s, Some(0.0));
        assert_eq!(metrics.s2_mm_s, Some(0.0));
        assert_eq!(metrics.l_mm, 0.0);
        assert_eq!((metrics.aap_x_mm, metrics.aap_y_mm), (Some(0.0), Some(0.0)));
        assert_eq!(metrics.da_mm, 0.0);
        assert_eq!(metrics.hold_mr_mm, Some(0.0));
        assert_eq!(metrics.coverage_pct, 100.0);
        for point in &mut points {
            point.x_mm = 3.0;
        }
        let metrics = shot_metrics(
            &points,
            &target,
            &shot,
            2_000_000,
            None,
            (3.0, 0.0),
            &MetricParams::default(),
        );
        assert_eq!(metrics.p10_0, Some(0.0));
        assert_eq!(metrics.p10a0, Some(100.0));
        for point in &mut points {
            point.x_mm = ((point.t_us - 1_000_000).max(0) as f64 / 1_000_000.0) * 10.0 - 5.0;
        }
        let metrics = shot_metrics(
            &points,
            &target,
            &AnalysisShot { x_mm: 5.0, ..shot },
            2_000_000,
            None,
            (0.0, 0.0),
            &MetricParams::default(),
        );
        // MV4: linear motion over the last second.
        assert!((metrics.aap_x_mm.expect("AAP") + 0.05).abs() < 0.005);
        assert!((metrics.s1_mm_s.expect("S1") - 10.0).abs() < 0.2);
        assert!((metrics.s2_mm_s.expect("S2") - 10.0).abs() < 0.2);
        assert!((metrics.aap_dev_mm.expect("aap_dev") - 5.050).abs() < 0.005);
        assert!((metrics.p10_0.expect("hold") - 51.0).abs() < 0.5);
    }
    #[test]
    fn fr_met_001_circle_and_missing_frames_match_metric_vectors() {
        let target = target();
        let shot = AnalysisShot {
            x_mm: 1.0,
            y_mm: 0.0,
            score_int: 10,
            score_tenths: 105,
            inner_ten: false,
        };
        let points: Vec<_> = (0..=200)
            .map(|index| {
                let angle = index as f64 / 100.0 * std::f64::consts::TAU;
                TracePoint {
                    x_mm: libm::cos(angle),
                    y_mm: libm::sin(angle),
                    t_us: index * 10_000,
                    seq: index as u64,
                    break_before: index == 0,
                }
            })
            .collect();
        let result = shot_metrics(
            &points,
            &target,
            &shot,
            2_000_000,
            None,
            (0.0, 0.0),
            &MetricParams::default(),
        );
        // MV3: uniform circular motion.
        assert_eq!(result.p10_0, Some(100.0));
        assert!((result.s1_mm_s.expect("S1") - 6.275).abs() < 0.06);
        assert!((result.l_mm - 6.27).abs() < 0.06);
        assert!(result.aap_x_mm.expect("AAP x").abs() < 0.02);
        assert!(result.aap_y_mm.expect("AAP y").abs() < 0.02);
        assert!((result.hold_mr_mm.expect("hold_mr") - 1.0).abs() < 0.01);
        let stationary: Vec<_> = (0..=200)
            .filter(|index| !(150..154).contains(index))
            .map(|index| TracePoint {
                x_mm: 0.0,
                y_mm: 0.0,
                t_us: index * 10_000,
                seq: index as u64,
                break_before: index == 0,
            })
            .collect();
        let result = shot_metrics(
            &stationary,
            &target,
            &shot,
            2_000_000,
            None,
            (0.0, 0.0),
            &MetricParams::default(),
        );
        assert_eq!(result.coverage_pct, 97.5);
        assert_eq!(result.p10_0, Some(100.0));
        assert!(!result.low_coverage);
    }

    #[test]
    fn fr_met_001_mv5_aiming_time_starts_when_aim_enters_the_card() {
        let target = target();
        let shot = AnalysisShot {
            x_mm: 0.0,
            y_mm: 0.0,
            score_int: 10,
            score_tenths: 109,
            inner_ten: true,
        };
        // Off the card until t = 3.88 s, then on it; shot at 10 s.
        let points: Vec<_> = (0..=1000)
            .map(|index| TracePoint {
                x_mm: if index < 388 { 500.0 } else { 0.0 },
                y_mm: 0.0,
                t_us: index * 10_000,
                seq: index as u64,
                break_before: index == 0,
            })
            .collect();
        let metrics = shot_metrics(
            &points,
            &target,
            &shot,
            10_000_000,
            None,
            (0.0, 0.0),
            &MetricParams::default(),
        );
        assert!((metrics.aiming_time_s.expect("T") - 6.12).abs() < 0.010);
    }

    #[test]
    fn fr_met_002_control_window_comes_from_the_schema_range() {
        assert_eq!(
            default_control_ms(),
            MetricsSettings::default().control_time_ms
        );
        assert!(MetricParams::default().with_control_ms(200).is_ok());
        assert!(MetricParams::default().with_control_ms(199).is_err());
        assert!(MetricParams::default().with_control_ms(5001).is_err());
        let preferences = AnalysisPreferences {
            control_ms: 100,
            ..Default::default()
        };
        assert!(preferences.validate().is_err());
    }

    #[test]
    fn fr_met_001_speed_windows_include_fractional_frame_boundaries() {
        let target = target();
        let shot = AnalysisShot {
            x_mm: 1.005,
            y_mm: 0.0,
            score_int: 10,
            score_tenths: 105,
            inner_ten: false,
        };
        let points: Vec<_> = (0..=201)
            .map(|index| TracePoint {
                x_mm: index as f64 / 100.0,
                y_mm: 0.0,
                t_us: index * 10_000,
                seq: index as u64,
                break_before: index == 0,
            })
            .collect();
        let metrics = shot_metrics(
            &points,
            &target,
            &shot,
            1_005_000,
            None,
            (0.0, 0.0),
            &MetricParams::default(),
        );
        assert!((metrics.s1_mm_s.expect("S1") - 1.0).abs() < 0.001);
        assert!((metrics.s2_mm_s.expect("S2") - 1.0).abs() < 0.001);
        assert!((metrics.l_mm - 1.0).abs() < 0.001);
        assert_eq!(metrics.coverage_pct, 100.0);
    }

    #[test]
    fn fr_met_005_interval_stability_matches_spec_and_graphs_break_at_gaps() {
        let timing = timing_analysis(&[0, 30_000_000, 120_000_000, 150_000_000]);
        assert!((timing.interval_stability_pct.expect("stability") - 30.7179677).abs() < 0.01);
        let points = [
            TracePoint {
                x_mm: 0.0,
                y_mm: 0.0,
                t_us: 0,
                seq: 1,
                break_before: true,
            },
            TracePoint {
                x_mm: 1.0,
                y_mm: 0.0,
                t_us: 10_000,
                seq: 2,
                break_before: false,
            },
            TracePoint {
                x_mm: 2.0,
                y_mm: 0.0,
                t_us: 100_000,
                seq: 5,
                break_before: true,
            },
        ];
        let timeline = timeline(&points, &target(), 10_000);
        assert_eq!(timeline[1].speed_mm_s, Some(100.0));
        assert!(timeline[2].speed_mm_s.is_none());
    }
}
