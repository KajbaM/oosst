//! Time colour model of the trace (FR-PAR-002, docs/13 §10.2) and the
//! colour-vision-safe palette (`display.palette = cvd_safe`).
//!
//! The model has a before-shot colour, an after-shot colour and an ordered
//! list of intervals relative to the shot time. A later interval wins where
//! intervals overlap. The presets "OOSST default" and "SCATT classic" and a
//! custom `display.trace_colors` value all use this model.

use crate::settings::{ColorInterval, Settings, TraceColors};
use crate::trace::LegendEntry;

/// Preset colours (docs/13 §10.2).
pub const GREEN: &str = "#29a34a";
pub const YELLOW: &str = "#f2c230";
pub const BLUE: &str = "#2687ed";
pub const RED: &str = "#ed3939";
pub const MAGENTA: &str = "#d83bd2";

/// The colour-vision-safe palette: the Okabe–Ito colours without black,
/// because the trace is drawn on the black aiming area.
pub const CVD_PALETTE: [&str; 7] = [
    "#e69f00", "#56b4e9", "#009e73", "#f0e442", "#0072b2", "#d55e00", "#cc79a7",
];

/// One interval of the model, in µs relative to the shot: `[begin, end)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeInterval {
    pub begin_us: i64,
    pub end_us: i64,
    pub color: String,
}

impl TimeInterval {
    fn new(begin_us: i64, end_us: i64, color: &str) -> Self {
        Self {
            begin_us,
            end_us,
            color: color.to_owned(),
        }
    }

    fn is_empty(&self) -> bool {
        self.begin_us >= self.end_us
    }
}

/// The colour-interval model (FR-PAR-002).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimeColorModel {
    pub before: String,
    pub after: String,
    pub intervals: Vec<TimeInterval>,
}

/// Start of the blue "release" band before the shot, in µs.
fn release_band_us(classic: bool) -> i64 {
    if classic {
        -200_000
    } else {
        -250_000
    }
}

/// Seconds formatted without a trailing `.0` ("1", "2.5").
pub(crate) fn seconds_label(us: i64) -> String {
    let ms = (us.abs() + 500) / 1000;
    let text = format!("{}.{:03}", ms / 1000, ms % 1000);
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Seconds relative to the shot with a sign: "-0.25", "0", "+1".
fn signed_seconds(us: i64) -> String {
    match us.signum() {
        -1 => format!("-{}", seconds_label(us)),
        1 => format!("+{}", seconds_label(us)),
        _ => "0".into(),
    }
}

fn rgb(color: &str) -> Option<[i32; 3]> {
    if color.len() != 7 || !color.starts_with('#') {
        return None;
    }
    let channel = |offset: usize| {
        color
            .get(offset..offset + 2)
            .and_then(|text| u8::from_str_radix(text, 16).ok())
            .map(i32::from)
    };
    Some([channel(1)?, channel(3)?, channel(5)?])
}

/// The colour of [`CVD_PALETTE`] nearest to `color` (squared RGB distance;
/// the first entry wins a tie). A text that is not `#rrggbb` stays.
pub fn nearest_cvd(color: &str) -> String {
    let Some(wanted) = rgb(color) else {
        return color.to_owned();
    };
    let distance = |candidate: &str| {
        rgb(candidate).map_or(i32::MAX, |have| {
            (0..3)
                .map(|index| (have[index] - wanted[index]) * (have[index] - wanted[index]))
                .sum()
        })
    };
    CVD_PALETTE
        .iter()
        .min_by_key(|candidate| distance(candidate))
        .map_or_else(|| color.to_owned(), |best| (*best).to_owned())
}

/// Checks a custom `display.trace_colors` value: the schema range and
/// colour format, and each interval begins before it ends.
pub fn validate_trace_colors(colors: &TraceColors) -> Result<(), &'static str> {
    let value = serde_json::to_value(colors).map_err(|_| "Invalid trace colors")?;
    Settings::validate_leaf("display.trace_colors", &value).map_err(|_| "Invalid trace colors")?;
    if colors
        .intervals
        .iter()
        .any(|interval| interval.begin_ms >= interval.end_ms)
    {
        return Err("Each color interval must begin before it ends");
    }
    Ok(())
}

impl TimeColorModel {
    /// Preset "OOSST default" (`classic = false`) or "SCATT classic"
    /// (`classic = true`) for the control time C (`control_us`).
    pub fn preset(classic: bool, control_us: i64) -> Self {
        let release = release_band_us(classic);
        let mut intervals = vec![
            TimeInterval::new(-control_us, release, YELLOW),
            TimeInterval::new((-control_us).max(release), 0, BLUE),
        ];
        if !classic {
            intervals.push(TimeInterval::new(0, 1_000_000, RED));
        }
        Self {
            before: GREEN.into(),
            after: if classic { RED } else { MAGENTA }.into(),
            intervals,
        }
    }

    /// The model of a custom `display.trace_colors` value.
    pub fn custom(colors: &TraceColors) -> Self {
        Self {
            before: colors.before.to_ascii_lowercase(),
            after: colors.after.to_ascii_lowercase(),
            intervals: colors
                .intervals
                .iter()
                .map(|interval| TimeInterval {
                    begin_us: i64::from(interval.begin_ms) * 1000,
                    end_us: i64::from(interval.end_ms) * 1000,
                    color: interval.color.to_ascii_lowercase(),
                })
                .collect(),
        }
    }

    /// The model as a `display.trace_colors` value (the start of a custom
    /// preset). Empty intervals are left out.
    pub fn to_settings(&self) -> TraceColors {
        TraceColors {
            before: self.before.clone(),
            after: self.after.clone(),
            intervals: self
                .intervals
                .iter()
                .filter(|interval| !interval.is_empty())
                .map(|interval| ColorInterval {
                    begin_ms: i32::try_from(interval.begin_us / 1000).unwrap_or(i32::MIN),
                    end_ms: i32::try_from(interval.end_us / 1000).unwrap_or(i32::MAX),
                    color: interval.color.clone(),
                })
                .collect(),
        }
    }

    /// The same model with each colour replaced by the nearest colour of
    /// the colour-vision-safe palette.
    pub fn cvd_safe(&self) -> Self {
        Self {
            before: nearest_cvd(&self.before),
            after: nearest_cvd(&self.after),
            intervals: self
                .intervals
                .iter()
                .map(|interval| TimeInterval {
                    color: nearest_cvd(&interval.color),
                    ..interval.clone()
                })
                .collect(),
        }
    }

    /// The colour of a sample at `t_us`. Before a shot exists, all samples
    /// have the before-shot colour.
    pub fn color_at(&self, t_us: i64, shot_t_us: Option<i64>) -> &str {
        let Some(shot) = shot_t_us else {
            return &self.before;
        };
        let relative = t_us.saturating_sub(shot);
        self.intervals
            .iter()
            .rev()
            .find(|interval| interval.begin_us <= relative && relative < interval.end_us)
            .map_or(
                if relative < 0 {
                    &self.before
                } else {
                    &self.after
                },
                |interval| &interval.color,
            )
    }

    /// The times (relative to the shot, µs, ascending) where the colour can
    /// change.
    pub fn boundaries(&self) -> Vec<i64> {
        let mut edges: Vec<i64> = self
            .intervals
            .iter()
            .filter(|interval| !interval.is_empty())
            .flat_map(|interval| [interval.begin_us, interval.end_us])
            .chain([0])
            .collect();
        edges.sort_unstable();
        edges.dedup();
        edges
    }

    /// Legend entries: "Before", one entry per interval, and "After".
    pub fn legend(&self) -> Vec<LegendEntry> {
        let mut legend = vec![LegendEntry::new("Before", self.before.clone())];
        for interval in self
            .intervals
            .iter()
            .filter(|interval| !interval.is_empty())
        {
            legend.push(LegendEntry::new(
                format!(
                    "{} to {} s",
                    signed_seconds(interval.begin_us),
                    signed_seconds(interval.end_us)
                ),
                interval.color.clone(),
            ));
        }
        let last_end = self
            .intervals
            .iter()
            .filter(|interval| !interval.is_empty())
            .map(|interval| interval.end_us)
            .max()
            .unwrap_or(0);
        let after = if last_end > 0 {
            format!("After {} s", signed_seconds(last_end))
        } else {
            "After".into()
        };
        legend.push(LegendEntry::new(after, self.after.clone()));
        legend
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom() -> TraceColors {
        TraceColors {
            before: "#29A34A".into(),
            after: "#ed3939".into(),
            intervals: vec![
                ColorInterval {
                    begin_ms: -1000,
                    end_ms: -200,
                    color: "#f2c230".into(),
                },
                ColorInterval {
                    begin_ms: -300,
                    end_ms: 0,
                    color: "#00ffff".into(),
                },
            ],
        }
    }

    #[test]
    fn fr_par_002_presets_follow_the_documented_intervals() {
        let oosst = TimeColorModel::preset(false, 1_000_000);
        let shot = Some(2_000_000);
        for (at, color) in [
            (999_999, GREEN),
            (1_000_000, YELLOW),
            (1_749_999, YELLOW),
            (1_750_000, BLUE),
            (2_000_000, RED),
            (2_999_999, RED),
            (3_000_000, MAGENTA),
        ] {
            assert_eq!(oosst.color_at(at, shot), color, "at {at}");
        }
        assert_eq!(oosst.color_at(3_000_000, None), GREEN);
        let classic = TimeColorModel::preset(true, 1_000_000);
        assert_eq!(classic.color_at(1_799_999, shot), YELLOW);
        assert_eq!(classic.color_at(1_800_000, shot), BLUE);
        assert_eq!(classic.color_at(9_000_000, shot), RED);
        // A control time shorter than the release band: green up to −C.
        let short = TimeColorModel::preset(false, 200_000);
        assert_eq!(short.color_at(1_790_000, shot), GREEN);
        assert_eq!(short.color_at(1_800_000, shot), BLUE);
        assert_eq!(short.boundaries(), vec![-200_000, 0, 1_000_000]);
        let labels: Vec<String> = oosst
            .legend()
            .into_iter()
            .map(|entry| entry.label)
            .collect();
        assert_eq!(
            labels,
            [
                "Before",
                "-1 to -0.25 s",
                "-0.25 to 0 s",
                "0 to +1 s",
                "After +1 s"
            ]
        );
        assert_eq!(
            classic.legend().last().map(|entry| entry.label.clone()),
            Some("After".into())
        );
    }

    #[test]
    fn fr_par_002_custom_interval_colours_the_samples_inside_it() {
        let model = TimeColorModel::custom(&custom());
        let shot = Some(5_000_000);
        assert_eq!(model.color_at(3_000_000, shot), "#29a34a");
        assert_eq!(model.color_at(4_000_000, shot), "#f2c230");
        // The later interval wins where the two overlap.
        assert_eq!(model.color_at(4_700_000, shot), "#00ffff");
        assert_eq!(model.color_at(4_999_999, shot), "#00ffff");
        assert_eq!(model.color_at(5_000_000, shot), "#ed3939");
        assert_eq!(model.color_at(4_700_000, None), "#29a34a");
        assert_eq!(model.boundaries(), vec![-1_000_000, -300_000, -200_000, 0]);
        assert_eq!(model.legend()[2].label, "-0.3 to 0 s");
        assert_eq!(model.to_settings().intervals[1].begin_ms, -300);
        assert!(validate_trace_colors(&custom()).is_ok());
        let mut reversed = custom();
        reversed.intervals[1].begin_ms = 0;
        assert!(validate_trace_colors(&reversed).is_err());
        let mut colour = custom();
        colour.before = "green".into();
        assert!(validate_trace_colors(&colour).is_err());
    }

    #[test]
    fn fr_par_002_cvd_palette_maps_every_colour_into_the_palette() {
        for model in [
            TimeColorModel::preset(false, 1_000_000),
            TimeColorModel::preset(true, 1_000_000),
            TimeColorModel::custom(&custom()),
        ] {
            let safe = model.cvd_safe();
            let colors = std::iter::once(&safe.before)
                .chain(std::iter::once(&safe.after))
                .chain(safe.intervals.iter().map(|interval| &interval.color));
            for color in colors {
                assert!(CVD_PALETTE.contains(&color.as_str()), "{color}");
            }
        }
        // The five preset colours stay five different colours.
        let safe = TimeColorModel::preset(false, 1_000_000).cvd_safe();
        let mut colors: Vec<&str> = safe
            .legend()
            .iter()
            .map(|entry| CVD_PALETTE.iter().position(|item| *item == entry.color))
            .map(|index| index.map_or("", |index| CVD_PALETTE[index]))
            .collect();
        colors.sort_unstable();
        colors.dedup();
        assert_eq!(colors.len(), 5);
        assert_eq!(nearest_cvd("#00ffff"), "#56b4e9");
    }
}
