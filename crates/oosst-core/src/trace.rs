use crate::settings::Smoothing;
use crate::time_colors::TimeColorModel;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Follow-through recorded after a shot (`trace.post_shot_ms`), in µs.
pub fn post_shot_us() -> i64 {
    i64::from(crate::settings::TraceSettings::default().post_shot_ms) * 1000
}
const MAX_POINTS: usize = 20_000;
/// A full trace drops this many of its oldest samples at once. The view
/// draws the complete trace again after each drop, so a drop for each new
/// sample would make it draw 20 000 segments in each frame (NFR-PERF-015).
const DROP_POINTS: usize = 1_000;
/// The shortest loss that ends a trace without a shot. The decision of a
/// shot comes 60 to 110 ms after the shot (docs/09 §5). A loss that starts
/// right after the shot must not end the trace before this decision, also
/// when `trace.outside_hold_ms` is short (FR-TRK-002, docs/08 §7).
pub const SHOT_DECISION_US: i64 = 300_000;

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(default)]
pub struct TraceSettings {
    pub outside_hold_ms: u32,
}

/// Default and range come from `trace.outside_hold_ms` in the settings
/// schema (A3).
impl Default for TraceSettings {
    fn default() -> Self {
        Self {
            outside_hold_ms: crate::settings::TraceSettings::default().outside_hold_ms,
        }
    }
}

impl TraceSettings {
    pub fn validate(&self) -> Result<(), String> {
        crate::settings::Settings::validate_leaf(
            "trace.outside_hold_ms",
            &serde_json::json!(self.outside_hold_ms),
        )
        .map_err(|e| e.to_string())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct TracePoint {
    pub x_mm: f64,
    pub y_mm: f64,
    pub t_us: i64,
    pub seq: u64,
    pub break_before: bool,
    /// The tracker joined this point to the previous point across a short
    /// gap (live `aim` flag `INTERP_JOIN`, FR-DET-010, docs/08 §6.3). Views
    /// draw that join dashed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interpolated_join: bool,
}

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

/// Aim samples inside the canvas while the trace is held after the
/// post-shot window (FR-TRK-002, docs/08 §7). They are recorded but not
/// drawn. `start_us` is the time of the first sample of the run.
#[derive(Clone)]
pub struct HeldRun {
    pub start_us: i64,
    pub points: VecDeque<TracePoint>,
}

#[derive(Default)]
pub struct LiveTrace {
    episode_start_us: Option<i64>,
    canvas_half_width: f64,
    canvas_half_height: f64,
    settings: TraceSettings,
    outside_since: Option<i64>,
    currently_outside: bool,
    clock_us: i64,
    finished: bool,
    left_target: bool,
    last_input: Option<(i64, u64)>,
    ghost: Option<Box<LiveTrace>>,
    points: VecDeque<TracePoint>,
    intervals: VecDeque<i64>,
    shot_t_us: Option<i64>,
    /// In a rapid-fire window with shots left: the trace accepts more shots
    /// up to this time (FR-TRK-006). `None` = one shot for each trace.
    more_shots_until_us: Option<i64>,
    end_pending: bool,
    break_pending: bool,
    /// Explicit `trace.gap_break_ms` in µs; `None` = auto from the observed
    /// sample interval.
    gap_break_us: Option<i64>,
    /// Control interval C in µs (`metrics.control_time_ms`); `None` = 1 s.
    control_us: Option<i64>,
    /// The held runs since the hold started, oldest first.
    held_runs: Vec<HeldRun>,
    /// `trace.trace_gap_ms` in µs: a longer gap between held samples
    /// starts a new held run. `None` = the schema default.
    trace_gap_us: Option<i64>,
}

/// Default control interval C (`metrics.control_time_ms`) in µs.
fn default_control_us() -> i64 {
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
    pub fn episode_start_us(&self) -> Option<i64> {
        self.episode_start_us
    }
    pub fn latest_point(&self) -> Option<TracePoint> {
        self.points.back().copied()
    }
    /// The current trace's samples in time order.
    pub fn points(&self) -> Vec<TracePoint> {
        self.points.iter().copied().collect()
    }
    /// Time of the shot that ended the current trace, if any.
    pub fn shot_t_us(&self) -> Option<i64> {
        self.shot_t_us
    }
    /// The time up to which this trace accepts one more shot (FR-TRK-006).
    pub fn more_shots_until_us(&self) -> Option<i64> {
        self.more_shots_until_us
    }
    /// True when the trace has a shot, its post-shot window has ended and
    /// the re-arm rule has not released it (FR-TRK-002, docs/08 §7).
    pub fn is_held(&self) -> bool {
        self.finished && self.shot_t_us.is_some() && !self.left_target
    }
    /// The held runs since the hold started, oldest first.
    pub fn held_runs(&self) -> &[HeldRun] {
        &self.held_runs
    }
    /// Sets `trace.trace_gap_ms` (µs) for the held runs; `None` restores
    /// the schema default.
    pub fn set_trace_gap_us(&mut self, trace_gap_us: Option<i64>) {
        self.trace_gap_us = trace_gap_us.filter(|gap| *gap > 0);
    }
    /// Control interval C used for the time colours (µs).
    pub fn control_us(&self) -> i64 {
        self.control_us.unwrap_or_else(default_control_us)
    }
    /// Sets the control interval C (`metrics.control_time_ms`, validated
    /// against the schema range) used for the yellow time band.
    pub fn set_control_ms(&mut self, control_ms: u32) -> Result<(), String> {
        crate::metrics::MetricParams::default().with_control_ms(control_ms)?;
        self.control_us = Some(i64::from(control_ms) * 1000);
        Ok(())
    }

    pub fn load_recorded(
        &mut self,
        points: Vec<TracePoint>,
        shot_us: i64,
    ) -> Result<(), &'static str> {
        if shot_us < 0 {
            return Err("Invalid recorded trace");
        }
        self.load(points, Some(shot_us))
    }

    /// Loads a recorded non-shot episode (FR-REP-005, docs/13 §6.1): a
    /// finished trace without a shot.
    pub fn load_recorded_episode(&mut self, points: Vec<TracePoint>) -> Result<(), &'static str> {
        self.load(points, None)
    }

    fn load(&mut self, points: Vec<TracePoint>, shot_us: Option<i64>) -> Result<(), &'static str> {
        if points
            .iter()
            .any(|point| !point.x_mm.is_finite() || !point.y_mm.is_finite() || point.t_us < 0)
            || points
                .windows(2)
                .any(|pair| pair[1].t_us < pair[0].t_us || pair[1].seq <= pair[0].seq)
        {
            return Err("Invalid recorded trace");
        }
        self.reset();
        self.episode_start_us = points.first().map(|point| point.t_us);
        self.points = points
            .into_iter()
            .rev()
            .take(MAX_POINTS)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        self.shot_t_us = shot_us;
        self.finished = true;
        self.last_input = self.points.back().map(|point| (point.t_us, point.seq));
        Ok(())
    }
    pub fn set_target_radius(&mut self, radius: f64) {
        if radius.is_finite() && radius > 0.0 {
            self.set_canvas_bounds(radius, radius);
        }
    }

    pub fn configure_target(&mut self, target: &crate::Target) {
        let half_extent = target
            .rings
            .iter()
            .map(|ring| ring.diameter_mm / 2.0)
            .fold(0.0, f64::max)
            * 800.0
            / 520.0;
        self.set_canvas_bounds(half_extent, half_extent);
    }

    pub fn set_canvas_bounds(&mut self, half_width: f64, half_height: f64) {
        if half_width.is_finite()
            && half_height.is_finite()
            && half_width > 0.0
            && half_height > 0.0
        {
            self.canvas_half_width = half_width;
            self.canvas_half_height = half_height;
        }
    }

    /// Sets an explicit gap-break time (`trace.gap_break_ms`); `None`
    /// restores the automatic rule. Gaps up to this long are bridged.
    pub fn set_gap_break_us(&mut self, gap_break_us: Option<i64>) {
        self.gap_break_us = gap_break_us.filter(|gap| *gap > 0);
    }

    pub fn set_settings(&mut self, settings: TraceSettings) -> Result<(), String> {
        settings.validate()?;
        if self.settings.outside_hold_ms != settings.outside_hold_ms {
            self.outside_since = self.outside_since.map(|_| self.clock_us);
            self.left_target = false;
        }
        self.settings = settings;
        Ok(())
    }

    pub fn reset(&mut self) {
        let bounds = (self.canvas_half_width, self.canvas_half_height);
        let settings = self.settings;
        let (control, gap) = (self.control_us, self.gap_break_us);
        let trace_gap = self.trace_gap_us;
        *self = Self::default();
        self.canvas_half_width = bounds.0;
        self.canvas_half_height = bounds.1;
        self.settings = settings;
        self.control_us = control;
        self.gap_break_us = gap;
        self.trace_gap_us = trace_gap;
    }

    pub fn end_episode(&mut self) {
        self.finished = true;
        self.ghost = None;
        self.end_pending = self.shot_t_us.is_none();
    }

    pub fn observe_absence(&mut self, t_us: i64) {
        if !self.points.is_empty() && self.shot_t_us.is_none_or(|shot| t_us >= shot) {
            self.outside_since.get_or_insert(t_us);
            self.currently_outside = true;
        }
        self.advance(t_us);
        self.break_path();
    }

    pub fn advance(&mut self, t_us: i64) {
        self.clock_us = self.clock_us.max(t_us);
        if self
            .outside_since
            .is_some_and(|start| t_us.saturating_sub(start) >= self.outside_required_us())
        {
            self.left_target = true;
            if self.shot_t_us.is_none() && self.currently_outside && !self.points.is_empty() {
                self.end_episode();
            }
        }
        if self
            .shot_t_us
            .is_some_and(|shot| t_us > shot.saturating_add(post_shot_us()))
            && (self.left_target || self.more_shots_until_us.is_none_or(|until| t_us > until))
        {
            self.finished = true;
            self.ghost = None;
        }
    }

    /// How long the aim must be away before the trace ends: the setting
    /// `trace.outside_hold_ms`. A trace without a shot also waits for the
    /// decision of a shot from before the loss (FR-TRK-002).
    fn outside_required_us(&self) -> i64 {
        let hold = i64::from(self.settings.outside_hold_ms) * 1000;
        if self.shot_t_us.is_none() {
            hold.max(SHOT_DECISION_US)
        } else {
            hold
        }
    }

    /// True when a shot at `t_us` belongs to this trace: the trace has no
    /// shot yet or expects one more shot in a rapid-fire window (FR-TRK-006),
    /// and the aim was on the target at `t_us`. The decision comes
    /// after the shot, so the aim can be away now: recoil or a camera stall
    /// after `t_us` does not reject the shot (FR-TRK-002, docs/08 §7).
    pub fn can_shoot_at(&self, t_us: i64) -> bool {
        !self.finished
            && (!self.currently_outside || self.outside_since.is_some_and(|start| t_us < start))
            && self.takes_shot_at(t_us)
            && self.points.front().is_some_and(|point| point.t_us <= t_us)
    }

    /// The trace has no shot, or it expects one more shot and `t_us` is
    /// after its last shot (FR-TRK-006).
    fn takes_shot_at(&self, t_us: i64) -> bool {
        self.shot_t_us
            .is_none_or(|shot| self.more_shots_until_us.is_some() && t_us > shot)
    }

    /// True when (x, y) lies outside the whole rectangular target canvas,
    /// the acquisition boundary of docs/08 §7 (false before a target is
    /// configured).
    pub fn outside_canvas(&self, x_mm: f64, y_mm: f64) -> bool {
        self.canvas_half_width > 0.0
            && self.canvas_half_height > 0.0
            && (x_mm.abs() > self.canvas_half_width || y_mm.abs() > self.canvas_half_height)
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    fn start_next(&mut self) {
        let bounds = (self.canvas_half_width, self.canvas_half_height);
        let settings = self.settings;
        let (control, gap) = (self.control_us, self.gap_break_us);
        let trace_gap = self.trace_gap_us;
        let mut previous = std::mem::take(self);
        previous.ghost = None;
        // The re-arm clears the held runs.
        previous.held_runs.clear();
        self.canvas_half_width = bounds.0;
        self.canvas_half_height = bounds.1;
        self.settings = settings;
        self.control_us = control;
        self.gap_break_us = gap;
        self.trace_gap_us = trace_gap;
        if !previous.points.is_empty() {
            self.ghost = Some(Box::new(previous));
        }
    }

    /// Moves the samples at or after `from_us` (all when `None`) by
    /// (dx, dy), including the ghost trace: a zero correction applied
    /// retroactively (FR-CAL-014, `crate::correction`).
    pub fn translate_from(&mut self, dx_mm: f64, dy_mm: f64, from_us: Option<i64>) {
        if !dx_mm.is_finite() || !dy_mm.is_finite() {
            return;
        }
        let held = self
            .held_runs
            .iter_mut()
            .flat_map(|run| run.points.iter_mut());
        for point in self.points.iter_mut().chain(held) {
            if from_us.is_none_or(|from| point.t_us >= from) {
                point.x_mm += dx_mm;
                point.y_mm += dy_mm;
            }
        }
        if let Some(ghost) = self.ghost.as_mut() {
            ghost.translate_from(dx_mm, dy_mm, from_us);
        }
    }

    pub fn break_path(&mut self) {
        self.break_pending = true;
    }

    /// Removes the provisional sample `seq` that the station reclassified
    /// as a spike (`aim.retract`, FR-DET-009, docs/17 §3.5). The path breaks
    /// where it was, as it does for a spike-delayed (rejected) sample.
    /// Returns whether the sample was drawn.
    pub fn retract(&mut self, seq: u64) -> bool {
        let Some(index) = self.points.iter().position(|point| point.seq == seq) else {
            return false;
        };
        self.points.remove(index);
        match self.points.get_mut(index) {
            Some(next) => next.break_before = true,
            None => self.break_pending = true,
        }
        true
    }

    pub fn shot(&mut self, t_us: i64) {
        self.shot_in_window(t_us, None);
    }

    /// A shot at `t_us`. With `more_shots_until_us`, the shot is in a
    /// rapid-fire window with shots left (FR-TRK-006): the trace stays open
    /// up to this time and takes the next shot without a target exit.
    pub fn shot_in_window(&mut self, t_us: i64, more_shots_until_us: Option<i64>) {
        if t_us < 0 || self.points.is_empty() || self.finished {
            return;
        }
        if self.shot_t_us == Some(t_us) && more_shots_until_us.is_some() {
            // The same shot, first known without its window.
            self.more_shots_until_us = more_shots_until_us;
            return;
        }
        if !self.takes_shot_at(t_us) {
            return;
        }
        if self.points.front().is_some_and(|first| t_us < first.t_us) {
            return;
        }
        self.shot_t_us = Some(t_us);
        self.more_shots_until_us = more_shots_until_us;
    }

    pub fn push(&mut self, x_mm: f64, y_mm: f64, t_us: i64, seq: u64) {
        self.push_flagged(x_mm, y_mm, t_us, seq, 0);
    }

    /// [`Self::push`] with the live `aim` flags. The flag
    /// [`crate::vision::flags::INTERP_JOIN`] makes the join to the previous
    /// point an interpolated (dashed) segment (FR-DET-010).
    pub fn push_flagged(&mut self, x_mm: f64, y_mm: f64, t_us: i64, seq: u64, flags: u16) {
        if !x_mm.is_finite() || !y_mm.is_finite() || t_us < 0 {
            return;
        }
        let previous = self.points.back().copied();
        if self
            .last_input
            .is_some_and(|(last_t, last_seq)| t_us < last_t || seq <= last_seq)
        {
            return;
        }
        self.last_input = Some((t_us, seq));
        let outside = self.outside_canvas(x_mm, y_mm);
        self.currently_outside = outside;
        if !self.points.is_empty() && outside {
            self.outside_since.get_or_insert(t_us);
        }
        self.advance(t_us);
        if !outside {
            if let Some(start) = self.outside_since.take() {
                self.left_target = t_us.saturating_sub(start) >= self.outside_required_us();
                if self.left_target && self.shot_t_us.is_none() {
                    self.end_episode();
                }
            }
        }
        if outside && self.shot_t_us.is_none() {
            self.break_path();
            return;
        }
        if self.finished && self.shot_t_us.is_some() {
            if outside {
                self.break_path();
                return;
            }
            if !self.left_target {
                self.push_held(x_mm, y_mm, t_us, seq, flags);
                return;
            }
            self.start_next();
        } else if self.end_pending {
            self.start_next();
        }
        let max_gap = self.max_gap_us();
        let break_before = self.points.is_empty()
            || self.break_pending
            || previous.is_some_and(|last| {
                seq != last.seq + 1 || t_us.saturating_sub(last.t_us) > max_gap
            });
        if !break_before {
            if let Some(last) = previous {
                let interval = t_us - last.t_us;
                if interval > 0 {
                    self.intervals.push_back(interval);
                    if self.intervals.len() > 31 {
                        self.intervals.pop_front();
                    }
                }
            }
        }
        self.break_pending = false;
        self.last_input = Some((t_us, seq));
        if self.points.is_empty() {
            self.episode_start_us = Some(t_us);
        }
        self.points.push_back(TracePoint {
            x_mm,
            y_mm,
            t_us,
            seq,
            break_before,
            interpolated_join: !break_before && flags & crate::vision::flags::INTERP_JOIN != 0,
        });
        if self.points.len() > MAX_POINTS {
            self.points.drain(..DROP_POINTS);
        }
    }

    /// The gap break in µs. Auto: max(40 ms, 3.5 × the observed sample
    /// interval) (appendix A `trace.gap_break_ms`), measured rather than
    /// nominal because the processed rate can be below the camera rate.
    fn max_gap_us(&self) -> i64 {
        let mut periods: Vec<_> = self.intervals.iter().copied().collect();
        periods.sort_unstable();
        let nominal = periods.get(periods.len() / 2).copied().unwrap_or(33_333);
        self.gap_break_us
            .unwrap_or_else(|| 40_000.max(nominal.saturating_mul(7) / 2))
    }

    /// Adds a sample inside the canvas to the held runs (FR-TRK-002). A gap
    /// longer than `trace.trace_gap_ms` starts a new run. A gap longer than
    /// the gap break, or a pending break, sets `break_before`. The held
    /// runs keep at most `MAX_POINTS` samples; the oldest go first.
    fn push_held(&mut self, x_mm: f64, y_mm: f64, t_us: i64, seq: u64, flags: u16) {
        let trace_gap = self.trace_gap_us.unwrap_or_else(|| {
            i64::from(crate::settings::TraceSettings::default().trace_gap_ms) * 1000
        });
        let max_gap = self.max_gap_us();
        let last = self
            .held_runs
            .last()
            .and_then(|run| run.points.back().copied());
        let new_run = last.is_none_or(|last| t_us.saturating_sub(last.t_us) > trace_gap);
        let break_before = new_run
            || self.break_pending
            || last.is_some_and(|last| {
                seq != last.seq + 1 || t_us.saturating_sub(last.t_us) > max_gap
            });
        self.break_pending = false;
        if new_run {
            self.held_runs.push(HeldRun {
                start_us: t_us,
                points: VecDeque::new(),
            });
        }
        if let Some(run) = self.held_runs.last_mut() {
            run.points.push_back(TracePoint {
                x_mm,
                y_mm,
                t_us,
                seq,
                break_before,
                interpolated_join: !break_before && flags & crate::vision::flags::INTERP_JOIN != 0,
            });
        }
        let total: usize = self.held_runs.iter().map(|run| run.points.len()).sum();
        if total > MAX_POINTS {
            if let Some(oldest) = self.held_runs.first_mut() {
                oldest.points.pop_front();
                if oldest.points.is_empty() {
                    self.held_runs.remove(0);
                }
            }
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    /// Samples every 10 ms in [`from_ms`, `to_ms`) at x = `x_mm`.
    fn aim(trace: &mut LiveTrace, from_ms: i64, to_ms: i64, x_mm: f64) {
        for tick in from_ms / 10..to_ms / 10 {
            trace.push(x_mm, 0.0, tick * 10_000, tick as u64 + 1);
        }
    }

    #[test]
    fn fr_trk_006_a_trace_takes_more_shots_up_to_the_end_of_the_window() {
        let mut trace = LiveTrace::default();
        trace.set_canvas_bounds(100.0, 100.0);
        aim(&mut trace, 0, 1_000, 0.0);
        trace.shot_in_window(900_000, Some(6_000_000));
        // Not a second time for the same shot or an earlier time.
        assert!(!trace.can_shoot_at(900_000) && !trace.can_shoot_at(800_000));
        aim(&mut trace, 1_000, 4_000, 0.0);
        assert!(!trace.is_held() && trace.can_shoot_at(3_900_000));
        trace.shot_in_window(3_900_000, Some(6_000_000));
        assert_eq!(trace.shot_t_us(), Some(3_900_000));
        assert_eq!(trace.episode_start_us(), Some(0));
        aim(&mut trace, 4_000, 6_000, 0.0);
        assert!(trace.can_shoot_at(5_990_000));
        aim(&mut trace, 6_000, 6_100, 0.0);
        assert!(trace.is_held() && !trace.can_shoot_at(6_090_000));
    }

    #[test]
    fn fr_trk_006_the_last_shot_and_a_target_exit_end_the_trace() {
        let mut trace = LiveTrace::default();
        trace.set_canvas_bounds(100.0, 100.0);
        aim(&mut trace, 0, 1_000, 0.0);
        trace.shot_in_window(500_000, Some(9_000_000));
        trace.shot_in_window(900_000, None);
        aim(&mut trace, 1_000, 2_500, 0.0);
        assert!(trace.is_held());
        // A target exit in the window: the next aim is a new trace.
        let mut trace = LiveTrace::default();
        trace.set_canvas_bounds(100.0, 100.0);
        aim(&mut trace, 0, 1_000, 0.0);
        trace.shot_in_window(900_000, Some(9_000_000));
        aim(&mut trace, 1_000, 3_000, 200.0);
        aim(&mut trace, 3_000, 4_000, 0.0);
        assert_eq!(trace.episode_start_us(), Some(3_000_000));
        assert_eq!(trace.shot_t_us(), None);
        assert!(trace.can_shoot_at(3_900_000));
    }

    #[test]
    fn fr_trk_006_the_window_can_come_after_the_shot() {
        let mut trace = LiveTrace::default();
        aim(&mut trace, 0, 1_000, 0.0);
        trace.shot(900_000);
        trace.shot_in_window(900_000, Some(6_000_000));
        assert_eq!(trace.more_shots_until_us(), Some(6_000_000));
        // A repeated message without the window does not close it.
        trace.shot(900_000);
        assert_eq!(trace.more_shots_until_us(), Some(6_000_000));
    }

    #[test]
    fn fr_rep_005_recorded_episode_has_no_shot() {
        let points: Vec<TracePoint> = (0..50)
            .map(|i| TracePoint {
                x_mm: i as f64 / 10.0,
                y_mm: 0.0,
                t_us: 1_000_000 + i * 10_000,
                seq: i as u64 + 1,
                break_before: i == 0,
                interpolated_join: false,
            })
            .collect();
        let mut trace = LiveTrace::default();
        trace
            .load_recorded_episode(points.clone())
            .expect("episode");
        assert_eq!(trace.shot_t_us(), None);
        assert_eq!(trace.points().len(), 50);
        let render = trace.render();
        assert!(render.finished);
        assert_eq!(render.shot_t_us, None);
        // The same checks as a recorded shot.
        let mut bad = points;
        bad[3].t_us = 0;
        assert!(trace.load_recorded_episode(bad).is_err());
    }

    #[test]
    fn nfr_perf_015_a_full_trace_drops_its_oldest_samples_in_one_step() {
        let mut trace = LiveTrace::default();
        let mut push = |count: usize| {
            for _ in 0..count {
                let next = trace.latest_point().map_or(0, |point| point.seq) + 1;
                trace.push(0.0, 0.0, next as i64 * 10_000, next);
            }
            let state = trace.render_state();
            (state.points, state.first_t_us)
        };
        assert_eq!(push(MAX_POINTS), (MAX_POINTS, Some(10_000)));
        let kept = MAX_POINTS + 1 - DROP_POINTS;
        let first = Some((DROP_POINTS as i64 + 1) * 10_000);
        assert_eq!(push(1), (kept, first));
        // The next samples only extend the trace, so the view appends them.
        assert_eq!(push(DROP_POINTS - 1), (MAX_POINTS, first));
    }

    #[test]
    fn nfr_perf_015_the_state_is_the_render_without_segments() {
        let mut trace = LiveTrace::default();
        for index in 0..5_i64 {
            trace.push(index as f64, 0.0, index * 10_000, index as u64 + 1);
        }
        trace.shot(20_000);
        let mut render = trace.render();
        assert_eq!(render.segments.len(), 4);
        render.segments.clear();
        let json = |render: &TraceRender| serde_json::to_string(render).expect("JSON");
        assert_eq!(json(&trace.render_state()), json(&render));
    }

    #[test]
    fn fr_cal_014_translate_from_moves_samples_in_scope_and_the_ghost() {
        let mut trace = LiveTrace::default();
        trace.push(0.0, 0.0, 0, 1);
        trace.push(1.0, 0.0, 10_000, 2);
        trace.translate_from(2.0, -1.0, Some(10_000));
        let points = trace.points();
        assert_eq!((points[0].x_mm, points[0].y_mm), (0.0, 0.0));
        assert_eq!((points[1].x_mm, points[1].y_mm), (3.0, -1.0));
        trace.shot(10_000);
        trace.observe_absence(2_000_000);
        trace.advance(3_500_000);
        trace.push(0.0, 0.0, 3_600_000, 3);
        trace.translate_from(1.0, 1.0, None);
        assert_eq!(trace.points()[0].x_mm, 1.0);
        let ghost = trace.render().ghost_segments;
        assert_eq!(ghost[0].from.x_mm, 1.0);
        trace.translate_from(f64::NAN, 0.0, None);
        assert_eq!(trace.points()[0].x_mm, 1.0);
    }

    #[test]
    fn fr_live_002_segments_bridging_missing_samples_are_interpolated() {
        let mut trace = LiveTrace::default();
        // 10 ms samples; the sample at 30 ms is missing (detection dropout
        // shorter than the 40 ms gap break).
        for (index, t_us) in [0, 10_000, 20_000, 40_000, 50_000].into_iter().enumerate() {
            trace.push(index as f64, 0.0, t_us, index as u64 + 1);
        }
        let render = trace.render();
        let flags: Vec<_> = render.segments.iter().map(|s| s.interpolated).collect();
        assert_eq!(flags, [false, false, true, false]);
        // Replay keeps the flag on the clipped segment.
        let replay = trace.render_at(30_000);
        assert!(replay.segments.last().expect("segment").interpolated);
        // A single connected pair has nothing to compare with.
        let mut pair = LiveTrace::default();
        pair.push(0.0, 0.0, 0, 1);
        pair.push(1.0, 0.0, 20_000, 2);
        assert!(!pair.render().segments[0].interpolated);
        // A gap longer than `trace.interp_max_ms` (2.5 periods) but shorter
        // than the gap break stays connected and is not interpolated.
        let mut long = LiveTrace::default();
        for (index, t_us) in [0, 10_000, 20_000, 50_000, 60_000].into_iter().enumerate() {
            long.push(index as f64, 0.0, t_us, index as u64 + 1);
        }
        let render = long.render();
        assert_eq!(render.segments.len(), 4);
        assert!(render.segments.iter().all(|segment| !segment.interpolated));
    }

    #[test]
    fn fr_det_010_flagged_join_is_an_interpolated_segment() {
        use crate::vision::flags::{INTERP_JOIN, VALID};
        // A single pair has no median interval, so only the flag marks it.
        let mut trace = LiveTrace::default();
        trace.push_flagged(0.0, 0.0, 0, 1, VALID);
        trace.push_flagged(1.0, 0.0, 30_000, 2, VALID | INTERP_JOIN);
        trace.push_flagged(2.0, 0.0, 40_000, 3, VALID);
        let flags: Vec<_> = trace
            .render()
            .segments
            .iter()
            .map(|s| s.interpolated)
            .collect();
        assert_eq!(flags, [true, false]);
        // The flag never joins across a polyline break.
        let mut broken = LiveTrace::default();
        broken.push_flagged(0.0, 0.0, 0, 1, VALID);
        broken.push_flagged(1.0, 0.0, 500_000, 2, VALID | INTERP_JOIN);
        assert!(broken.render().segments.is_empty());
        assert!(!broken.points()[1].interpolated_join);
    }

    #[test]
    fn fr_live_002_gap_break_setting_bridges_short_detection_dropouts() {
        // 10 ms samples, then an 80 ms dropout (e.g. a few rejected frames).
        let run = |gap: Option<i64>| {
            let mut trace = LiveTrace::default();
            trace.set_gap_break_us(gap);
            for (k, t) in [0, 10, 20, 30, 110, 120].into_iter().enumerate() {
                trace.push(0.1 * k as f64, 0.0, t * 1000, k as u64 + 1);
            }
            trace.points.iter().filter(|p| p.break_before).count()
        };
        assert_eq!(run(None), 2, "auto (40 ms) breaks at the dropout");
        assert_eq!(run(Some(150_000)), 1, "150 ms bridges it");
        assert_eq!(run(Some(0)), 2, "non-positive means auto");
    }

    #[test]
    fn fr_par_002_time_colors_follow_exact_interval_boundaries() {
        let shot = Some(2_000_000);
        for (at, color) in [
            (999_999, "#29a34a"),
            (1_000_000, "#f2c230"),
            (1_750_000, "#2687ed"),
            (2_000_000, "#ed3939"),
            (3_000_000, "#d83bd2"),
        ] {
            assert_eq!(time_color(at, shot), color);
        }
        assert_eq!(time_color(4_000_000, shot), "#d83bd2");
        assert_eq!(time_color(4_000_000, None), "#29a34a");
    }

    #[test]
    fn fr_par_002_splits_segments_at_color_interval_edges() {
        let mut trace = LiveTrace::default();
        trace.push(0.0, 0.0, 1_740_000, 1);
        trace.push(2.0, 0.0, 1_760_000, 2);
        trace.shot(2_000_000);
        let render = trace.render();
        assert_eq!(render.segments.len(), 2);
        assert_eq!(render.segments[0].color, "#f2c230");
        assert_eq!(render.segments[1].color, "#2687ed");
        assert_eq!(render.segments[0].to.t_us, 1_750_000);
        assert_eq!(render.segments[0].to.x_mm, 1.0);
        assert_eq!(render.segments[1].from.x_mm, 1.0);
    }

    #[test]
    fn fr_live_002_recolors_pre_shot_and_retains_followthrough_before_reset() {
        let mut trace = LiveTrace::default();
        for index in 0..=70 {
            trace.push(index as f64, 0.0, index * 50_000, index as u64 + 1);
        }
        trace.shot(2_000_000);
        let render = trace.render();
        for color in ["#29a34a", "#f2c230", "#2687ed", "#ed3939", "#d83bd2"] {
            assert!(render.segments.iter().any(|segment| segment.color == color));
        }
        assert_eq!(render.points, 71);
        trace.push(71.0, 0.0, 3_550_000, 72);
        let render = trace.render();
        assert_eq!(render.points, 71);
        assert_eq!(render.shot_t_us, Some(2_000_000));
        assert_eq!(render.phase, "waiting_for_exit");
        trace.set_target_radius(100.0);
        trace.push(110.0, 0.0, 3_600_000, 73);
        trace.push(110.0, 0.0, 5_100_000, 74);
        assert_eq!(trace.render().phase, "waiting_for_return");
        trace.push(50.0, 0.0, 5_150_000, 75);
        let render = trace.render();
        assert_eq!(render.points, 1);
        assert_eq!(render.ghost_points, 71);
        assert_eq!(render.shot_t_us, None);
        trace.shot(5_150_000);
        trace.advance(6_700_000);
        assert_eq!(trace.render().ghost_points, 0);
    }

    #[test]
    fn fr_live_002_unshot_trace_stays_opaque_until_return() {
        let mut trace = LiveTrace::default();
        trace.set_target_radius(10.0);
        trace.push(0.0, 0.0, 0, 1);
        trace.push(1.0, 0.0, 30_000, 2);
        trace.push(20.0, 0.0, 60_000, 3);
        trace.push(20.0, 0.0, 90_000, 4);
        let held = trace.render();
        assert_eq!(held.points, 2);
        assert_eq!(held.ghost_points, 0);
        trace.push(0.0, 0.0, 120_000, 5);
        assert_eq!(trace.render().points, 3);
        trace.push(20.0, 0.0, 150_000, 6);
        trace.push(20.0, 0.0, 1_650_000, 7);
        assert_eq!(trace.render().points, 3);
        trace.push(0.0, 0.0, 1_700_000, 8);
        let next = trace.render();
        assert_eq!(next.points, 1);
        assert_eq!(next.ghost_points, 3);
    }

    #[test]
    fn fr_par_001_replay_clips_at_playhead_without_mutating_held_trace() {
        let mut trace = LiveTrace::default();
        trace.push(0.0, 0.0, 0, 1);
        trace.push(10.0, 0.0, 100_000, 2);
        trace.shot(100_000);
        trace.advance(1_700_000);
        let replay = trace.render_at(50_000);
        assert_eq!(replay.head.expect("head").x_mm, 5.0);
        assert_eq!(trace.render().head.expect("held head").x_mm, 10.0);
        assert!(!trace.can_shoot_at(2_000_000));
        trace.observe_absence(2_000_000);
        trace.advance(3_500_000);
        trace.push(0.0, 0.0, 3_600_000, 3);
        assert!(trace.can_shoot_at(3_600_000));
    }

    #[test]
    fn fr_live_002_rearm_requires_continuous_time_outside_entire_rectangular_canvas() {
        let target: crate::Target = serde_json::from_str(include_str!(
            "../../../data/targets/issf_10m_air_pistol.json"
        ))
        .expect("target");
        let mut trace = LiveTrace::default();
        trace.configure_target(&target);
        let scoring_radius = target
            .rings
            .iter()
            .map(|ring| ring.diameter_mm / 2.0)
            .fold(0.0, f64::max);
        let edge = trace.canvas_half_width;
        trace.push(0.0, 0.0, 0, 1);
        trace.shot(0);
        trace.advance(2_000_000);
        trace.push(scoring_radius * 1.1, 0.0, 2_100_000, 2);
        trace.push(edge * 0.9, edge * 0.9, 4_000_000, 3);
        assert_eq!(trace.render().phase, "waiting_for_exit");
        trace.push(edge + 1.0, 0.0, 4_100_000, 4);
        trace.push(0.0, 0.0, 5_000_000, 5);
        assert!(!trace.can_shoot_at(5_000_000));
        trace.push(0.0, edge + 1.0, 5_100_000, 6);
        trace.push(0.0, edge + 1.0, 6_599_999, 7);
        assert_eq!(trace.render().phase, "outside_dwell");
        trace.push(0.0, 0.0, 6_600_000, 8);
        assert!(trace.can_shoot_at(6_600_000));
        assert_eq!(trace.render().ghost_points, 1);
    }

    /// A trace with a shot at 0 s whose post-shot window has ended.
    fn held_trace() -> LiveTrace {
        let mut trace = LiveTrace::default();
        trace.set_canvas_bounds(10.0, 10.0);
        trace.push(0.0, 0.0, 0, 1);
        trace.shot(0);
        trace.advance(post_shot_us() + 1);
        trace
    }

    /// The decision of a shot comes some time after the shot. Recoil or a
    /// camera stall can take the target away before the decision.
    #[test]
    fn fr_trk_002_a_target_loss_after_the_shot_does_not_reject_the_shot() {
        let aimed = || {
            let mut trace = LiveTrace::default();
            trace.set_canvas_bounds(10.0, 10.0);
            for (seq, t_us) in (0_i64..100).map(|k| (k as u64, k * 10_000)) {
                trace.push(0.0, 0.0, t_us, seq);
            }
            trace
        };
        // The target is lost at 1.0 s.
        let mut lost = aimed();
        lost.observe_absence(1_000_000);
        // The aim leaves the canvas at 1.0 s.
        let mut left = aimed();
        left.push(0.0, 20.0, 1_000_000, 100);
        for (name, mut trace) in [("lost", lost), ("left", left)] {
            assert!(trace.can_shoot_at(985_000), "{name}: before the loss");
            assert!(!trace.can_shoot_at(1_000_000), "{name}: at the loss");
            assert!(!trace.can_shoot_at(1_050_000), "{name}: after the loss");
            trace.shot(985_000);
            assert_eq!(trace.shot_t_us(), Some(985_000), "{name}");
            // The loss still re-arms the trace for the next shot.
            trace.advance(2_600_000);
            trace.push(0.0, 0.0, 2_700_000, 101);
            assert!(trace.can_shoot_at(2_700_000), "{name}: next shot");
        }
    }

    /// With the shortest hold, a loss right after the shot does not end the
    /// trace before the decision of the shot. The hold after the shot is
    /// still the setting.
    #[test]
    fn fr_trk_002_a_short_outside_hold_waits_for_the_shot_decision() {
        let mut trace = LiveTrace::default();
        trace.set_canvas_bounds(10.0, 10.0);
        trace
            .set_settings(TraceSettings {
                outside_hold_ms: 100,
            })
            .expect("shortest hold");
        for (seq, t_us) in (0_i64..100).map(|k| (k as u64, k * 10_000)) {
            trace.push(0.0, 0.0, t_us, seq);
        }
        for t_us in (1_000_000..=1_150_000).step_by(10_000) {
            trace.observe_absence(t_us);
        }
        assert!(
            trace.can_shoot_at(985_000),
            "decision 165 ms after the shot"
        );
        trace.shot(985_000);
        trace.advance(985_000 + post_shot_us() + 1);
        assert!(!trace.is_held(), "the loss re-arms the trace");
        trace.push(0.0, 0.0, 2_700_000, 100);
        assert!(trace.can_shoot_at(2_700_000));

        // Without a shot, the loss ends the trace after the decision time.
        for t_us in (2_710_000..=3_020_000).step_by(10_000) {
            trace.observe_absence(t_us);
        }
        assert!(!trace.can_shoot_at(2_700_000));
    }

    #[test]
    fn fr_trk_002_is_held_until_target_loss_rearms() {
        let mut trace = held_trace();
        assert!(trace.is_held());
        trace.observe_absence(2_000_000);
        trace.push(0.0, 0.0, 2_500_000, 2);
        assert!(trace.is_held(), "a short loss keeps the hold");
        trace.observe_absence(2_600_000);
        trace.advance(4_100_000);
        assert!(!trace.is_held(), "1.5 s without the target");
        trace.push(0.0, 0.0, 4_200_000, 3);
        assert!(!trace.is_held() && trace.can_shoot_at(4_200_000));
        assert!(!LiveTrace::default().is_held());
    }

    #[test]
    fn fr_trk_002_held_samples_form_runs() {
        let mut trace = held_trace();
        trace.set_trace_gap_us(Some(1_000_000));
        let points = |trace: &LiveTrace, run: usize| -> Vec<(i64, bool)> {
            trace.held_runs()[run]
                .points
                .iter()
                .map(|p| (p.t_us, p.break_before))
                .collect()
        };
        trace.push(1.0, 0.0, 2_000_000, 2);
        trace.push(1.0, 0.0, 2_010_000, 3);
        // A gap longer than the gap break and shorter than the trace gap.
        trace.push(1.0, 0.0, 2_500_000, 4);
        // A sample outside the canvas and a target loss add no point.
        trace.push(50.0, 0.0, 2_510_000, 5);
        trace.push(1.0, 0.0, 2_520_000, 6);
        trace.observe_absence(2_530_000);
        trace.push(1.0, 0.0, 2_540_000, 7);
        // A gap longer than the trace gap starts a new run.
        trace.push(1.0, 0.0, 3_600_000, 8);
        assert_eq!(trace.held_runs().len(), 2);
        assert_eq!(trace.held_runs()[0].start_us, 2_000_000);
        assert_eq!(
            points(&trace, 0),
            [
                (2_000_000, true),
                (2_010_000, false),
                (2_500_000, true),
                (2_520_000, true),
                (2_540_000, true)
            ]
        );
        assert_eq!(trace.held_runs()[1].start_us, 3_600_000);
        assert_eq!(points(&trace, 1), [(3_600_000, true)]);
        // The live render does not draw the held samples.
        assert_eq!(trace.render().points, 1);
        assert_eq!(trace.render().phase, "waiting_for_exit");
        // FR-CAL-014: a correction moves the held samples in scope.
        trace.translate_from(2.0, 1.0, Some(2_500_000));
        let run = &trace.held_runs()[0].points;
        assert_eq!((run[1].x_mm, run[2].x_mm, run[2].y_mm), (1.0, 3.0, 1.0));
        // The re-arm clears the held runs.
        trace.observe_absence(3_700_000);
        trace.advance(5_200_000);
        trace.push(0.0, 0.0, 5_300_000, 9);
        assert!(trace.held_runs().is_empty());
        trace.reset();
        assert!(trace.held_runs().is_empty());
    }

    #[test]
    fn fr_trk_002_held_runs_are_bounded() {
        let mut trace = held_trace();
        let total = MAX_POINTS as i64 + 5;
        for k in 0..total {
            trace.push(0.0, 0.0, 2_000_000 + k * 10_000, k as u64 + 2);
        }
        let runs = trace.held_runs();
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].points.len(), MAX_POINTS);
        assert_eq!(runs[0].start_us, 2_000_000, "the run keeps its start");
        assert_eq!(runs[0].points[0].t_us, 2_050_000, "the oldest go first");
    }

    #[test]
    fn fr_live_002_rearm_duration_is_configurable_and_checked() {
        let mut trace = LiveTrace::default();
        trace.set_canvas_bounds(10.0, 20.0);
        assert!(trace
            .set_settings(TraceSettings {
                outside_hold_ms: 99
            })
            .is_err());
        trace
            .set_settings(TraceSettings {
                outside_hold_ms: 2000,
            })
            .expect("settings");
        trace.push(0.0, 0.0, 0, 1);
        trace.shot(0);
        trace.observe_absence(2_000_000);
        trace.advance(3_999_999);
        assert_eq!(trace.render().phase, "outside_dwell");
        trace.advance(4_000_000);
        assert_eq!(trace.render().phase, "waiting_for_return");
        trace.push(0.0, 0.0, 4_100_000, 2);
        assert!(trace.can_shoot_at(4_100_000));
        trace.reset();
        assert_eq!(trace.render().outside_required_us, 2_000_000);
    }

    #[test]
    fn fr_det_009_retracted_provisional_sample_is_removed_and_breaks_the_path() {
        let mut trace = LiveTrace::default();
        trace.push(0.0, 0.0, 0, 1);
        trace.push(0.1, 0.0, 10_000, 2);
        trace.push(9.0, 9.0, 20_000, 3);
        assert!(trace.retract(3));
        assert!(!trace.retract(3));
        trace.push(0.3, 0.0, 30_000, 4);
        let seqs: Vec<u64> = trace.points.iter().map(|point| point.seq).collect();
        assert_eq!(seqs, [1, 2, 4]);
        assert!(trace.points[2].break_before);
        assert!(trace.retract(2));
        assert!(trace.points[1].break_before);
        assert_eq!(trace.points[1].seq, 4);
    }

    #[test]
    fn fr_live_002_pause_loss_and_sequence_gaps_never_connect_unrelated_traces() {
        let mut trace = LiveTrace::default();
        trace.push(0.0, 0.0, 0, 1);
        trace.push(1.0, 0.0, 33_333, 2);
        trace.break_path();
        trace.push(2.0, 0.0, 66_666, 3);
        assert_eq!(trace.render().segments.len(), 1);
        trace.push(3.0, 0.0, 99_999, 5);
        assert_eq!(trace.render().segments.len(), 1);
        trace.end_episode();
        assert_eq!(trace.render().points, 4);
        trace.push(4.0, 0.0, 133_332, 6);
        assert_eq!(trace.render().points, 1);
        trace.push(5.0, 0.0, 1_700_000, 7);
        assert_eq!(trace.render().points, 2);
        trace.reset();
        assert_eq!(trace.render().points, 0);
    }
}
