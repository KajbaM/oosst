//! The aim samples that the station keeps for each shot (NFR-REL-002).

use super::TracePoint;

/// A kept aim sample of a shot: only the fields that the metrics read, with
/// the time as an offset from the shot time. 24 bytes; a `TracePoint` has
/// 40 (NFR-REL-002, OpenSpec change `shot-work-flat` design D7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeptPoint {
    pub x_mm: f64,
    pub y_mm: f64,
    /// `t_us` − shot time.
    pub dt_us: i32,
    pub break_before: bool,
}

/// The kept samples of one shot (D7).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeptSamples {
    pub shot_us: i64,
    pub points: Vec<KeptPoint>,
}

impl KeptSamples {
    /// The samples of `points` in [`from_us`, `shot_us`], in a vector of
    /// the exact size. The window is at most a few seconds, so each offset
    /// fits in an `i32`.
    pub fn keep(points: &[TracePoint], from_us: i64, shot_us: i64) -> Self {
        let in_window = |point: &&TracePoint| (from_us..=shot_us).contains(&point.t_us);
        let mut kept = Vec::with_capacity(points.iter().filter(in_window).count());
        kept.extend(points.iter().filter(in_window).filter_map(|point| {
            Some(KeptPoint {
                x_mm: point.x_mm,
                y_mm: point.y_mm,
                dt_us: i32::try_from(point.t_us - shot_us).ok()?,
                break_before: point.break_before,
            })
        }));
        Self {
            shot_us,
            points: kept,
        }
    }

    /// The absolute time of `point`.
    pub fn t_us(&self, point: &KeptPoint) -> i64 {
        self.shot_us + i64::from(point.dt_us)
    }

    /// The samples as trace points for the metrics. `seq` is 0 and
    /// `interpolated_join` is false: the metrics do not read them.
    pub fn trace_points(&self) -> Vec<TracePoint> {
        self.points
            .iter()
            .map(|point| TracePoint {
                x_mm: point.x_mm,
                y_mm: point.y_mm,
                t_us: self.t_us(point),
                seq: 0,
                break_before: point.break_before,
                interpolated_join: false,
            })
            .collect()
    }
}
