//! The drawn form of a trace: its segments, colours and legend
//! (FR-LIVE-002, FR-PAR-002).

use super::{LiveTrace, TracePoint};
use crate::settings::Smoothing;
use crate::time_colors::TimeColorModel;
use serde::Serialize;

#[derive(Serialize)]
pub struct TraceSegment {
    pub from: TracePoint,
    pub to: TracePoint,
    pub color: String,
    pub end_color: String,
    /// The segment bridges missing samples (a gap shorter than the gap
    /// break, docs/08 §6.3): views draw it dashed (`display.show_interpolated`).
    pub interpolated: bool,
}

#[derive(Clone, Serialize)]
pub struct LegendEntry {
    pub label: String,
    pub color: String,
}

impl LegendEntry {
    pub fn new(label: impl Into<String>, color: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            color: color.into(),
        }
    }
}

/// A continuous colour scale legend (speed colouring, FR-LIVE-002): the
/// colour stops over `[0, max]` and "nice" labelled ticks.
#[derive(Clone, Serialize)]
pub struct GradientLegend {
    pub title: String,
    pub unit: String,
    pub max: f64,
    pub stops: Vec<GradientStop>,
    pub ticks: Vec<GradientTick>,
}

#[derive(Clone, Serialize)]
pub struct GradientStop {
    pub offset: f64,
    pub color: String,
}

#[derive(Clone, Serialize)]
pub struct GradientTick {
    pub value: f64,
    pub offset: f64,
    pub label: String,
}

#[derive(Serialize)]
pub struct TraceRender {
    pub ghost_shot_t_us: Option<i64>,
    pub outside_elapsed_us: i64,
    pub outside_required_us: i64,
    pub canvas_half_width_mm: f64,
    pub canvas_half_height_mm: f64,
    pub finished: bool,
    pub phase: &'static str,
    pub ghost_segments: Vec<TraceSegment>,
    pub ghost_points: usize,
    pub segments: Vec<TraceSegment>,
    pub points: usize,
    pub first_t_us: Option<i64>,
    pub last_t_us: Option<i64>,
    pub shot_t_us: Option<i64>,
    pub head: Option<TracePoint>,
    pub head_color: String,
    pub legend: Vec<LegendEntry>,
    /// Continuous legend when the trace uses a colour scale.
    pub gradient: Option<GradientLegend>,
    /// Control interval C (µs): the start of the yellow time band.
    pub control_us: i64,
    /// The drawn aim point is inside the 10.0 zone while the trace is
    /// live and `display.on_target_glow` is on (FR-LIVE-002, docs/13 §5.1).
    /// Only [`crate::display::style_trace_with`] sets it.
    pub on_target: bool,
}

/// Default control interval C (`metrics.control_time_ms`) in µs.
pub(super) fn default_control_us() -> i64 {
    i64::from(crate::metrics::default_control_ms()) * 1000
}

pub fn time_color(t_us: i64, shot_t_us: Option<i64>) -> String {
    time_color_with(t_us, shot_t_us, default_control_us())
}

/// Time colour of the preset "OOSST default" with the yellow band starting
/// at the control interval C (`control_us`) before the shot (FR-LIVE-002,
/// FR-PAR-002, docs/13).
pub fn time_color_with(t_us: i64, shot_t_us: Option<i64>, control_us: i64) -> String {
    TimeColorModel::preset(control_us)
        .color_at(t_us, shot_t_us)
        .to_owned()
}

/// The span range (µs, exclusive start, inclusive end) of a connected
/// segment that bridges missing samples: longer than 1.5 × the median
/// sample interval (at least one sample is missing) and not longer than
/// `trace.interp_max_ms`. The limit comes from the same
/// [`crate::geometry::InterpolationLimits`] as the tracker's
/// `interpolated_join` and the metric fill (docs/08 §6.3, FR-DET-010).
/// `None` when the trace has no connected pair.
pub fn interpolated_span_us(points: impl Iterator<Item = TracePoint>) -> Option<(i64, i64)> {
    let mut previous: Option<TracePoint> = None;
    let mut intervals = Vec::new();
    for point in points {
        if let Some(start) = previous.filter(|_| !point.break_before) {
            let interval = point.t_us.saturating_sub(start.t_us);
            if interval > 0 {
                intervals.push(interval);
            }
        }
        previous = Some(point);
    }
    if intervals.is_empty() {
        return None;
    }
    intervals.sort_unstable();
    let period = intervals[intervals.len() / 2];
    let limits = crate::geometry::InterpolationLimits::resolve(
        &crate::settings::TraceSettings::default(),
        period,
    )
    .ok()?;
    Some((period.saturating_mul(3) / 2, limits.interp_max_us))
}

impl LiveTrace {
    pub fn render(&self) -> TraceRender {
        self.render_with(&TimeColorModel::preset(self.control_us()), Smoothing::Off)
    }

    /// Renders the trace with a time colour model (FR-PAR-002) and the
    /// display smoothing (FR-DET-011). Smoothing changes only the drawn
    /// points; the stored samples stay raw.
    pub fn render_with(&self, colors: &TimeColorModel, smoothing: Smoothing) -> TraceRender {
        let color_at = |t_us: i64| colors.color_at(t_us, self.shot_t_us).to_owned();
        let raw: Vec<TracePoint> = self.points.iter().copied().collect();
        let points = match smoothing {
            Smoothing::Off => raw,
            Smoothing::OneEuro => crate::smoothing::one_euro(&raw),
        };
        let boundaries = colors.boundaries();
        let bridged = interpolated_span_us(points.iter().copied());
        let mut segments = Vec::new();
        let mut previous: Option<TracePoint> = None;
        for point in points.iter().copied() {
            if let Some(start) = previous.filter(|_| !point.break_before) {
                let span = point.t_us.saturating_sub(start.t_us);
                let interpolated = point.interpolated_join
                    || bridged.is_some_and(|(above, up_to)| span > above && span <= up_to);
                let mut from = start;
                if let Some(shot) = self.shot_t_us {
                    for boundary in &boundaries {
                        let at = shot.saturating_add(*boundary);
                        if start.t_us < at && at < point.t_us {
                            let fraction =
                                (at - start.t_us) as f64 / (point.t_us - start.t_us) as f64;
                            let to = TracePoint {
                                x_mm: start.x_mm + (point.x_mm - start.x_mm) * fraction,
                                y_mm: start.y_mm + (point.y_mm - start.y_mm) * fraction,
                                t_us: at,
                                ..point
                            };
                            segments.push(TraceSegment {
                                from,
                                to,
                                color: color_at(from.t_us),
                                end_color: color_at(from.t_us),
                                interpolated,
                            });
                            from = to;
                        }
                    }
                }
                segments.push(TraceSegment {
                    from,
                    to: point,
                    color: color_at(from.t_us),
                    end_color: color_at(from.t_us),
                    interpolated,
                });
            }
            previous = Some(point);
        }
        TraceRender {
            ghost_segments: self.ghost.as_ref().map_or_else(Vec::new, |ghost| {
                ghost.render_with(colors, smoothing).segments
            }),
            segments,
            head: points.last().copied(),
            ..self.state_with(colors)
        }
    }

    /// The render without its segments: the phase, the times and the counts
    /// of the trace (NFR-PERF-015). The head is the raw newest sample.
    pub fn render_state(&self) -> TraceRender {
        self.state_with(&TimeColorModel::preset(self.control_us()))
    }

    fn state_with(&self, colors: &TimeColorModel) -> TraceRender {
        TraceRender {
            ghost_shot_t_us: self.ghost.as_ref().and_then(|ghost| ghost.shot_t_us),
            outside_elapsed_us: self
                .outside_since
                .map_or(0, |start| self.clock_us.saturating_sub(start)),
            outside_required_us: self.outside_required_us(),
            canvas_half_width_mm: self.canvas_half_width,
            canvas_half_height_mm: self.canvas_half_height,
            finished: self.finished,
            phase: if self.points.is_empty() {
                "idle"
            } else if self.outside_since.is_some() && !self.left_target {
                "outside_dwell"
            } else if self.finished && self.shot_t_us.is_some() {
                if self.left_target {
                    "waiting_for_return"
                } else if self.outside_since.is_some() {
                    "outside_dwell"
                } else {
                    "waiting_for_exit"
                }
            } else if self.finished {
                "held"
            } else {
                "tracking"
            },
            ghost_segments: Vec::new(),
            ghost_points: self.ghost.as_ref().map_or(0, |ghost| ghost.points.len()),
            segments: Vec::new(),
            points: self.points.len(),
            first_t_us: self.points.front().map(|point| point.t_us),
            last_t_us: self.points.back().map(|point| point.t_us),
            shot_t_us: self.shot_t_us,
            head: self.points.back().copied(),
            head_color: colors
                .color_at(
                    self.points.back().map_or(0, |point| point.t_us),
                    self.shot_t_us,
                )
                .to_owned(),
            legend: colors.legend(),
            gradient: None,
            control_us: self.control_us(),
            on_target: false,
        }
    }

    pub fn render_at(&self, playhead_us: i64) -> TraceRender {
        self.render_at_with(
            &TimeColorModel::preset(self.control_us()),
            Smoothing::Off,
            playhead_us,
        )
    }

    /// [`Self::render_with`] up to the replay playhead.
    pub fn render_at_with(
        &self,
        colors: &TimeColorModel,
        smoothing: Smoothing,
        playhead_us: i64,
    ) -> TraceRender {
        let mut render = self.render_with(colors, smoothing);
        render.segments.retain_mut(|segment| {
            if segment.from.t_us > playhead_us {
                return false;
            }
            if segment.to.t_us > playhead_us && segment.to.t_us > segment.from.t_us {
                let fraction = (playhead_us - segment.from.t_us) as f64
                    / (segment.to.t_us - segment.from.t_us) as f64;
                segment.to.x_mm =
                    segment.from.x_mm + (segment.to.x_mm - segment.from.x_mm) * fraction;
                segment.to.y_mm =
                    segment.from.y_mm + (segment.to.y_mm - segment.from.y_mm) * fraction;
                segment.to.t_us = playhead_us;
            }
            true
        });
        render.head = render
            .segments
            .last()
            .map(|segment| segment.to)
            .or_else(|| {
                self.points
                    .front()
                    .copied()
                    .filter(|point| point.t_us <= playhead_us)
            });
        render.head_color = colors.color_at(playhead_us, self.shot_t_us).to_owned();
        render
    }
}
