use crate::settings::{Palette, Settings, ShotMarker, ShowShots, Smoothing, TraceColors};
use crate::{
    live::{smoothed_speeds, SpeedVertex, DISPLAY_SPEED_HALF_WINDOW_US},
    score_shot,
    time_colors::{validate_trace_colors, TimeColorModel},
    trace::{
        GradientLegend, GradientStop, GradientTick, LegendEntry, LiveTrace, TracePoint,
        TraceRender, TraceSegment,
    },
    Target,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Per-browser target-view display settings (`oosst.v1.view.target.display`,
/// docs/13 §3). Display only: never affects scoring, recording or metrics.
#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct DisplaySettings {
    /// Trace line width in px (`display.trace_line_width_px`).
    pub line_width: f64,
    pub show_scores: bool,
    pub show_rings: bool,
    /// `display.show_inner_ten` (FR-LIVE-001).
    pub show_inner_ten: bool,
    /// `display.show_ring_numbers` (FR-LIVE-001).
    pub show_ring_numbers: bool,
    pub paper_color: String,
    pub color_mode: String,
    pub fade_colors: bool,
    /// `auto`: the speed scale spans 0 to the fastest movement of the
    /// current trace; `fixed`: 0 to `speed_max_rings_s`.
    pub speed_scale: crate::settings::SpeedScale,
    pub speed_max_rings_s: f64,
    /// Which shot markers are drawn (`display.show_shots`). The old stored
    /// value `all` reads as `session`.
    pub shot_scope: ShowShots,
    /// Longest drawn trace history in seconds (oldest parts are dropped);
    /// 0 = unlimited.
    pub max_trace_s: f64,
    /// Draw the live average aiming point (AAP) of the control window.
    pub show_aap: bool,
    /// Draw the group MPI (absolute-ten centre).
    pub show_mpi: bool,
    /// `display.palette`: `cvd_safe` takes every trace colour from the
    /// colour-vision-safe palette (FR-PAR-002, docs/13 §10.2).
    pub palette: Palette,
    /// `display.trace_colors`: the custom colour intervals. `null` uses the
    /// preset (FR-PAR-002).
    pub trace_colors: Option<TraceColors>,
    /// `display.smoothing`: display smoothing of the drawn trace (FR-DET-011).
    pub smoothing: Smoothing,
    /// `display.on_target_glow` (FR-LIVE-002, docs/13 §5.1).
    pub on_target_glow: bool,
    /// `display.shot_marker`: true calibre or a fixed size in px (FR-SET-006).
    pub shot_marker: ShotMarker,
    /// `display.trace_heading_ms`: the newest part of the live trace drawn
    /// with a double line width; 0 = off (FR-SET-006).
    pub trace_heading_ms: u32,
}

/// The `color_mode` name of this struct for a schema `display.color_mode`.
pub fn color_mode_name(mode: crate::settings::ColorMode) -> &'static str {
    use crate::settings::ColorMode;
    match mode {
        ColorMode::Time => "time",
        ColorMode::Speed => SPEED_MODE,
        ColorMode::ScoreZone => "score",
        ColorMode::GroupDistance => "group",
    }
}

/// The line width, the colour mode, the speed colour range, the shot
/// scope, the palette, the custom colours, the smoothing and the glow come
/// from the settings schema (`display.trace_line_width_px`,
/// `display.color_mode`, `display.speed_max_rings_per_s`,
/// `display.show_shots`, `display.palette`, `display.trace_colors`,
/// `display.smoothing`, `display.on_target_glow`, `display.shot_marker`,
/// `display.trace_heading_ms`; A3, NFR-MAIN-003). The
/// other fields have no schema key yet.
impl Default for DisplaySettings {
    fn default() -> Self {
        let schema = crate::settings::DisplaySettings::default();
        Self {
            line_width: schema.trace_line_width_px,
            show_scores: schema.show_scores,
            show_rings: schema.show_rings,
            show_inner_ten: schema.show_inner_ten,
            show_ring_numbers: schema.show_ring_numbers,
            paper_color: schema.paper_color.clone(),
            color_mode: color_mode_name(schema.color_mode).into(),
            fade_colors: schema.fade_colors,
            speed_scale: schema.speed_scale,
            speed_max_rings_s: schema.speed_max_rings_per_s,
            shot_scope: schema.show_shots,
            max_trace_s: schema.max_trace_s,
            show_aap: schema.show_aap,
            show_mpi: false,
            palette: schema.palette,
            trace_colors: schema.trace_colors,
            smoothing: schema.smoothing,
            on_target_glow: schema.on_target_glow,
            shot_marker: schema.shot_marker,
            trace_heading_ms: schema.trace_heading_ms,
        }
    }
}

/// Upper bound of `max_trace_s`.
pub const MAX_TRACE_S_LIMIT: f64 = 120.0;

impl DisplaySettings {
    /// Reads a stored settings object (docs/13 §1.1). A field that is not
    /// valid gives its schema default. The other fields stay as stored.
    pub fn from_stored(stored: &Value) -> Self {
        let defaults = Self::default();
        let mut current = serde_json::to_value(&defaults).unwrap_or(Value::Null);
        if let (Value::Object(fields), Value::Object(_)) = (stored, &current) {
            for (key, value) in fields {
                let mut candidate = current.clone();
                candidate[key.as_str()] = value.clone();
                let valid = serde_json::from_value::<Self>(candidate.clone())
                    .is_ok_and(|settings| settings.validate().is_ok());
                if valid {
                    current = candidate;
                }
            }
        }
        serde_json::from_value(current).unwrap_or(defaults)
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        // The range of `display.trace_line_width_px` in the schema (A3).
        if !self.line_width.is_finite()
            || Settings::validate_leaf(
                "display.trace_line_width_px",
                &serde_json::json!(self.line_width),
            )
            .is_err()
        {
            return Err("Invalid trace line width");
        }
        if self.paper_color.len() != 7
            || !self.paper_color.starts_with('#')
            || !self.paper_color[1..]
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return Err("Invalid paper color");
        }
        if !["time", "speed", "score", "group"].contains(&self.color_mode.as_str()) {
            return Err("Invalid trace color mode");
        }
        // The range of `display.speed_max_rings_per_s` in the schema (A3).
        if !self.speed_max_rings_s.is_finite()
            || Settings::validate_leaf(
                "display.speed_max_rings_per_s",
                &serde_json::json!(self.speed_max_rings_s),
            )
            .is_err()
        {
            return Err("Invalid speed color range");
        }
        // The range of `display.max_trace_s` in the schema (A3).
        if !self.max_trace_s.is_finite()
            || Settings::validate_leaf("display.max_trace_s", &serde_json::json!(self.max_trace_s))
                .is_err()
        {
            return Err("Invalid maximum trace length");
        }
        if let Some(colors) = &self.trace_colors {
            validate_trace_colors(colors)?;
        }
        if Settings::validate_leaf(
            "display.trace_heading_ms",
            &serde_json::json!(self.trace_heading_ms),
        )
        .is_err()
        {
            return Err("Invalid trace heading");
        }
        Ok(())
    }

    /// The time colour model: the custom colours when set, else the preset
    /// "OOSST default", in the colour-vision-safe palette when selected.
    pub fn time_colors(&self, control_us: i64) -> TimeColorModel {
        let model = self.trace_colors.as_ref().map_or_else(
            || TimeColorModel::preset(control_us),
            TimeColorModel::custom,
        );
        match self.palette {
            Palette::Default => model,
            Palette::CvdSafe => model.cvd_safe(),
        }
    }
}

fn blend(from: &str, to: &str, fraction: f64) -> String {
    let fraction = fraction.clamp(0.0, 1.0);
    let channels: Vec<_> = [1, 3, 5]
        .iter()
        .map(|offset| {
            let start = u8::from_str_radix(&from[*offset..*offset + 2], 16).unwrap_or(0);
            let end = u8::from_str_radix(&to[*offset..*offset + 2], 16).unwrap_or(0);
            (f64::from(start) + (f64::from(end) - f64::from(start)) * fraction).round() as u8
        })
        .collect();
    format!("#{:02x}{:02x}{:02x}", channels[0], channels[1], channels[2])
}

/// Speed colour stops, slow (blue) to fast (red).
const SPEED_STOPS: [(f64, &str); 5] = [
    (0.0, "#2b6fd6"),
    (0.25, "#1fb3c8"),
    (0.5, "#3fb950"),
    (0.75, "#f2c230"),
    (1.0, "#e5383b"),
];

/// Colour-vision-safe speed stops: blue to vermillion (Okabe–Ito).
const CVD_SPEED_STOPS: [(f64, &str); 5] = [
    (0.0, "#0072b2"),
    (0.25, "#56b4e9"),
    (0.5, "#f0e442"),
    (0.75, "#e69f00"),
    (1.0, "#d55e00"),
];

fn speed_stops(palette: Palette) -> &'static [(f64, &'static str); 5] {
    match palette {
        Palette::Default => &SPEED_STOPS,
        Palette::CvdSafe => &CVD_SPEED_STOPS,
    }
}

/// Colour of a speed as a fraction of the scale maximum.
pub fn speed_color(fraction: f64) -> String {
    speed_color_in(Palette::Default, fraction)
}

/// [`speed_color`] in a palette.
pub fn speed_color_in(palette: Palette, fraction: f64) -> String {
    let stops = speed_stops(palette);
    let fraction = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    for pair in stops.windows(2) {
        let ((start, from), (end, to)) = (pair[0], pair[1]);
        if fraction <= end {
            return blend(from, to, (fraction - start) / (end - start));
        }
    }
    stops[stops.len() - 1].1.to_owned()
}

/// A "nice" tick step (1, 2, 2.5 or 5 × 10^k) giving about five ticks.
fn nice_step(maximum: f64) -> f64 {
    let raw = maximum / 5.0;
    let magnitude = libm::pow(10.0, libm::floor(libm::log10(raw)));
    [1.0, 2.0, 2.5, 5.0, 10.0]
        .into_iter()
        .map(|factor| factor * magnitude)
        .find(|step| *step >= raw)
        .unwrap_or(10.0 * magnitude)
}

/// "2.50" → "2.5", "5.0" → "5".
fn trim_number(text: &str) -> String {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text.to_owned()
    }
}

/// Legend for the speed scale `[0, maximum]` mm/s.
pub fn speed_legend(maximum: f64) -> GradientLegend {
    speed_legend_in(Palette::Default, maximum)
}

/// [`speed_legend`] in a palette.
pub fn speed_legend_in(palette: Palette, maximum: f64) -> GradientLegend {
    let maximum = if maximum.is_finite() && maximum > 0.0 {
        maximum
    } else {
        1.0
    };
    let step = nice_step(maximum);
    let decimals = (0..4_usize)
        .find(|digits| {
            let scaled = step * libm::pow(10.0, *digits as f64);
            (scaled - libm::round(scaled)).abs() < 1e-6
        })
        .unwrap_or(4);
    let mut ticks = Vec::new();
    let mut index = 0_u32;
    loop {
        let value = step * f64::from(index);
        if value > maximum * (1.0 + 1e-9) {
            break;
        }
        ticks.push(GradientTick {
            value,
            offset: value / maximum,
            label: trim_number(&format!("{value:.decimals$}")),
        });
        index += 1;
    }
    GradientLegend {
        title: "Speed".into(),
        unit: "mm/s".into(),
        max: maximum,
        stops: speed_stops(palette)
            .iter()
            .map(|(offset, color)| GradientStop {
                offset: *offset,
                color: (*color).to_owned(),
            })
            .collect(),
        ticks,
    }
}

/// Score-zone colours for 10, 9, 8, 7 and 6 or lower.
const ZONE_COLORS: [&str; 5] = ["#29a34a", "#a3d638", "#f2c230", "#f08c32", "#ed3939"];
/// Colour-vision-safe score-zone colours (Okabe–Ito).
const CVD_ZONE_COLORS: [&str; 5] = ["#009e73", "#56b4e9", "#f0e442", "#e69f00", "#d55e00"];

fn zone_colors(palette: Palette) -> &'static [&'static str; 5] {
    match palette {
        Palette::Default => &ZONE_COLORS,
        Palette::CvdSafe => &CVD_ZONE_COLORS,
    }
}

/// Integer score of an aim point measured from `center`.
fn zone_score(target: &Target, point: TracePoint, center: (f64, f64)) -> u8 {
    score_shot(
        target,
        point.x_mm - center.0,
        point.y_mm - center.1,
        target.default_projectile_diameter_mm,
    )
    .map_or(0, |score| score.score_int)
}

fn zone(target: &Target, point: TracePoint, center: (f64, f64), palette: Palette) -> String {
    let index = match zone_score(target, point, center) {
        10.. => 0,
        9 => 1,
        8 => 2,
        7 => 3,
        _ => 4,
    };
    zone_colors(palette)[index].to_owned()
}

/// The aim point is inside the 10.0 zone (the on-target glow, FR-LIVE-002).
pub fn in_ten_zone(target: &Target, point: TracePoint) -> bool {
    zone_score(target, point, (0.0, 0.0)) >= 10
}

/// Ring width w (10 to 9 ring radius difference) in mm.
pub(crate) fn ring_width(target: &Target) -> f64 {
    let ten = target
        .rings
        .iter()
        .find(|ring| ring.score == 10)
        .map_or(0.0, |ring| ring.diameter_mm);
    let nine = target
        .rings
        .iter()
        .find(|ring| ring.score == 9)
        .map_or(ten + 2.0, |ring| ring.diameter_mm);
    ((nine - ten) * 0.5).max(0.1)
}

/// The name of the colour mode that shows the speed.
const SPEED_MODE: &str = "speed";

struct ColorContext<'a> {
    shot: Option<i64>,
    // Only the test helper `color` reads the control time.
    // `style_trace_with` uses its time colour model instead.
    #[cfg_attr(not(test), allow(dead_code))]
    control_us: i64,
    settings: &'a DisplaySettings,
    target: &'a Target,
    center: (f64, f64),
    speed_max: f64,
}

#[cfg(test)]
fn color(point: TracePoint, speed: f64, context: &ColorContext<'_>) -> String {
    let model = context.settings.time_colors(context.control_us);
    color_with(point, speed, context, &model)
}

fn color_with(
    point: TracePoint,
    speed: f64,
    context: &ColorContext<'_>,
    model: &TimeColorModel,
) -> String {
    let settings = context.settings;
    match settings.color_mode.as_str() {
        SPEED_MODE => speed_color_in(settings.palette, speed / context.speed_max),
        "score" => zone(context.target, point, (0.0, 0.0), settings.palette),
        "group" => zone(context.target, point, context.center, settings.palette),
        _ => {
            let at_time = |t_us| model.color_at(t_us, context.shot);
            if settings.fade_colors {
                if let Some(shot) = context.shot {
                    for edge in model.boundaries() {
                        let at = shot.saturating_add(edge);
                        if (at.saturating_sub(50_000)..=at.saturating_add(50_000))
                            .contains(&point.t_us)
                        {
                            return blend(
                                at_time(at.saturating_sub(1)),
                                at_time(at),
                                (point.t_us - at + 50_000) as f64 / 100_000.0,
                            );
                        }
                    }
                }
            }
            at_time(point.t_us).into()
        }
    }
}

/// Polyline vertices of rendered segments; returns the vertices and, per
/// segment, the index of its `from` vertex (its `to` is the next one).
fn vertices(segments: &[TraceSegment]) -> (Vec<SpeedVertex>, Vec<usize>) {
    let mut vertices: Vec<SpeedVertex> = Vec::with_capacity(segments.len() + 1);
    let mut from_index = Vec::with_capacity(segments.len());
    for segment in segments {
        let joined = vertices.last().is_some_and(|last| {
            last.t_us == segment.from.t_us
                && last.x_mm == segment.from.x_mm
                && last.y_mm == segment.from.y_mm
        });
        if !joined {
            vertices.push(SpeedVertex {
                x_mm: segment.from.x_mm,
                y_mm: segment.from.y_mm,
                t_us: segment.from.t_us,
                break_before: true,
            });
        }
        from_index.push(vertices.len() - 1);
        vertices.push(SpeedVertex {
            x_mm: segment.to.x_mm,
            y_mm: segment.to.y_mm,
            t_us: segment.to.t_us,
            break_before: false,
        });
    }
    (vertices, from_index)
}

/// Display speeds (mm/s) at each segment's start and end.
fn segment_speeds(segments: &[TraceSegment]) -> Vec<(f64, f64)> {
    let (vertices, from_index) = vertices(segments);
    let speeds = smoothed_speeds(&vertices, DISPLAY_SPEED_HALF_WINDOW_US);
    from_index
        .into_iter()
        .map(|index| {
            (
                speeds[index].unwrap_or(0.0),
                speeds[index + 1].unwrap_or(0.0),
            )
        })
        .collect()
}

/// Fastest display speed of a rendered trace (mm/s); the automatic speed
/// scale maximum. Computed on the complete trace so replay keeps the scale.
pub fn trace_speed_max(render: &TraceRender) -> f64 {
    segment_speeds(&render.segments)
        .into_iter()
        .map(|(start, end)| start.max(end))
        .fold(0.0, f64::max)
}

/// Drops the parts of `segments` older than `window_us` before `end_us`,
/// clipping the segment that crosses the cut.
fn clip_history(segments: &mut Vec<TraceSegment>, end_us: i64, window_us: i64) {
    let cut = end_us.saturating_sub(window_us);
    segments.retain_mut(|segment| {
        if segment.to.t_us < cut {
            return false;
        }
        if segment.from.t_us < cut && segment.to.t_us > segment.from.t_us {
            let fraction =
                (cut - segment.from.t_us) as f64 / (segment.to.t_us - segment.from.t_us) as f64;
            segment.from.x_mm += (segment.to.x_mm - segment.from.x_mm) * fraction;
            segment.from.y_mm += (segment.to.y_mm - segment.from.y_mm) * fraction;
            segment.from.t_us = cut;
        }
        true
    });
}

/// The trace with the display settings for one drawn frame, up to
/// `playhead_us` for a replay. The custom colours, the palette and the
/// smoothing come from the settings (FR-PAR-002, FR-DET-011). A replay
/// keeps the speed scale of the complete trace.
pub fn styled_trace(
    trace: &LiveTrace,
    settings: &DisplaySettings,
    target: &Target,
    center: (f64, f64),
    playhead_us: Option<i64>,
) -> TraceRender {
    let colors = settings.time_colors(trace.control_us());
    let (render, speed_max) = match playhead_us {
        Some(at) => (
            trace.render_at_with(&colors, settings.smoothing, at),
            (settings.color_mode == SPEED_MODE)
                .then(|| trace_speed_max(&trace.render_with(&colors, settings.smoothing))),
        ),
        None => (trace.render_with(&colors, settings.smoothing), None),
    };
    style_trace_with(render, settings, target, &colors, center, speed_max)
}

/// Applies the display colour mode and history limit to a rendered trace
/// (FR-LIVE-002). `speed_max` overrides the automatic speed scale (replay
/// passes the complete trace's maximum).
pub fn style_trace(
    render: TraceRender,
    settings: &DisplaySettings,
    target: &Target,
    center: (f64, f64),
    speed_max: Option<f64>,
) -> TraceRender {
    let colors = settings.time_colors(render.control_us);
    style_trace_with(render, settings, target, &colors, center, speed_max)
}

/// [`style_trace`] with a time colour model. Render the trace with the same
/// model ([`crate::trace::LiveTrace::render_with`]), so that the segments
/// break at the edges of its intervals. Sets the on-target glow
/// (FR-LIVE-002): the drawn aim point of a live trace is inside the 10.0 zone.
pub fn style_trace_with(
    mut render: TraceRender,
    settings: &DisplaySettings,
    target: &Target,
    colors: &TimeColorModel,
    center: (f64, f64),
    speed_max: Option<f64>,
) -> TraceRender {
    // Only the speed colours need the speeds (NFR-PERF-015).
    let by_speed = settings.color_mode == SPEED_MODE;
    let speeds_of = |segments: &[TraceSegment]| {
        if by_speed {
            segment_speeds(segments)
        } else {
            vec![(0.0, 0.0); segments.len()]
        }
    };
    let speed_max = if !by_speed {
        1.0
    } else if settings.speed_scale == crate::settings::SpeedScale::Fixed {
        ring_width(target) * settings.speed_max_rings_s
    } else {
        speed_max.unwrap_or_else(|| trace_speed_max(&render))
    };
    let speed_max = if speed_max.is_finite() && speed_max > 0.0 {
        speed_max
    } else {
        1.0
    };
    let context = ColorContext {
        shot: render.shot_t_us,
        control_us: render.control_us,
        settings,
        target,
        center,
        speed_max,
    };
    let style_segments = |segments: &mut [TraceSegment], context: &ColorContext<'_>| {
        let speeds = speeds_of(segments);
        for (segment, (start, end)) in segments.iter_mut().zip(speeds) {
            segment.color = color_with(segment.from, start, context, colors);
            segment.end_color = if settings.fade_colors {
                color_with(segment.to, end, context, colors)
            } else {
                segment.color.clone()
            };
        }
    };
    style_segments(&mut render.segments, &context);
    style_segments(
        &mut render.ghost_segments,
        &ColorContext {
            shot: render.ghost_shot_t_us,
            ..context
        },
    );
    if let Some(head) = render.head {
        let speed = if by_speed {
            segment_speeds(&render.segments)
                .last()
                .map_or(0.0, |speeds| speeds.1)
        } else {
            0.0
        };
        render.head_color = color_with(head, speed, &context, colors);
    }
    render.on_target = settings.on_target_glow
        && !render.finished
        && render.head.is_some_and(|head| in_ten_zone(target, head));
    if settings.max_trace_s > 0.0 {
        let window_us = (settings.max_trace_s * 1_000_000.0) as i64;
        if let Some(head) = render.head {
            clip_history(&mut render.segments, head.t_us, window_us);
        }
        if let Some(end) = render.ghost_segments.last().map(|segment| segment.to.t_us) {
            clip_history(&mut render.ghost_segments, end, window_us);
        }
    }
    if by_speed {
        render.legend = Vec::new();
        render.gradient = Some(speed_legend_in(settings.palette, speed_max));
    } else if settings.color_mode == "time" {
        render.legend = colors.legend();
    } else {
        let zones = zone_colors(settings.palette);
        render.legend = ["10", "9", "8", "7", "6 or lower"]
            .into_iter()
            .zip(zones.iter())
            .map(|(label, color)| LegendEntry::new(label, *color))
            .collect();
    }
    render
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::LiveTrace;

    fn target() -> Target {
        serde_json::from_str(include_str!(
            "../../../data/targets/issf_10m_air_pistol.json"
        ))
        .expect("target")
    }

    /// 0.5 s stationary at the centre, then 0.5 s at 100 mm/s (100 Hz).
    fn hold_then_move() -> LiveTrace {
        let mut trace = LiveTrace::default();
        for index in 0..=100_i64 {
            let x = (index - 50).max(0) as f64;
            trace.push(x, 0.0, index * 10_000, index as u64 + 1);
        }
        trace
    }

    fn styled(trace: &LiveTrace, settings: &DisplaySettings) -> TraceRender {
        style_trace(trace.render(), settings, &target(), (0.0, 0.0), None)
    }

    /// The UI validates the display settings for each drawn frame. One
    /// generation of the settings schema takes some milliseconds, so 2000
    /// validations are fast only when they share one schema.
    #[test]
    fn nfr_perf_005_the_check_of_the_display_settings_is_fast() {
        let settings = DisplaySettings::default();
        let started = std::time::Instant::now();
        for _ in 0..2_000 {
            settings.validate().expect("valid");
        }
        let took = started.elapsed();
        eprintln!("2000 validations took {took:?}");
        assert!(took < std::time::Duration::from_secs(2), "{took:?}");
    }

    #[test]
    fn nfr_main_003_stored_display_settings_take_schema_defaults_per_field() {
        let schema = Settings::default().display;
        let defaults = DisplaySettings::default();
        assert_eq!(defaults.line_width, schema.trace_line_width_px);
        assert_eq!(defaults.shot_scope, schema.show_shots);
        // The old stored value `all` reads as `session`. A line width
        // outside the schema range gives the schema default; the other
        // stored fields stay.
        let stored = serde_json::json!({
            "shot_scope": "all",
            "line_width": 8.0,
            "show_rings": false,
        });
        let read = DisplaySettings::from_stored(&stored);
        assert_eq!(read.shot_scope, ShowShots::Session);
        assert_eq!(read.line_width, schema.trace_line_width_px);
        assert!(!read.show_rings);
        let width = DisplaySettings::from_stored(&serde_json::json!({"line_width": 6.0}));
        assert_eq!(width.line_width, 6.0);
        assert_eq!(
            serde_json::to_value(&read).expect("json")["shot_scope"],
            "session"
        );
        let text = DisplaySettings::from_stored(&serde_json::Value::Null);
        assert_eq!(text.line_width, defaults.line_width);
    }

    #[test]
    fn fr_live_002_speed_colors_scale_to_the_fastest_movement_of_the_trace() {
        let settings = DisplaySettings {
            color_mode: "speed".into(),
            ..Default::default()
        };
        let render = styled(&hold_then_move(), &settings);
        assert_eq!(render.segments[0].color, speed_color(0.0));
        assert_eq!(render.segments.last().expect("segment").color, "#e5383b");
        let gradient = render.gradient.expect("speed legend");
        assert!((gradient.max - 100.0).abs() < 1e-6, "max {}", gradient.max);
        assert_eq!(
            gradient
                .ticks
                .iter()
                .map(|tick| tick.label.as_str())
                .collect::<Vec<_>>(),
            ["0", "20", "40", "60", "80", "100"]
        );
        assert!(render.legend.is_empty());
        // A slower trace re-scales: its own fastest movement is red again.
        let mut slow = LiveTrace::default();
        for index in 0..=100_i64 {
            slow.push(index as f64 * 0.1, 0.0, index * 10_000, index as u64 + 1);
        }
        let render = styled(&slow, &settings);
        assert!((render.gradient.expect("legend").max - 10.0).abs() < 1e-6);
        assert_eq!(render.segments[50].color, "#e5383b");
        // Replay keeps the complete trace's scale via the override.
        let full_max = trace_speed_max(&hold_then_move().render());
        let replay = style_trace(
            hold_then_move().render_at(300_000),
            &settings,
            &target(),
            (0.0, 0.0),
            Some(full_max),
        );
        assert!((replay.gradient.expect("legend").max - 100.0).abs() < 1e-6);
    }

    #[test]
    fn fr_live_002_fixed_speed_scale_uses_rings_per_second() {
        let settings = DisplaySettings {
            color_mode: "speed".into(),
            speed_scale: crate::settings::SpeedScale::Fixed,
            speed_max_rings_s: 25.0,
            ..Default::default()
        };
        // AP ring width 8 mm → 200 mm/s; 100 mm/s is the middle stop.
        let render = styled(&hold_then_move(), &settings);
        assert!((render.gradient.as_ref().expect("legend").max - 200.0).abs() < 1e-9);
        assert_eq!(render.segments[90].color, "#3fb950");
    }

    #[test]
    fn fr_live_002_speed_legend_ticks_are_nice_numbers() {
        let labels = |maximum: f64| {
            speed_legend(maximum)
                .ticks
                .into_iter()
                .map(|tick| tick.label)
                .collect::<Vec<_>>()
        };
        assert_eq!(labels(87.0), ["0", "20", "40", "60", "80"]);
        assert_eq!(labels(0.37), ["0", "0.1", "0.2", "0.3"]);
        assert_eq!(labels(12.0), ["0", "2.5", "5", "7.5", "10"]);
        assert_eq!(labels(1234.0), ["0", "250", "500", "750", "1000"]);
        let legend = speed_legend(0.0);
        assert_eq!(legend.max, 1.0);
        assert_eq!(legend.ticks.last().expect("tick").offset, 1.0);
        assert_eq!(speed_color(f64::NAN), speed_color(0.0));
    }

    #[test]
    fn fr_live_002_trace_history_limit_drops_the_oldest_part() {
        let settings = DisplaySettings {
            max_trace_s: 0.25,
            ..Default::default()
        };
        let render = styled(&hold_then_move(), &settings);
        assert_eq!(render.segments[0].from.t_us, 750_000);
        assert!((render.segments[0].from.x_mm - 25.0).abs() < 1e-9);
        assert_eq!(render.segments.last().expect("segment").to.t_us, 1_000_000);
        let unlimited = styled(&hold_then_move(), &DisplaySettings::default());
        assert_eq!(unlimited.segments[0].from.t_us, 0);
        for invalid in [-1.0, MAX_TRACE_S_LIMIT + 1.0, f64::NAN] {
            assert!(DisplaySettings {
                max_trace_s: invalid,
                ..Default::default()
            }
            .validate()
            .is_err());
        }
    }

    #[test]
    fn fr_live_002_yellow_band_starts_at_the_control_time() {
        let mut trace = hold_then_move();
        trace.set_control_ms(500).expect("control");
        trace.shot(1_000_000);
        let render = styled(&trace, &DisplaySettings::default());
        assert_eq!(render.control_us, 500_000);
        assert_eq!(render.legend[1].label, "-0.5 to -0.25 s");
        let color_at = |t_us: i64| {
            render
                .segments
                .iter()
                .find(|segment| segment.from.t_us == t_us)
                .expect("segment")
                .color
                .clone()
        };
        assert_eq!(color_at(490_000), "#29a34a");
        assert_eq!(color_at(500_000), "#f2c230");
        assert_eq!(color_at(750_000), "#2687ed");
        assert!(trace.set_control_ms(1).is_err());
        trace.reset();
        assert_eq!(trace.control_us(), 500_000, "control time survives reset");
    }

    #[test]
    fn fr_live_002_score_colors_fade_and_validation_are_shared_core_rules() {
        let settings = DisplaySettings {
            color_mode: "score".into(),
            ..Default::default()
        };
        assert_eq!(
            styled(&hold_then_move(), &settings).segments[0].color,
            "#29a34a"
        );
        let fade = DisplaySettings {
            fade_colors: true,
            ..Default::default()
        };
        let point = TracePoint {
            x_mm: 0.0,
            y_mm: 0.0,
            t_us: 1_000_000,
            seq: 1,
            break_before: false,
            interpolated_join: false,
        };
        let faded = color(
            point,
            0.0,
            &ColorContext {
                shot: Some(2_000_000),
                control_us: 1_000_000,
                settings: &fade,
                target: &target(),
                center: (0.0, 0.0),
                speed_max: 1.0,
            },
        );
        assert_ne!(faded, "#29a34a");
        assert_ne!(faded, "#f2c230");
        for invalid in [
            DisplaySettings {
                line_width: f64::NAN,
                ..Default::default()
            },
            DisplaySettings {
                line_width: 0.5,
                ..Default::default()
            },
        ] {
            assert!(invalid.validate().is_err());
        }
        assert!(serde_json::from_str::<DisplaySettings>(r#"{"shot_scope":"some"}"#).is_err());
        assert!(DisplaySettings {
            shot_scope: ShowShots::None,
            ..Default::default()
        }
        .validate()
        .is_ok());
        let mut ghost = LiveTrace::default();
        ghost.push(0.0, 0.0, 0, 1);
        ghost.push(1.0, 0.0, 30_000, 2);
        ghost.shot(30_000);
        ghost.observe_absence(2_000_000);
        ghost.advance(3_500_000);
        ghost.push(0.0, 0.0, 3_600_000, 3);
        let styled = style_trace(
            ghost.render(),
            &DisplaySettings::default(),
            &target(),
            (0.0, 0.0),
            None,
        );
        assert_eq!(styled.ghost_segments[0].color, "#2687ed");
    }
}

#[cfg(test)]
#[path = "display_palette_tests.rs"]
mod palette_tests;

/// Shot marker and trace heading of the display settings (FR-SET-006).
#[cfg(test)]
mod display_page_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn fr_set_006_display_defaults_come_from_the_schema() {
        let schema = crate::settings::DisplaySettings::default();
        let display = DisplaySettings::default();
        assert_eq!(display.shot_marker, schema.shot_marker);
        assert_eq!(display.trace_heading_ms, schema.trace_heading_ms);
    }

    #[test]
    fn fr_set_006_display_stored_values_are_read_and_checked() {
        let stored = DisplaySettings::from_stored(
            &json!({"shot_marker": "fixed_px", "trace_heading_ms": 200}),
        );
        assert_eq!(stored.shot_marker, ShotMarker::FixedPx);
        assert_eq!(stored.trace_heading_ms, 200);
        // Out of the schema range or not a known value: the default.
        let scale =
            DisplaySettings::from_stored(&json!({"speed_scale": "fast", "max_trace_s": 121}));
        assert_eq!(scale.speed_scale, DisplaySettings::default().speed_scale);
        assert_eq!(scale.max_trace_s, DisplaySettings::default().max_trace_s);
        let bad =
            DisplaySettings::from_stored(&json!({"shot_marker": "huge", "trace_heading_ms": 501}));
        assert_eq!(bad.shot_marker, DisplaySettings::default().shot_marker);
        assert_eq!(
            bad.trace_heading_ms,
            DisplaySettings::default().trace_heading_ms
        );
        let invalid = DisplaySettings {
            trace_heading_ms: 501,
            ..DisplaySettings::default()
        };
        assert_eq!(invalid.validate(), Err("Invalid trace heading"));
    }
}
