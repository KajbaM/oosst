use crate::{
    score_shot,
    trace::{time_color, LegendEntry, TracePoint, TraceRender},
    Target,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct DisplaySettings {
    pub line_width: f64,
    pub show_scores: bool,
    pub show_rings: bool,
    pub paper_color: String,
    pub color_mode: String,
    pub fade_colors: bool,
    pub speed_max_rings_s: f64,
    pub shot_scope: String,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            line_width: 2.4,
            show_scores: false,
            show_rings: true,
            paper_color: "#edece5".into(),
            color_mode: "time".into(),
            fade_colors: false,
            speed_max_rings_s: 6.0,
            shot_scope: "all".into(),
        }
    }
}

impl DisplaySettings {
    pub fn validate(&self) -> Result<(), &'static str> {
        if !self.line_width.is_finite() || !(0.5..=12.0).contains(&self.line_width) {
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
        if !["all", "series", "last", "selected"].contains(&self.shot_scope.as_str()) {
            return Err("Invalid shot scope");
        }
        if !self.speed_max_rings_s.is_finite() || !(0.5..=100.0).contains(&self.speed_max_rings_s) {
            return Err("Invalid speed color range");
        }
        Ok(())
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

fn zone(target: &Target, point: TracePoint, center: (f64, f64)) -> String {
    let score = score_shot(
        target,
        point.x_mm - center.0,
        point.y_mm - center.1,
        target.default_projectile_diameter_mm,
    )
    .map_or(0, |score| score.score_int);
    match score {
        10.. => "#29a34a",
        9 => "#a3d638",
        8 => "#f2c230",
        7 => "#f08c32",
        _ => "#ed3939",
    }
    .to_owned()
}

fn color(
    point: TracePoint,
    shot: Option<i64>,
    classic: bool,
    settings: &DisplaySettings,
    target: &Target,
    speed: f64,
    center: (f64, f64),
) -> String {
    match settings.color_mode.as_str() {
        "speed" => {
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
            let maximum = ((nine - ten) * 0.5).max(0.1) * settings.speed_max_rings_s;
            blend("#2687ed", "#ed3939", speed / maximum)
        }
        "score" => zone(target, point, (0.0, 0.0)),
        "group" => zone(target, point, center),
        _ => {
            if settings.fade_colors {
                if let Some(shot) = shot {
                    for edge in [
                        -1_000_000,
                        if classic { -200_000 } else { -250_000 },
                        0,
                        1_000_000,
                    ] {
                        if classic && edge == 1_000_000 {
                            continue;
                        }
                        let at = shot.saturating_add(edge);
                        if (at.saturating_sub(50_000)..=at.saturating_add(50_000))
                            .contains(&point.t_us)
                        {
                            return blend(
                                time_color(at.saturating_sub(1), Some(shot), classic),
                                time_color(at, Some(shot), classic),
                                (point.t_us - at + 50_000) as f64 / 100_000.0,
                            );
                        }
                    }
                }
            }
            time_color(point.t_us, shot, classic).into()
        }
    }
}

pub fn style_trace(
    mut render: TraceRender,
    settings: &DisplaySettings,
    target: &Target,
    classic: bool,
    center: (f64, f64),
) -> TraceRender {
    let style_segments = |segments: &mut [crate::trace::TraceSegment], shot_us: Option<i64>| {
        let mut last_speed = None;
        for segment in segments {
            let delta = segment.to.t_us - segment.from.t_us;
            let dx = segment.to.x_mm - segment.from.x_mm;
            let dy = segment.to.y_mm - segment.from.y_mm;
            let speed = if delta > 0 {
                libm::sqrt(dx * dx + dy * dy) * 1_000_000.0 / delta as f64
            } else {
                0.0
            };
            segment.color = color(
                segment.from,
                shot_us,
                classic,
                settings,
                target,
                if settings.fade_colors {
                    last_speed.unwrap_or(speed)
                } else {
                    speed
                },
                center,
            );
            segment.end_color = if settings.fade_colors {
                color(
                    segment.to, shot_us, classic, settings, target, speed, center,
                )
            } else {
                segment.color.clone()
            };
            last_speed = Some(speed);
        }
        last_speed
    };
    let last_speed = style_segments(&mut render.segments, render.shot_t_us);
    style_segments(&mut render.ghost_segments, render.ghost_shot_t_us);
    if let Some(head) = render.head {
        render.head_color = color(
            head,
            render.shot_t_us,
            classic,
            settings,
            target,
            last_speed.unwrap_or(0.0),
            center,
        );
    }
    if settings.color_mode == "speed" {
        render.legend = vec![
            LegendEntry {
                label: "Slow",
                color: "#2687ed",
            },
            LegendEntry {
                label: "Fast",
                color: "#ed3939",
            },
        ];
    } else if settings.color_mode != "time" {
        render.legend = vec![
            LegendEntry {
                label: "10",
                color: "#29a34a",
            },
            LegendEntry {
                label: "9",
                color: "#a3d638",
            },
            LegendEntry {
                label: "8",
                color: "#f2c230",
            },
            LegendEntry {
                label: "7",
                color: "#f08c32",
            },
            LegendEntry {
                label: "6 or lower",
                color: "#ed3939",
            },
        ];
    }
    render
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fr_live_002_speed_and_score_colors_and_fade_are_shared_core_rules() {
        let target: Target = serde_json::from_str(include_str!(
            "../../../oosst-spec/data/targets/issf_10m_air_pistol.json"
        ))
        .expect("target");
        let mut trace = crate::trace::LiveTrace::default();
        trace.push(0.0, 0.0, 0, 1);
        trace.push(0.0, 0.0, 10_000, 2);
        let settings = DisplaySettings {
            color_mode: "speed".into(),
            ..Default::default()
        };
        assert_eq!(
            style_trace(trace.render(false), &settings, &target, false, (0.0, 0.0)).segments[0]
                .color,
            "#2687ed"
        );
        trace.push(50.0, 0.0, 20_000, 3);
        assert_eq!(
            style_trace(trace.render(false), &settings, &target, false, (0.0, 0.0)).segments[1]
                .color,
            "#ed3939"
        );
        let settings = DisplaySettings {
            color_mode: "score".into(),
            ..Default::default()
        };
        assert_eq!(
            style_trace(trace.render(false), &settings, &target, false, (0.0, 0.0)).segments[0]
                .color,
            "#29a34a"
        );
        let settings = DisplaySettings {
            fade_colors: true,
            ..Default::default()
        };
        let point = TracePoint {
            x_mm: 0.0,
            y_mm: 0.0,
            t_us: 1_000_000,
            seq: 1,
            break_before: false,
        };
        let faded = color(
            point,
            Some(2_000_000),
            false,
            &settings,
            &target,
            0.0,
            (0.0, 0.0),
        );
        assert_ne!(faded, "#29a34a");
        assert_ne!(faded, "#f2c230");
        assert!(DisplaySettings {
            line_width: f64::NAN,
            ..Default::default()
        }
        .validate()
        .is_err());
        let mut ghost = crate::trace::LiveTrace::default();
        ghost.push(0.0, 0.0, 0, 1);
        ghost.push(1.0, 0.0, 30_000, 2);
        ghost.shot(30_000);
        ghost.observe_absence(2_000_000);
        ghost.advance(3_500_000);
        ghost.push(0.0, 0.0, 3_600_000, 3);
        let styled = style_trace(
            ghost.render(false),
            &DisplaySettings::default(),
            &target,
            false,
            (0.0, 0.0),
        );
        assert_eq!(styled.ghost_segments[0].color, "#2687ed");
    }
}
