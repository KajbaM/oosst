//! The part of the centres that the centre analyzers read (NFR-REL-002,
//! OpenSpec change `shot-work-flat` design D2).

use super::{center_metrics, MetricParams, ShotCenters};
use crate::analysis::AnalysisShot;
use crate::settings::{DaMode, TenACenter};
use crate::trace::{KeptSamples, TracePoint};
use crate::Target;

fn target() -> Target {
    serde_json::from_str(include_str!(
        "../../../../data/targets/issf_10m_air_rifle.json"
    ))
    .expect("target")
}

#[test]
fn nfr_rel_002_centres_with_equal_read_parts_give_equal_center_metrics() {
    let points: Vec<TracePoint> = (0..=700)
        .map(|index| {
            let t = f64::from(index) / 100.0;
            TracePoint {
                x_mm: 3.0 * libm::sin(t * 2.1) + 0.4,
                y_mm: 2.0 * libm::cos(t * 1.3) - 0.7,
                t_us: i64::from(index) * 10_000,
                seq: index as u64,
                break_before: index == 0,
                interpolated_join: false,
            }
        })
        .collect();
    let shot = AnalysisShot {
        x_mm: 1.2,
        y_mm: -0.8,
        score_int: 10,
        score_tenths: 102,
        inner_ten: false,
        counted_int: None,
        counted_tenths: None,
    };
    let target = target();
    let first = ShotCenters {
        ten_a: (0.9, -0.2),
        mpi: (1.5, 0.3),
    };
    let modes = [
        TenACenter::MpiSession,
        TenACenter::MpiSeries,
        TenACenter::MpiCausal,
        TenACenter::Aap,
    ];
    for ten_a_center in modes {
        for da_mode in [DaMode::CenterToShot, DaMode::AapToShot, DaMode::MpiToShot] {
            let params = MetricParams {
                ten_a_center,
                da_mode,
                ..MetricParams::default()
            };
            let metrics = |centers: ShotCenters| {
                center_metrics(
                    &points,
                    &target,
                    &shot,
                    6_000_000,
                    Some(1_000_000),
                    centers,
                    &params,
                )
                .values
            };
            // Each part moves; only the parts of `read_by` change values.
            for moved in [
                ShotCenters {
                    ten_a: (-1.1, 0.6),
                    ..first
                },
                ShotCenters {
                    mpi: (-2.0, 1.4),
                    ..first
                },
            ] {
                let same = first.read_by(&params) == moved.read_by(&params);
                assert_eq!(
                    metrics(first) == metrics(moved),
                    same,
                    "{ten_a_center:?} {da_mode:?} {moved:?}"
                );
            }
        }
    }
}

/// 50 shots with irregular traces: sample gaps, breaks, interpolated joins
/// and real sequence numbers.
fn shots_with_traces() -> Vec<(Vec<TracePoint>, i64)> {
    (0..50_u32)
        .map(|shot| {
            let shot_us = 4_000_000 + i64::from(shot) * 9_000;
            let points = (0..=640_u32)
                .filter(|index| (index + shot) % 37 != 0)
                .map(|index| {
                    let t = f64::from(index) / 97.0 + f64::from(shot) / 7.0;
                    TracePoint {
                        x_mm: 4.0 * libm::sin(t * 2.3) + f64::from(shot % 5) - 2.0,
                        y_mm: 3.0 * libm::cos(t * 1.7) - f64::from(shot % 3),
                        t_us: i64::from(index) * 8_000 + i64::from(shot % 4) * 1_000,
                        seq: u64::from(index) + 1_000,
                        break_before: index == 0 || (index + shot) % 101 == 0,
                        interpolated_join: (index + shot) % 13 == 0,
                    }
                })
                .collect();
            (points, shot_us)
        })
        .collect()
}

#[test]
fn nfr_rel_002_fr_shot_006_compact_kept_samples_give_the_same_patch() {
    let target = target();
    let shot = AnalysisShot {
        x_mm: 0.7,
        y_mm: -1.1,
        score_int: 10,
        score_tenths: 101,
        inner_ten: false,
        counted_int: None,
        counted_tenths: None,
    };
    let centers = ShotCenters {
        ten_a: (0.4, -0.3),
        mpi: (1.1, 0.2),
    };
    for ten_a_center in [TenACenter::MpiSession, TenACenter::Aap] {
        for da_mode in [DaMode::CenterToShot, DaMode::MpiToShot] {
            let params = MetricParams {
                ten_a_center,
                da_mode,
                ..MetricParams::default()
            };
            let control_us = i64::from(params.control_ms) * 1000;
            for (points, shot_us) in shots_with_traces() {
                let from_us = shot_us - control_us - 500_000;
                let window: Vec<TracePoint> = points
                    .iter()
                    .filter(|p| (from_us..=shot_us).contains(&p.t_us))
                    .copied()
                    .collect();
                let kept = KeptSamples::keep(&points, from_us, shot_us);
                assert_eq!(kept.points.len(), window.len());
                assert_eq!(kept.points.capacity(), kept.points.len());
                let metrics = |points: &[TracePoint]| {
                    center_metrics(
                        points,
                        &target,
                        &shot,
                        shot_us,
                        Some(1_000_000),
                        centers,
                        &params,
                    )
                    .values
                };
                assert_eq!(
                    metrics(&kept.trace_points()),
                    metrics(&window),
                    "shot at {shot_us}"
                );
            }
        }
    }
}

#[test]
fn nfr_rel_002_kept_samples_include_both_window_edges() {
    let point = |t_us: i64| TracePoint {
        x_mm: 1.0,
        y_mm: 2.0,
        t_us,
        seq: 9,
        break_before: false,
        interpolated_join: true,
    };
    let points = [
        point(999_999),
        point(1_000_000),
        point(3_000_000),
        point(3_000_001),
    ];
    let kept = KeptSamples::keep(&points, 1_000_000, 3_000_000);
    let times: Vec<i64> = kept.points.iter().map(|p| kept.t_us(p)).collect();
    assert_eq!(times, [1_000_000, 3_000_000]);
    assert_eq!(kept.points[0].dt_us, -2_000_000);
    assert_eq!(std::mem::size_of::<crate::trace::KeptPoint>(), 24);
}
