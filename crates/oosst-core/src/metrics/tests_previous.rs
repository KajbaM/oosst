//! The previous shot of `interval_s` (FR-MET-002, docs/11 §2, Q-MET-5).

use super::*;
use crate::trace::TracePoint;

#[test]
fn fr_met_002_previous_shot_is_the_latest_counted_shot() {
    // (time, counts in the results): shot 2 is deleted, shot 4 excluded.
    let shots = [
        (1_000_000, true),
        (2_000_000, false),
        (3_000_000, true),
        (4_000_000, false),
        (5_000_000, true),
    ];
    assert_eq!(previous_shot_us(shots, 5_000_000), Some(3_000_000));
    assert_eq!(previous_shot_us(shots, 3_000_000), Some(1_000_000));
    // The order of the shots does not matter (a promoted late shot).
    let mut reversed = shots;
    reversed.reverse();
    assert_eq!(previous_shot_us(reversed, 5_000_000), Some(3_000_000));
    // A shot at the same time is not before the shot.
    assert_eq!(previous_shot_us(shots, 1_000_000), None);
    assert_eq!(previous_shot_us([], 1_000_000), None);
    assert_eq!(previous_shot_us([(1_000_000, false)], 2_000_000), None);
}

/// One trace with two shots (FR-TRK-006, docs/11 §2.1): the metrics of the
/// second shot use only the samples after the first shot.
#[test]
fn fr_trk_006_metrics_start_after_the_previous_shot() {
    let sample = |k: i64| TracePoint {
        // Far away up to the first shot at 2 s, then at the centre.
        x_mm: if k <= 200 { 20.0 } else { 0.0 },
        y_mm: 0.0,
        t_us: k * 10_000,
        seq: k as u64 + 1,
        break_before: k == 0,
        interpolated_join: false,
    };
    let points: Vec<TracePoint> = (0..=250).map(sample).collect();
    let target: Target = serde_json::from_str(include_str!(
        "../../../../data/targets/issf_10m_air_rifle.json"
    ))
    .expect("target");
    let shot = AnalysisShot {
        x_mm: 0.0,
        y_mm: 0.0,
        score_int: 10,
        score_tenths: 109,
        inner_ten: true,
        counted_int: None,
        counted_tenths: None,
    };
    let of = |previous| {
        let params = MetricParams::default();
        shot_metrics(
            &points,
            &target,
            &shot,
            2_500_000,
            previous,
            (0.0, 0.0),
            &params,
        )
    };
    let second = of(Some(2_000_000));
    assert_eq!(second.number("aiming_time_s"), Some(0.49));
    assert_eq!(second.number("interval_s"), Some(0.5));
    assert_eq!(second.number("p10_0"), Some(100.0));
    let alone = of(None);
    assert_eq!(alone.number("aiming_time_s"), Some(2.5));
    assert!(alone.number("p10_0") < Some(60.0));
}
