//! The trace of a frame as one array of numbers (NFR-PERF-015).
//!
//! The target view draws the trace for each frame. As JSON, a trace of 15 s
//! has 0.4 MB, and the browser used most of its time to write and read this
//! text. [`PackedTrace`] gives the segments as one `Float64Array` and the
//! other values as a short JSON object.

use oosst_core::trace::{TraceRender, TraceSegment};
use wasm_bindgen::prelude::*;

/// The numbers of one segment: x, y and time (µs) of the start and of the
/// end, the index of the start colour and of the end colour in `colors`,
/// and 1 for an interpolated segment.
pub const SEGMENT_STRIDE: usize = 9;

/// A rendered trace for one frame.
#[wasm_bindgen]
pub struct PackedTrace {
    state: String,
    segments: Vec<f64>,
    ghost: Vec<f64>,
}

/// The index of `color` in `colors`. A trace has few different colours next
/// to each other, so the search starts at the colour of the last call.
fn color_index(colors: &mut Vec<String>, last: &mut usize, color: &str) -> f64 {
    if colors.get(*last).is_none_or(|known| known != color) {
        *last = colors
            .iter()
            .position(|known| known == color)
            .unwrap_or_else(|| {
                colors.push(color.to_owned());
                colors.len() - 1
            });
    }
    *last as f64
}

fn pack(segments: &[TraceSegment], colors: &mut Vec<String>) -> Vec<f64> {
    let mut numbers = Vec::with_capacity(segments.len() * SEGMENT_STRIDE);
    let (mut start, mut end) = (0, 0);
    for segment in segments {
        numbers.extend_from_slice(&[
            segment.from.x_mm,
            segment.from.y_mm,
            segment.from.t_us as f64,
            segment.to.x_mm,
            segment.to.y_mm,
            segment.to.t_us as f64,
            color_index(colors, &mut start, &segment.color),
            color_index(colors, &mut end, &segment.end_color),
            f64::from(u8::from(segment.interpolated)),
        ]);
    }
    numbers
}

impl PackedTrace {
    pub(crate) fn new(mut render: TraceRender) -> Result<Self, String> {
        let mut colors = Vec::new();
        let segments = pack(&std::mem::take(&mut render.segments), &mut colors);
        let ghost = pack(&std::mem::take(&mut render.ghost_segments), &mut colors);
        let mut state = serde_json::to_value(&render).map_err(|error| error.to_string())?;
        state["colors"] = colors.into();
        Ok(Self {
            state: state.to_string(),
            segments,
            ghost,
        })
    }
}

#[wasm_bindgen]
impl PackedTrace {
    /// The render without its segments, and `colors`: the list that the
    /// colour indexes of the segments point to.
    pub fn state_json(&self) -> String {
        self.state.clone()
    }
    /// The segments, [`SEGMENT_STRIDE`] numbers each.
    pub fn segments(&self) -> Vec<f64> {
        self.segments.clone()
    }
    /// The segments of the previous trace.
    pub fn ghost_segments(&self) -> Vec<f64> {
        self.ghost.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oosst_core::trace::LiveTrace;

    #[test]
    fn nfr_perf_015_packed_trace_has_each_value_of_the_render() {
        let mut trace = LiveTrace::default();
        // One sample is missing before 40 ms, and the path breaks at 200 ms.
        for (index, t_us) in [0, 10_000, 20_000, 40_000, 200_000, 210_000]
            .into_iter()
            .enumerate()
        {
            trace.push(index as f64 / 3.0, -0.1, t_us, index as u64 + 1);
        }
        trace.shot(35_000);
        let render = trace.render();
        let packed = PackedTrace::new(trace.render()).expect("packed");
        let state: serde_json::Value = serde_json::from_str(&packed.state_json()).expect("JSON");
        assert_eq!(state["points"], 6);
        assert_eq!(state["shot_t_us"], 35_000);
        assert_eq!(state["segments"], serde_json::json!([]));
        let segments = packed.segments();
        assert_eq!(segments.len(), render.segments.len() * SEGMENT_STRIDE);
        assert!(render.segments.iter().any(|segment| segment.interpolated));
        let (rows, _) = segments.as_chunks::<SEGMENT_STRIDE>();
        for (numbers, segment) in rows.iter().zip(&render.segments) {
            assert_eq!(
                numbers[..6],
                [
                    segment.from.x_mm,
                    segment.from.y_mm,
                    segment.from.t_us as f64,
                    segment.to.x_mm,
                    segment.to.y_mm,
                    segment.to.t_us as f64,
                ]
            );
            let color = |at: usize| state["colors"][numbers[at] as usize].as_str();
            assert_eq!(color(6), Some(segment.color.as_str()));
            assert_eq!(color(7), Some(segment.end_color.as_str()));
            assert_eq!(numbers[8] == 1.0, segment.interpolated);
        }
        assert!(packed.ghost_segments().is_empty());
    }
}
