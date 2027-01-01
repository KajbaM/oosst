//! Session export files (FR-DATA-004, FR-REP-007; `docs/design/16` §7).
//!
//! The functions take plain input structs and return text or JSON values.
//! They do no I/O (A1). The browser calls them through WASM, so the station
//! UI and a browser-only mode write the same files (A2).
//!
//! CSV follows RFC 4180: a comma separator, CRLF line ends, a header row,
//! and double quotes around a field with a comma, a quote, CR or LF.
//! Scores stay integer tenths; only `score_dec` formats them (A16).
//! [`CsvFormat::DecimalComma`] is for a spreadsheet of a region with a
//! decimal comma: it reads "1.250" as 1250 and a comma as a decimal sign.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{json, Value};

use crate::geometry::direction_deg;
use crate::metrics::definitions;

mod results;
pub use results::{results_csv, ResultLine, RESULT_COLUMNS};

/// Schema id of the JSON summary (A12).
pub const SUMMARY_SCHEMA: &str = "oosst.summary.v1";

/// Fixed columns of the shots CSV (docs/16 §7), before the metric keys.
pub const SHOT_COLUMNS: [&str; 18] = [
    "session_id",
    "date",
    "shooter",
    "discipline",
    "phase",
    "series",
    "number",
    "kind",
    "status",
    "t_s",
    "x_mm",
    "y_mm",
    "dist_mm",
    "direction_deg",
    "score_int",
    "score_dec",
    "inner_ten",
    "out_of_window",
];

/// Columns of the trace CSV.
pub const TRACE_COLUMNS: [&str; 7] = ["shot", "t_s", "rel_s", "x_mm", "y_mm", "flags", "kind"];

/// Session metadata of an export.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ExportSession {
    pub id: String,
    #[serde(default)]
    pub title: String,
    /// Session start, RFC 3339 UTC.
    #[serde(default)]
    pub started_utc: String,
    #[serde(default)]
    pub shooter: Option<String>,
    #[serde(default)]
    pub discipline: Option<String>,
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub target_id: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub elapsed_us: Option<i64>,
}

/// One stored shot with its metric values.
#[derive(Debug, Clone, Deserialize)]
pub struct ExportShot {
    /// Stable record number.
    pub number: u32,
    /// Number within the kind; `None` while the shot is deleted.
    #[serde(default)]
    pub display_number: Option<u32>,
    /// Position of the phase in the session, from 0. A target change is no phase.
    #[serde(default)]
    pub run: Option<u32>,
    #[serde(default)]
    pub series_index: Option<u32>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    pub t_us: i64,
    pub x_mm: f64,
    pub y_mm: f64,
    pub score_int: i32,
    pub score_tenths: i32,
    /// The value of the shot in the totals (docs/07 §4.5). `None` is the
    /// score.
    #[serde(default)]
    pub counted_tenths: Option<i32>,
    #[serde(default)]
    pub inner_ten: bool,
    #[serde(default)]
    pub out_of_window: bool,
    #[serde(default)]
    pub metrics: BTreeMap<String, Option<f64>>,
}

/// Input of the shots CSV and the summary.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct ShotsExport {
    pub session: ExportSession,
    #[serde(default)]
    pub shots: Vec<ExportShot>,
}

/// One trace sample.
#[derive(Debug, Clone, Deserialize)]
pub struct ExportTracePoint {
    pub t_us: i64,
    pub x_mm: f64,
    pub y_mm: f64,
    #[serde(default)]
    pub break_before: bool,
}

/// The trace of one shot.
#[derive(Debug, Clone, Deserialize)]
pub struct ExportTrace {
    /// The shot number that the user sees. Each kind starts at 1.
    pub shot: u32,
    #[serde(default)]
    pub kind: Option<String>,
    /// Shot time on the session clock (A7).
    pub t_us: i64,
    #[serde(default)]
    pub points: Vec<ExportTracePoint>,
}

/// Formats integer tenths with one decimal ("10.6"). Implements A16.
#[must_use]
pub fn format_tenths(tenths: i32) -> String {
    let sign = if tenths < 0 { "-" } else { "" };
    let abs = tenths.unsigned_abs();
    format!("{sign}{}.{}", abs / 10, abs % 10)
}

/// The form of a CSV file (docs/16 §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvFormat {
    /// RFC 4180: a comma between the fields and a decimal point.
    Standard,
    /// A semicolon between the fields, a decimal comma, and the UTF-8 mark
    /// at the start of the file.
    DecimalComma,
}

impl CsvFormat {
    fn separator(self) -> char {
        match self {
            Self::Standard => ',',
            Self::DecimalComma => ';',
        }
    }

    /// The start of the file. With the mark, a spreadsheet reads the text
    /// as UTF-8, for example the name of the shooter.
    fn start(self) -> String {
        match self {
            Self::Standard => String::new(),
            Self::DecimalComma => "\u{feff}".to_owned(),
        }
    }

    /// A field of a CSV line, quoted when necessary (RFC 4180).
    fn field(self, cell: &Cell) -> String {
        let text = match (cell, self) {
            (Cell::Number(text), Self::DecimalComma) => text.replace('.', ","),
            (Cell::Number(text) | Cell::Text(text), _) => text.clone(),
        };
        if text.contains([self.separator(), '"', '\r', '\n']) {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            text
        }
    }

    fn line(self, cells: &[Cell]) -> String {
        let fields: Vec<String> = cells.iter().map(|cell| self.field(cell)).collect();
        fields.join(&self.separator().to_string()) + "\r\n"
    }
}

/// One field of a CSV line. Only a number gets the decimal comma.
enum Cell {
    Number(String),
    Text(String),
}

fn header<'a>(names: impl Iterator<Item = &'a str>) -> Vec<Cell> {
    names.map(|name| Cell::Text(name.to_owned())).collect()
}

/// A fixed-point number; empty when not finite; no negative zero.
fn fixed(value: f64, decimals: usize) -> String {
    if !value.is_finite() {
        return String::new();
    }
    let text = format!("{value:.decimals$}");
    if text.starts_with('-') && text[1..].chars().all(|c| c == '0' || c == '.') {
        text[1..].to_owned()
    } else {
        text
    }
}

/// A metric value in the shortest form that reads back exactly.
fn metric(value: Option<f64>) -> String {
    match value {
        Some(value) if value.is_finite() => format!("{value}"),
        _ => String::new(),
    }
}

fn seconds(t_us: i64) -> String {
    // Integer µs to seconds without accumulated rounding (A7).
    let sign = if t_us < 0 { "-" } else { "" };
    let abs = t_us.unsigned_abs();
    format!("{sign}{}.{:06}", abs / 1_000_000, abs % 1_000_000)
}

fn optional<T: ToString>(value: Option<T>) -> String {
    value.map(|item| item.to_string()).unwrap_or_default()
}

/// The metric keys of the registry, in registry order.
#[must_use]
pub fn metric_keys() -> Vec<String> {
    definitions()
        .into_iter()
        .map(|item| item.key.to_owned())
        .collect()
}

struct Derived {
    phase: Option<u32>,
    dist_mm: f64,
    direction: Option<f64>,
}

fn derived(shot: &ExportShot) -> Derived {
    let dist_mm = libm::hypot(shot.x_mm, shot.y_mm);
    let centred = shot.x_mm == 0.0 && shot.y_mm == 0.0;
    let finite = shot.x_mm.is_finite() && shot.y_mm.is_finite();
    Derived {
        phase: shot.run.map(|run| run + 1),
        dist_mm,
        direction: (finite && !centred).then(|| direction_deg(shot.x_mm, shot.y_mm)),
    }
}

/// The shots CSV of a session (FR-DATA-004, docs/16 §7).
#[must_use]
pub fn shots_csv(input: &ShotsExport, format: CsvFormat) -> String {
    use Cell::{Number, Text};
    let keys = metric_keys();
    let names = SHOT_COLUMNS
        .into_iter()
        .chain(keys.iter().map(String::as_str));
    let mut out = format.start() + &format.line(&header(names));
    let session = &input.session;
    for shot in &input.shots {
        let extra = derived(shot);
        let mut row = vec![
            Text(session.id.clone()),
            Text(session.started_utc.clone()),
            Text(session.shooter.clone().unwrap_or_default()),
            Text(session.discipline.clone().unwrap_or_default()),
            Number(optional(extra.phase)),
            Number(optional(shot.series_index)),
            Number(optional(shot.display_number)),
            Text(shot.kind.clone().unwrap_or_default()),
            Text(shot.status.clone().unwrap_or_default()),
            Number(seconds(shot.t_us)),
            Number(fixed(shot.x_mm, 3)),
            Number(fixed(shot.y_mm, 3)),
            Number(fixed(extra.dist_mm, 3)),
            Number(extra.direction.map(|v| fixed(v, 1)).unwrap_or_default()),
            Number(shot.score_int.to_string()),
            Number(format_tenths(shot.score_tenths)),
            Text(shot.inner_ten.to_string()),
            Text(shot.out_of_window.to_string()),
        ];
        row.extend(
            keys.iter()
                .map(|key| Number(metric(shot.metrics.get(key).copied().flatten()))),
        );
        out.push_str(&format.line(&row));
    }
    out
}

/// The trace CSV of one or more shots (FR-DATA-004, docs/16 §7).
#[must_use]
pub fn trace_csv(traces: &[ExportTrace], format: CsvFormat) -> String {
    use Cell::{Number, Text};
    let mut out = format.start() + &format.line(&header(TRACE_COLUMNS.into_iter()));
    for trace in traces {
        for (index, point) in trace.points.iter().enumerate() {
            let flag = if point.break_before && index > 0 {
                "break"
            } else {
                ""
            };
            out.push_str(&format.line(&[
                Number(trace.shot.to_string()),
                Number(seconds(point.t_us)),
                Number(seconds(point.t_us - trace.t_us)),
                Number(fixed(point.x_mm, 3)),
                Number(fixed(point.y_mm, 3)),
                Text(flag.to_owned()),
                Text(trace.kind.clone().unwrap_or_default()),
            ]));
        }
    }
    out
}

/// Phase, kind and series of a summary series.
type SeriesKey = (Option<u32>, String, Option<u32>);

/// The rule for totals (FR-SES-005). A shot without a status counts.
fn is_valid(shot: &ExportShot) -> bool {
    shot.status.as_deref().is_none_or(|status| {
        serde_json::from_value::<crate::session::ShotStatus>(Value::from(status))
            .is_ok_and(crate::session::ShotStatus::counts_in_statistics)
    })
}

/// The JSON summary of a session: metadata, series, shots and metrics, and
/// no raw streams (FR-DATA-004, docs/16 §7). Stamped with the core version (A9).
#[must_use]
pub fn summary(input: &ShotsExport) -> Value {
    let session = &input.session;
    let mut series: BTreeMap<SeriesKey, (u32, i64)> = BTreeMap::new();
    let shots: Vec<Value> = input
        .shots
        .iter()
        .map(|shot| {
            let extra = derived(shot);
            // Calibration shots are in no series (FR-CAL-010).
            let calibration = shot.kind.as_deref() == Some("calibration");
            if is_valid(shot) && !calibration {
                let entry = series
                    .entry((
                        extra.phase,
                        shot.kind.clone().unwrap_or_default(),
                        shot.series_index,
                    ))
                    .or_insert((0, 0));
                entry.0 += 1;
                entry.1 += i64::from(shot.counted_tenths.unwrap_or(shot.score_tenths));
            }
            json!({
                "record": shot.number,
                "number": shot.display_number,
                "phase": extra.phase,
                "series": shot.series_index,
                "kind": shot.kind,
                "status": shot.status,
                "t_us": shot.t_us,
                "x_mm": shot.x_mm,
                "y_mm": shot.y_mm,
                "dist_mm": extra.dist_mm,
                "direction_deg": extra.direction,
                "score_int": shot.score_int,
                "score_tenths": shot.score_tenths,
                "counted_tenths": shot.counted_tenths,
                "inner_ten": shot.inner_ten,
                "out_of_window": shot.out_of_window,
                "metrics": shot.metrics,
            })
        })
        .collect();
    let series: Vec<Value> = series
        .into_iter()
        .map(|((phase, kind, index), (count, total))| {
            json!({ "phase": phase, "kind": kind, "series": index, "shots": count, "total_tenths": total })
        })
        .collect();
    json!({
        "schema": SUMMARY_SCHEMA,
        "core_version": crate::VERSION,
        "session": {
            "id": session.id,
            "title": session.title,
            "started_utc": session.started_utc,
            "shooter": session.shooter,
            "discipline": session.discipline,
            "preset": session.preset,
            "target_id": session.target_id,
            "status": session.status,
            "elapsed_us": session.elapsed_us,
        },
        "series": series,
        "metric_keys": metric_keys(),
        "shots": shots,
    })
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
