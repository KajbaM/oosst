//! Tests of the palette and the custom colour intervals of the styled
//! trace (FR-PAR-002).

use super::*;
use crate::settings::ColorInterval;
use crate::time_colors::CVD_PALETTE;
use crate::trace::LiveTrace;

fn target() -> Target {
    serde_json::from_str(include_str!(
        "../../../oosst-spec/data/targets/issf_10m_air_pistol.json"
    ))
    .expect("target")
}

/// Styles the trace as the WASM `render_styled_json` does.
fn styled(trace: &LiveTrace, settings: &DisplaySettings) -> TraceRender {
    let colors = settings.time_colors(false, trace.control_us());
    style_trace_with(
        trace.render_with(&colors, settings.smoothing),
        settings,
        &target(),
        &colors,
        (0.0, 0.0),
        None,
    )
}

/// 2 s at 100 Hz on a line from (−20, 0) to (20, 0) mm; shot at 1.5 s.
fn sweep() -> LiveTrace {
    let mut trace = LiveTrace::default();
    for index in 0..=200_i64 {
        trace.push(
            -20.0 + 0.2 * index as f64,
            0.0,
            index * 10_000,
            index as u64 + 1,
        );
    }
    trace.shot(1_500_000);
    trace
}

fn custom() -> TraceColors {
    TraceColors {
        before: "#29a34a".into(),
        after: "#ed3939".into(),
        intervals: vec![ColorInterval {
            begin_ms: -300,
            end_ms: 0,
            color: "#00ffff".into(),
        }],
    }
}

#[test]
fn nfr_main_003_new_display_fields_take_the_schema_defaults() {
    let schema = Settings::default().display;
    let defaults = DisplaySettings::default();
    assert_eq!(defaults.palette, schema.palette);
    assert_eq!(defaults.trace_colors, schema.trace_colors);
    assert_eq!(defaults.smoothing, schema.smoothing);
    let stored = DisplaySettings::from_stored(&serde_json::json!({
        "palette": "cvd_safe",
        "smoothing": "one_euro",
        "trace_colors": {"before": "#000000", "after": "#ffffff", "intervals": [
            {"begin_ms": 0, "end_ms": -10, "color": "#00ffff"}
        ]},
    }));
    assert_eq!(stored.palette, Palette::CvdSafe);
    assert_eq!(stored.smoothing, Smoothing::OneEuro);
    // An interval that ends before it begins is not valid: the default stays.
    assert_eq!(stored.trace_colors, None);
}

#[test]
fn fr_par_002_custom_interval_recolours_the_samples_before_the_shot() {
    let settings = DisplaySettings {
        trace_colors: Some(custom()),
        ..Default::default()
    };
    let render = styled(&sweep(), &settings);
    let color_at = |t_us: i64| {
        render
            .segments
            .iter()
            .find(|segment| segment.from.t_us <= t_us && t_us < segment.to.t_us)
            .map(|segment| segment.color.clone())
            .expect("segment")
    };
    assert_eq!(color_at(1_100_000), "#29a34a");
    assert_eq!(color_at(1_200_000), "#00ffff");
    assert_eq!(color_at(1_499_999), "#00ffff");
    assert_eq!(color_at(1_500_000), "#ed3939");
    // The segments break at the interval edges, not at the preset edges.
    assert!(render
        .segments
        .iter()
        .any(|segment| segment.from.t_us == 1_200_000));
    assert!(!render
        .segments
        .iter()
        .any(|segment| segment.from.t_us == 1_250_000 && segment.to.t_us != 1_260_000));
    let labels: Vec<&str> = render
        .legend
        .iter()
        .map(|entry| entry.label.as_str())
        .collect();
    assert_eq!(labels, ["Before", "-0.3 to 0 s", "After"]);
}

#[test]
fn fr_par_002_cvd_palette_colours_every_mode_from_the_safe_palette() {
    for (mode, trace_colors) in [
        ("time", None),
        ("time", Some(custom())),
        ("score", None),
        ("group", None),
    ] {
        let settings = DisplaySettings {
            color_mode: mode.into(),
            palette: Palette::CvdSafe,
            trace_colors,
            ..Default::default()
        };
        let render = styled(&sweep(), &settings);
        for color in render
            .segments
            .iter()
            .map(|segment| &segment.color)
            .chain(render.legend.iter().map(|entry| &entry.color))
        {
            assert!(CVD_PALETTE.contains(&color.as_str()), "{mode}: {color}");
        }
    }
    let speed = styled(
        &sweep(),
        &DisplaySettings {
            color_mode: "speed".into(),
            palette: Palette::CvdSafe,
            ..Default::default()
        },
    );
    let stops: Vec<&str> = speed
        .gradient
        .as_ref()
        .expect("gradient")
        .stops
        .iter()
        .map(|stop| stop.color.as_str())
        .collect();
    assert!(stops.iter().all(|color| CVD_PALETTE.contains(color)));
}
