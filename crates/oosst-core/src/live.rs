//! Live (in-progress) analysis of the current aiming trace: the classic
//! control-window metrics evaluated "as if the shot were released now",
//! frozen at the shot once one is observed, and the distance/speed series
//! for the live graphs. Implements FR-MET-001 live display and FR-LIVE-002
//! speed colouring (docs/11 §2, docs/13 §3).
//!
//! Every formula is the core one (A2): the window metrics are
//! [`crate::metrics::shot_metrics`] at the reference time.

use crate::{
    analysis::AnalysisShot,
    geometry::{recoil, ShotPosition, TimedSample},
    interpolate_aim,
    metrics::{shot_metrics, MetricParams},
    trace::TracePoint,
    AimPosition, Target,
};
use serde::Serialize;

/// Half-width of the centred window used for display speeds (graphs and
/// speed colouring), in µs. Wider than the metric smoothing
/// (`metrics.speed_smoothing_ms`) so camera noise does not dominate the
/// colour scale; never used for scored metrics.
pub const DISPLAY_SPEED_HALF_WINDOW_US: i64 = 40_000;

/// Control-window metrics for the live trace (docs/11 §2 definitions).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct LiveMetrics {
    /// Reference time: the shot time, or the newest sample before a shot.
    pub reference_t_us: i64,
    /// Start of the control window W[-C, 0].
    pub window_start_us: i64,
    pub control_ms: u32,
    /// `true` once the trace has a shot; values are then frozen at it.
    pub at_shot: bool,
    /// Average aiming point (AAP) over the control window.
    pub aap_x_mm: Option<f64>,
    pub aap_y_mm: Option<f64>,
    pub p10_0: Option<f64>,
    pub p10a0: Option<f64>,
    pub p10_5: Option<f64>,
    pub p10a5: Option<f64>,
    /// Mean path speed over the control window (L / covered time).
    pub speed_mm_s: Option<f64>,
    pub s1_mm_s: Option<f64>,
    pub s2_mm_s: Option<f64>,
    pub l_mm: f64,
    pub hold_mr_mm: Option<f64>,
    /// AAP distance from the target centre.
    pub aap_off_mm: Option<f64>,
    /// AAP distance from the shot (the classic "distance between average aiming
    /// point and shot hole"); only once a shot is known.
    pub aap_dev_mm: Option<f64>,
    pub shot_x_mm: Option<f64>,
    pub shot_y_mm: Option<f64>,
    pub aiming_time_s: Option<f64>,
    pub coverage_pct: f64,
}

/// Aim position on the trace at `t_us`, interpolated between bracketing
/// samples of one unbroken run. With `correct_recoil`, the recoil between the
/// two samples does not move the position (FR-SHOT-016).
pub fn position_at(points: &[TracePoint], t_us: i64, correct_recoil: bool) -> Option<(f64, f64)> {
    let right = points.partition_point(|point| point.t_us < t_us);
    let after = points.get(right)?;
    if after.t_us == t_us {
        return Some((after.x_mm, after.y_mm));
    }
    let before = points.get(right.checked_sub(1)?)?;
    if after.break_before {
        return None;
    }
    let dt = u64::try_from(after.t_us - before.t_us).ok()?;
    let at = u64::try_from(t_us - before.t_us).ok()?;
    if correct_recoil {
        let run: Vec<TimedSample> = samples_of_run(&points[..right]).collect();
        let next = timed(right, after);
        if let Some(ShotPosition::Interpolated { x, y, .. }) =
            recoil::position_before_recoil(&run, &next, t_us, i64::MAX, 1.0)
        {
            return Some((x, y));
        }
    }
    interpolate_aim(
        &AimPosition {
            x_mm: before.x_mm,
            y_mm: before.y_mm,
        },
        &AimPosition {
            x_mm: after.x_mm,
            y_mm: after.y_mm,
        },
        at,
        dt,
    )
    .ok()
    .map(|aim| (aim.x_mm, aim.y_mm))
}

/// A trace point as a sample of the shot position, in mm.
fn timed(index: usize, point: &TracePoint) -> TimedSample {
    TimedSample {
        seq: index as u64,
        t_us: point.t_us,
        x: point.x_mm,
        y: point.y_mm,
    }
}

/// The samples of the last unbroken run of `points` that the recoil rule
/// uses.
fn samples_of_run(points: &[TracePoint]) -> impl Iterator<Item = TimedSample> + '_ {
    let from_us = points.last().map_or(0, |last| last.t_us) - recoil::HISTORY_US;
    let recent = points.partition_point(|point| point.t_us < from_us);
    let run = points
        .iter()
        .rposition(|point| point.break_before)
        .unwrap_or(0);
    let first = recent.max(run);
    points[first..]
        .iter()
        .enumerate()
        .map(move |(index, point)| timed(first + index, point))
}

/// Evaluates the control-window metrics of the live trace.
///
/// `shot` is the shot time and, when known, its scored position (the trace
/// position at the shot time is used otherwise). `center` is the
/// absolute-ten centre for 10a0 (docs/11 §2.2). `counted_shots_us` has the
/// times of the counted shots of the session: the metrics use only the
/// samples after the last one before `shot` (FR-TRK-006), as
/// [`shot_metrics`] of the station does.
pub fn live_metrics(
    points: &[TracePoint],
    target: &Target,
    shot: Option<(i64, Option<(f64, f64)>)>,
    counted_shots_us: &[i64],
    center: (f64, f64),
    params: &MetricParams,
) -> Option<LiveMetrics> {
    let last = points.last()?;
    let reference = shot.map_or(last.t_us, |(t_us, _)| t_us);
    let shot_point =
        shot.and_then(|(t_us, position)| position.or_else(|| position_at(points, t_us, false)));
    let probe = shot_point.unwrap_or((last.x_mm, last.y_mm));
    // The live view shows no extended metric (docs/11 §3).
    let basic = MetricParams {
        extended: false,
        ..*params
    };
    let metrics = shot_metrics(
        points,
        target,
        &AnalysisShot {
            x_mm: probe.0,
            y_mm: probe.1,
            score_int: 0,
            score_tenths: 0,
            inner_ten: false,
            counted_int: None,
            counted_tenths: None,
        },
        reference,
        crate::metrics::previous_shot_us(
            counted_shots_us.iter().map(|&t_us| (t_us, true)),
            reference,
        ),
        center,
        &basic,
    );
    let coverage_pct = metrics.number("coverage_pct").unwrap_or(0.0);
    let l_mm = metrics.number("l_mm").unwrap_or(0.0);
    let covered_us = coverage_pct * f64::from(params.control_ms) * 10.0;
    Some(LiveMetrics {
        reference_t_us: reference,
        window_start_us: reference - i64::from(params.control_ms) * 1000,
        control_ms: params.control_ms,
        at_shot: shot.is_some(),
        aap_x_mm: metrics.number("aap_x_mm"),
        aap_y_mm: metrics.number("aap_y_mm"),
        p10_0: metrics.number("p10_0"),
        p10a0: metrics.number("p10a0"),
        p10_5: metrics.number("p10_5"),
        p10a5: metrics.number("p10a5"),
        speed_mm_s: (covered_us > 0.0).then_some(l_mm * 1_000_000.0 / covered_us),
        s1_mm_s: metrics.number("s1_mm_s"),
        s2_mm_s: metrics.number("s2_mm_s"),
        l_mm,
        hold_mr_mm: metrics.number("hold_mr_mm"),
        aap_off_mm: metrics.number("aap_off_mm"),
        aap_dev_mm: shot_point.and(metrics.number("aap_dev_mm")),
        shot_x_mm: shot_point.map(|point| point.0),
        shot_y_mm: shot_point.map(|point| point.1),
        aiming_time_s: metrics.number("aiming_time_s"),
        coverage_pct,
    })
}

/// A vertex of a polyline for speed estimation.
#[derive(Clone, Copy, Debug)]
pub struct SpeedVertex {
    pub x_mm: f64,
    pub y_mm: f64,
    pub t_us: i64,
    /// The path is not continuous from the previous vertex.
    pub break_before: bool,
}

/// Path speed at each vertex over a centred window of ±`half_window_us`
/// within its unbroken run (mm/s). A vertex whose run has no positive
/// duration gets `None`.
pub fn smoothed_speeds(vertices: &[SpeedVertex], half_window_us: i64) -> Vec<Option<f64>> {
    let mut cumulative = Vec::with_capacity(vertices.len());
    let mut run_start = Vec::with_capacity(vertices.len());
    let mut length = 0.0;
    let mut start = 0;
    for (index, vertex) in vertices.iter().enumerate() {
        if index == 0 || vertex.break_before {
            start = index;
        } else {
            let previous = vertices[index - 1];
            let dx = vertex.x_mm - previous.x_mm;
            let dy = vertex.y_mm - previous.y_mm;
            length += libm::sqrt(dx * dx + dy * dy);
        }
        cumulative.push(length);
        run_start.push(start);
    }
    let mut run_end = vec![0; vertices.len()];
    let mut end = vertices.len().saturating_sub(1);
    for index in (0..vertices.len()).rev() {
        run_end[index] = end;
        if vertices[index].break_before && index > 0 {
            end = index - 1;
        }
    }
    (0..vertices.len())
        .map(|index| {
            let t = vertices[index].t_us;
            let mut left = index;
            while left > run_start[index] && t - vertices[left - 1].t_us <= half_window_us {
                left -= 1;
            }
            let mut right = index;
            while right < run_end[index] && vertices[right + 1].t_us - t <= half_window_us {
                right += 1;
            }
            // Always span at least one neighbouring segment.
            if left == right {
                if right < run_end[index] {
                    right += 1;
                } else if left > run_start[index] {
                    left -= 1;
                }
            }
            let duration = vertices[right].t_us - vertices[left].t_us;
            (duration > 0)
                .then(|| (cumulative[right] - cumulative[left]) * 1_000_000.0 / duration as f64)
        })
        .collect()
}

/// One sample of the live distance/speed graphs.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct LiveGraphPoint {
    /// Time relative to the reference (shot, or newest sample), s.
    pub relative_s: f64,
    pub t_us: i64,
    /// Distance from the target centre, mm.
    pub distance_mm: f64,
    /// Display-smoothed path speed, mm/s.
    pub speed_mm_s: Option<f64>,
    pub break_before: bool,
}

/// Distance and smoothed speed series of the current trace, relative to the
/// shot (or the newest sample before a shot).
pub fn live_graph(points: &[TracePoint], shot_t_us: Option<i64>) -> Vec<LiveGraphPoint> {
    let Some(last) = points.last() else {
        return Vec::new();
    };
    let reference = shot_t_us.unwrap_or(last.t_us);
    let vertices: Vec<_> = points
        .iter()
        .map(|point| SpeedVertex {
            x_mm: point.x_mm,
            y_mm: point.y_mm,
            t_us: point.t_us,
            break_before: point.break_before,
        })
        .collect();
    let speeds = smoothed_speeds(&vertices, DISPLAY_SPEED_HALF_WINDOW_US);
    points
        .iter()
        .zip(speeds)
        .map(|(point, speed)| LiveGraphPoint {
            relative_s: (point.t_us - reference) as f64 / 1_000_000.0,
            t_us: point.t_us,
            distance_mm: libm::sqrt(point.x_mm * point.x_mm + point.y_mm * point.y_mm),
            speed_mm_s: speed,
            break_before: point.break_before,
        })
        .collect()
}

/// Tracking quality (FR-TRK-005, docs/08 §6.3): valid samples over
/// expected samples.
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct TrackingQuality {
    pub valid: u64,
    pub expected: u64,
    /// `valid / expected` in percent, at most 100.
    pub pct: f64,
}

/// `valid / expected` in percent (camera: valid tracker samples over these
/// samples plus the lost ones while the gun is on the target, in the
/// window); `None` without expected samples.
pub fn tracking_quality(valid: u64, expected: u64) -> Option<TrackingQuality> {
    (expected > 0).then(|| TrackingQuality {
        valid: valid.min(expected),
        expected,
        pct: (valid.min(expected) as f64 / expected as f64) * 100.0,
    })
}

/// Tracking quality of the newest `window_us` of a trace (simulator and
/// replayed traces): the expected count is the covered time divided by
/// the median sample interval of connected pairs, plus one, so detection
/// dropouts and gaps lower it.
pub fn trace_tracking_quality(points: &[TracePoint], window_us: i64) -> Option<TrackingQuality> {
    let newest = points.last()?.t_us;
    let start = newest.saturating_sub(window_us.max(0));
    let window: Vec<_> = points.iter().filter(|point| point.t_us >= start).collect();
    let mut intervals: Vec<i64> = window
        .windows(2)
        .filter(|pair| !pair[1].break_before)
        .map(|pair| pair[1].t_us - pair[0].t_us)
        .filter(|interval| *interval > 0)
        .collect();
    if intervals.is_empty() {
        return None;
    }
    intervals.sort_unstable();
    let median = intervals[intervals.len() / 2];
    let span = newest - window.first()?.t_us;
    let expected = u64::try_from((span + median / 2) / median).ok()? + 1;
    tracking_quality(window.len() as u64, expected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_trk_005_tracking_quality_counts_missing_samples() {
        assert_eq!(tracking_quality(5, 0), None);
        let half = tracking_quality(50, 100).expect("quality");
        assert_eq!(half.pct, 50.0);
        assert_eq!(tracking_quality(120, 100).expect("quality").pct, 100.0);
        let point = |t_us: i64, break_before: bool| TracePoint {
            x_mm: 0.0,
            y_mm: 0.0,
            t_us,
            seq: 0,
            break_before,
            interpolated_join: false,
        };
        // 10 ms samples over 1 s: complete.
        let full: Vec<_> = (0..=100).map(|i| point(i * 10_000, i == 0)).collect();
        let quality = trace_tracking_quality(&full, 10_000_000).expect("quality");
        assert_eq!((quality.valid, quality.expected), (101, 101));
        // A 200 ms gap (19 missing samples) lowers it.
        let gapped: Vec<_> = full
            .iter()
            .copied()
            .filter(|p| !(10_000..200_000).contains(&p.t_us))
            .map(|mut p| {
                p.break_before = p.t_us == 0 || p.t_us == 200_000;
                p
            })
            .collect();
        let quality = trace_tracking_quality(&gapped, 10_000_000).expect("quality");
        assert_eq!((quality.valid, quality.expected), (82, 101));
        // The window keeps only the newest samples.
        let recent = trace_tracking_quality(&gapped, 100_000).expect("quality");
        assert_eq!((recent.valid, recent.expected), (11, 11));
        assert_eq!(trace_tracking_quality(&full[..1], 1_000), None);
    }

    fn target() -> Target {
        serde_json::from_str(include_str!(
            "../../../data/targets/issf_10m_air_pistol.json"
        ))
        .expect("target")
    }

    fn line(count: i64, period_us: i64, step_mm: f64, offset: (f64, f64)) -> Vec<TracePoint> {
        (0..count)
            .map(|index| TracePoint {
                x_mm: offset.0 + step_mm * index as f64,
                y_mm: offset.1,
                t_us: index * period_us,
                seq: index as u64 + 1,
                break_before: index == 0,
                interpolated_join: false,
            })
            .collect()
    }

    /// FR-TRK-006: the second shot of a rapid-fire trace. The live metrics
    /// are equal to the metrics that the station stores for the shot.
    #[test]
    fn fr_trk_006_live_metrics_start_after_the_previous_shot() {
        let params = MetricParams::default();
        // Far away up to the first shot at 1.6 s, then at the centre.
        let mut points = line(201, 10_000, 0.0, (0.0, 0.0));
        for point in &mut points[..=160] {
            point.x_mm = 20.0;
        }
        let shot = Some((2_000_000, Some((0.0, 0.0))));
        let live = |shots: &[i64]| {
            live_metrics(&points, &target(), shot, shots, (0.0, 0.0), &params).expect("live")
        };
        let second = live(&[1_600_000, 2_000_000]);
        assert!(second.aap_x_mm.expect("aap").abs() < 1e-9, "{second:?}");
        let stored = shot_metrics(
            &points,
            &target(),
            &AnalysisShot {
                x_mm: 0.0,
                y_mm: 0.0,
                score_int: 10,
                score_tenths: 109,
                inner_ten: true,
                counted_int: None,
                counted_tenths: None,
            },
            2_000_000,
            Some(1_600_000),
            (0.0, 0.0),
            &params,
        );
        assert_eq!(second.aiming_time_s, stored.number("aiming_time_s"));
        assert_eq!(second.hold_mr_mm, stored.number("hold_mr_mm"));
        // Without the time of the first shot, its trace is in the window.
        assert!(live(&[]).aap_x_mm.expect("aap") > 5.0);
    }

    #[test]
    fn fr_met_001_live_metrics_match_shot_metrics_before_and_at_the_shot() {
        let params = MetricParams::default();
        // Stationary at (3, 0) for 2 s at 100 Hz, absolute-ten centre (3, 0).
        let points = line(201, 10_000, 0.0, (3.0, 0.0));
        let live = live_metrics(&points, &target(), None, &[], (3.0, 0.0), &params).expect("live");
        assert_eq!(live.reference_t_us, 2_000_000);
        assert_eq!(live.window_start_us, 1_000_000);
        assert!(!live.at_shot);
        assert!((live.aap_x_mm.expect("aap") - 3.0).abs() < 1e-9);
        assert_eq!(live.p10a0, Some(100.0));
        assert_eq!(live.speed_mm_s, Some(0.0));
        assert_eq!(live.aap_dev_mm, None, "no shot yet");

        // Shot at 1.5 s scored at (5, 0): frozen at the shot, AAP→shot = 2.
        let live = live_metrics(
            &points,
            &target(),
            Some((1_500_000, Some((5.0, 0.0)))),
            &[],
            (0.0, 0.0),
            &params,
        )
        .expect("live");
        assert!(live.at_shot);
        assert_eq!(live.reference_t_us, 1_500_000);
        assert!((live.aap_dev_mm.expect("dev") - 2.0).abs() < 1e-9);
        assert_eq!(live.shot_x_mm, Some(5.0));

        // Without a scored position the trace position at the shot is used.
        let live = live_metrics(
            &points,
            &target(),
            Some((1_500_000, None)),
            &[],
            (0.0, 0.0),
            &params,
        )
        .expect("live");
        assert!(live.aap_dev_mm.expect("dev").abs() < 1e-9);
        assert!(live_metrics(&[], &target(), None, &[], (0.0, 0.0), &params).is_none());
    }

    /// FR-MET-002 "Live trace metrics use the session settings" (MV19): the
    /// aim is still up to -400 ms and then moves at 10 mm/s.
    #[test]
    fn fr_met_002_live_metrics_use_the_settings_document() {
        let mut points = line(201, 10_000, 0.0, (0.0, 0.0));
        for (step, point) in points.iter_mut().skip(160).enumerate() {
            point.x_mm = step as f64 * 0.1;
        }
        let s2 = |json: &str| {
            let params = MetricParams::from_settings_json(json).expect("settings");
            live_metrics(&points, &target(), None, &[], (0.0, 0.0), &params)
                .and_then(|live| live.s2_mm_s)
                .expect("S2")
        };
        assert!((s2("{}") - 10.0).abs() < 0.2, "schema default");
        assert!((s2(r#"{"metrics":{"s2_window_ms":500}}"#) - 8.0).abs() < 0.2);
        // A full settings document has other groups too.
        let mut settings = crate::settings::Settings::default();
        settings.metrics.s2_window_ms = 500;
        settings.trace.trace_gap_ms = 900;
        let json = serde_json::to_string(&settings).expect("json");
        assert!((s2(&json) - 8.0).abs() < 0.2);
        let params = MetricParams::from_settings_json(&json).expect("settings");
        assert_eq!(params.episode_gap_ms, 900);
        assert!(MetricParams::from_settings_json("[1]").is_err());
    }

    #[test]
    fn fr_met_001_live_window_follows_the_control_time() {
        let params = MetricParams::default()
            .with_control_ms(500)
            .expect("valid control");
        // Moves 1 mm per 10 ms: the AAP is the mean of the last 0.5 s.
        let points = line(101, 10_000, 1.0, (0.0, 0.0));
        let live = live_metrics(&points, &target(), None, &[], (0.0, 0.0), &params).expect("live");
        assert_eq!(live.window_start_us, 500_000);
        // Forward-hold weighting: samples 50..99 each hold 10 ms.
        assert!((live.aap_x_mm.expect("aap") - 74.5).abs() < 1e-9);
        assert!((live.speed_mm_s.expect("speed") - 100.0).abs() < 1e-6);
    }

    #[test]
    fn fr_live_002_smoothed_speed_is_path_over_time_and_respects_breaks() {
        let mut vertices: Vec<_> = (0..10)
            .map(|index| SpeedVertex {
                x_mm: index as f64 * 2.0,
                y_mm: 0.0,
                t_us: index * 20_000,
                break_before: index == 0,
            })
            .collect();
        vertices[5].break_before = true;
        let speeds = smoothed_speeds(&vertices, 40_000);
        assert!(speeds
            .iter()
            .all(|speed| (speed.expect("speed") - 100.0).abs() < 1e-9));
        // A lone vertex has no speed.
        let lone = smoothed_speeds(&vertices[..1], 40_000);
        assert_eq!(lone, vec![None]);
        let graph = live_graph(&line(5, 10_000, 1.0, (3.0, 4.0)), None);
        assert_eq!(graph.len(), 5);
        assert!((graph[0].distance_mm - 5.0).abs() < 1e-9);
        assert_eq!(graph[4].relative_s, 0.0);
        assert!((graph[2].speed_mm_s.expect("speed") - 100.0).abs() < 1e-9);
    }

    #[test]
    fn fr_shot_008_position_at_interpolates_only_within_a_run() {
        let mut points = line(3, 10_000, 1.0, (0.0, 0.0));
        assert_eq!(position_at(&points, 5_000, false), Some((0.5, 0.0)));
        assert_eq!(position_at(&points, 20_000, false), Some((2.0, 0.0)));
        assert_eq!(position_at(&points, 25_000, false), None);
        points[2].break_before = true;
        assert_eq!(position_at(&points, 15_000, false), None);
    }

    /// A change of the shot delay moves a stored shot with this function.
    #[test]
    fn fr_shot_016_position_at_does_not_follow_the_recoil() {
        let mut points = line(60, 10_000, 0.1, (0.0, 0.0));
        points[50].y_mm += 60.0;
        let (x, y) = position_at(&points, 495_000, true).expect("position");
        assert!((x - 4.95).abs() < 1e-9 && y.abs() < 1e-9, "{x} {y}");
        // Without the correction, the next sample counts.
        let (_, y) = position_at(&points, 495_000, false).expect("position");
        assert!((y - 30.0).abs() < 1e-9, "{y}");
        // A trace that starts just before the shot has no usual motion.
        points[45].break_before = true;
        let (_, y) = position_at(&points, 495_000, true).expect("position");
        assert!((y - 30.0).abs() < 1e-9, "{y}");
    }
}
