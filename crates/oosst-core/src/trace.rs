use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

mod kept;
mod render;

pub use kept::{KeptPoint, KeptSamples};
use render::default_control_us;
pub use render::{
    interpolated_span_us, time_color, time_color_with, GradientLegend, GradientStop, GradientTick,
    LegendEntry, TraceRender, TraceSegment,
};

/// Default follow-through recorded after a shot (`trace.post_shot_ms`), µs.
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
    /// `trace.post_shot_ms` in µs. `None` = the schema default.
    post_shot_us: Option<i64>,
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
    /// Sets `trace.post_shot_ms` (µs), the length of the trace after a shot
    /// (FR-TRK-004); `None` restores the schema default.
    pub fn set_post_shot_us(&mut self, post_shot_us: Option<i64>) {
        self.post_shot_us = post_shot_us.filter(|window| *window > 0);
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
        let (trace_gap, post_shot) = (self.trace_gap_us, self.post_shot_us);
        *self = Self::default();
        self.canvas_half_width = bounds.0;
        self.canvas_half_height = bounds.1;
        self.settings = settings;
        self.control_us = control;
        self.gap_break_us = gap;
        self.trace_gap_us = trace_gap;
        self.post_shot_us = post_shot;
    }

    pub fn end_episode(&mut self) {
        self.finished = true;
        self.ghost = None;
        self.end_pending = self.shot_t_us.is_none();
    }

    pub fn observe_absence(&mut self, t_us: i64) {
        if !self.points.is_empty() && self.shot_t_us.is_none_or(|shot| t_us >= shot) {
            self.note_outside(t_us);
            self.currently_outside = true;
        }
        self.advance(t_us);
        self.break_path();
    }

    /// Keeps the earliest time of the present loss. A stall is reported with
    /// the time of the report. The delayed frames that come after the report
    /// have earlier times, and they show when the loss started (FR-TRK-002).
    fn note_outside(&mut self, t_us: i64) {
        self.outside_since = Some(self.outside_since.map_or(t_us, |start| start.min(t_us)));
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
        let post_shot_us = self.post_shot_us.unwrap_or_else(post_shot_us);
        if self
            .shot_t_us
            .is_some_and(|shot| t_us > shot.saturating_add(post_shot_us))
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
        let (trace_gap, post_shot) = (self.trace_gap_us, self.post_shot_us);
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
        self.post_shot_us = post_shot;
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
            self.note_outside(t_us);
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
}

#[cfg(test)]
mod tests;
