//! Optional display smoothing of the trace (FR-DET-011, docs/08 §6.5).
//!
//! `display.smoothing = one_euro` draws the trace through a One-Euro
//! filter. The filter changes only the drawn polyline. The recorded
//! samples, the scores and the metrics always use the raw positions.

use crate::trace::TracePoint;

/// Minimum cutoff frequency of the One-Euro filter, in Hz (docs/08 §6.5).
pub const ONE_EURO_MIN_CUTOFF_HZ: f64 = 8.0;
/// Speed coefficient β of the One-Euro filter, in Hz per mm/s (docs/08 §6.5).
pub const ONE_EURO_BETA: f64 = 0.02;
/// Cutoff frequency of the speed estimate, in Hz (Casiez et al. 2012).
pub const ONE_EURO_DERIVATIVE_CUTOFF_HZ: f64 = 1.0;

/// Smoothing factor of a first-order low-pass filter.
fn alpha(cutoff_hz: f64, dt_s: f64) -> f64 {
    let tau = 1.0 / (2.0 * core::f64::consts::PI * cutoff_hz);
    1.0 / (1.0 + tau / dt_s)
}

#[derive(Clone, Copy)]
struct State {
    x_mm: f64,
    y_mm: f64,
    vx_mm_s: f64,
    vy_mm_s: f64,
    t_us: i64,
}

/// The One-Euro filtered copy of `points` (FR-DET-011). The filter starts
/// again at each path break and at a time that does not increase. The
/// filter is causal: a new sample does not change the earlier outputs, so
/// the live trace layer can append segments.
pub fn one_euro(points: &[TracePoint]) -> Vec<TracePoint> {
    let mut state: Option<State> = None;
    points
        .iter()
        .map(|point| {
            let next = match state.filter(|last| !point.break_before && point.t_us > last.t_us) {
                None => State {
                    x_mm: point.x_mm,
                    y_mm: point.y_mm,
                    vx_mm_s: 0.0,
                    vy_mm_s: 0.0,
                    t_us: point.t_us,
                },
                Some(last) => {
                    let dt_s = (point.t_us - last.t_us) as f64 / 1_000_000.0;
                    let speed_alpha = alpha(ONE_EURO_DERIVATIVE_CUTOFF_HZ, dt_s);
                    let raw_vx = (point.x_mm - last.x_mm) / dt_s;
                    let raw_vy = (point.y_mm - last.y_mm) / dt_s;
                    let vx_mm_s = last.vx_mm_s + speed_alpha * (raw_vx - last.vx_mm_s);
                    let vy_mm_s = last.vy_mm_s + speed_alpha * (raw_vy - last.vy_mm_s);
                    let cutoff =
                        ONE_EURO_MIN_CUTOFF_HZ + ONE_EURO_BETA * libm::hypot(vx_mm_s, vy_mm_s);
                    let position_alpha = alpha(cutoff, dt_s);
                    State {
                        x_mm: last.x_mm + position_alpha * (point.x_mm - last.x_mm),
                        y_mm: last.y_mm + position_alpha * (point.y_mm - last.y_mm),
                        vx_mm_s,
                        vy_mm_s,
                        t_us: point.t_us,
                    }
                }
            };
            state = Some(next);
            TracePoint {
                x_mm: next.x_mm,
                y_mm: next.y_mm,
                ..*point
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Smoothing;
    use crate::time_colors::TimeColorModel;
    use crate::trace::LiveTrace;

    /// 100 Hz samples with a hold drift and a fast tremor, and a 60 ms
    /// dropout after sample 80 (a path break).
    fn samples() -> Vec<(f64, f64, i64)> {
        (0..160_i64)
            .filter(|index| !(81..=85).contains(index))
            .map(|index| {
                let k = index as f64;
                (
                    3.0 * libm::sin(k * 0.05) + 0.4 * libm::sin(k * 1.7),
                    -2.0 * libm::cos(k * 0.07) + 0.3 * libm::cos(k * 2.3),
                    index * 10_000,
                )
            })
            .collect()
    }

    fn trace() -> LiveTrace {
        let mut trace = LiveTrace::default();
        for (index, (x_mm, y_mm, t_us)) in samples().into_iter().enumerate() {
            trace.push(x_mm, y_mm, t_us, index as u64 + 1);
        }
        trace
    }

    /// The polyline vertices of rendered segments, with a new run at each break.
    fn vertices(trace: &LiveTrace, smoothing: Smoothing) -> Vec<(f64, f64, i64)> {
        let render = trace.render_with(&TimeColorModel::preset(false, 1_000_000), smoothing);
        let mut out: Vec<(f64, f64, i64)> = Vec::new();
        for segment in &render.segments {
            let from = (segment.from.x_mm, segment.from.y_mm, segment.from.t_us);
            if out.last() != Some(&from) {
                out.push(from);
            }
            out.push((segment.to.x_mm, segment.to.y_mm, segment.to.t_us));
        }
        out
    }

    #[test]
    fn fr_det_011_one_euro_smooths_the_drawn_trace_only() {
        let trace = trace();
        let raw: Vec<(f64, f64, i64)> = trace
            .points()
            .iter()
            .map(|point| (point.x_mm, point.y_mm, point.t_us))
            .collect();
        let smoothed: Vec<(f64, f64, i64)> = one_euro(&trace.points())
            .iter()
            .map(|point| (point.x_mm, point.y_mm, point.t_us))
            .collect();
        assert_eq!(vertices(&trace, Smoothing::OneEuro), smoothed);
        assert_eq!(vertices(&trace, Smoothing::Off), raw);
        // The raw samples stay unchanged after a smoothed render.
        let after: Vec<(f64, f64, i64)> = trace
            .points()
            .iter()
            .map(|point| (point.x_mm, point.y_mm, point.t_us))
            .collect();
        assert_eq!(after, raw);
        // The filter removes most of the fast tremor.
        let roughness = |path: &[(f64, f64, i64)]| -> f64 {
            path.windows(3)
                .map(|w| (w[0].0 - 2.0 * w[1].0 + w[2].0).abs())
                .sum()
        };
        assert!(roughness(&smoothed) < 0.5 * roughness(&raw));
        // The filter starts again at the break: the first sample after it stays raw.
        let index = raw
            .iter()
            .position(|point| point.2 == 860_000)
            .expect("break");
        assert_eq!(smoothed[index], raw[index]);
        assert_ne!(smoothed[index - 1], raw[index - 1]);
    }

    #[test]
    fn fr_det_011_one_euro_is_causal() {
        let points = trace().points();
        let whole = one_euro(&points);
        let prefix = one_euro(&points[..40]);
        for (a, b) in prefix.iter().zip(&whole) {
            assert_eq!((a.x_mm, a.y_mm), (b.x_mm, b.y_mm));
        }
    }

    /// The web test `traceSmoothing.test.ts` compares the WASM output with
    /// this core output. Run with `OOSST_BLESS=1` to write the fixture again.
    #[test]
    fn fr_det_011_web_fixture_matches_the_core() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../testdata/display/trace_smoothing.json"
        );
        let trace = trace();
        // One sample per line keeps the fixture short and easy to compare.
        let rows = |rows: &[(f64, f64, i64)]| {
            rows.iter()
                .map(|row| format!("    {}", serde_json::json!([row.0, row.1, row.2])))
                .collect::<Vec<_>>()
                .join(",\n")
        };
        let text = format!(
            "{{\n  \"comment\": \"Generated by oosst-core smoothing.rs (FR-DET-011). Do not edit.\",\n  \"samples\": [\n{}\n  ],\n  \"smoothed\": [\n{}\n  ]\n}}\n",
            rows(&samples()),
            rows(&vertices(&trace, Smoothing::OneEuro)),
        );
        if std::env::var_os("OOSST_BLESS").is_some() {
            std::fs::write(path, &text).expect("write fixture");
        }
        let stored = std::fs::read_to_string(path).expect("read fixture");
        assert_eq!(stored, text, "run with OOSST_BLESS=1 to update {path}");
    }
}
