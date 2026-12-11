//! The part of the centres that the centre analyzers read (NFR-REL-002,
//! OpenSpec change `shot-work-flat` design D2).

use super::{center_metrics, MetricParams, ShotCenters};
use crate::analysis::AnalysisShot;
use crate::settings::{DaMode, TenACenter};
use crate::trace::TracePoint;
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
