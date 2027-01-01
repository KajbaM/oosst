//! The results of sessions: progress, comparisons, exports and rankings.

use crate::{answer, js_error, read, score_mode_of, text, write};
use oosst_core::{export, progress};
use wasm_bindgen::prelude::*;

/// Progress groups (FR-HIST-002). `points_json` is `[{date, value}]`;
/// `grouping` is `session`, `week` or `month`.
#[wasm_bindgen]
pub fn progress_json(points_json: &str, grouping: &str, key: &str) -> String {
    let groups = || {
        let points: Vec<progress::ProgressPoint> = read(points_json)?;
        let grouping = serde_json::from_value(grouping.into()).map_err(text)?;
        Ok(progress::group(&points, grouping, key))
    };
    answer(groups())
}

fn csv_format(decimal_comma: bool) -> export::CsvFormat {
    if decimal_comma {
        export::CsvFormat::DecimalComma
    } else {
        export::CsvFormat::Standard
    }
}

/// Shots CSV of a session (FR-DATA-004, docs/16 §7). `input_json` is
/// `{session, shots}` of `oosst_core::export::ShotsExport`. `decimal_comma`
/// selects the form for a spreadsheet of a region with a decimal comma.
#[wasm_bindgen]
pub fn shots_csv_json(input_json: &str, decimal_comma: bool) -> String {
    answer(read(input_json).map(|input| export::shots_csv(&input, csv_format(decimal_comma))))
}

/// Trace CSV of one or more shots (FR-DATA-004). `traces_json` is
/// `[{shot, t_us, points}]`. For `decimal_comma`, see [`shots_csv_json`].
#[wasm_bindgen]
pub fn trace_csv_json(traces_json: &str, decimal_comma: bool) -> String {
    let traces = read::<Vec<export::ExportTrace>>(traces_json);
    answer(traces.map(|traces| export::trace_csv(&traces, csv_format(decimal_comma))))
}

/// Results CSV of the range hub (FR-HUB-012, docs/16 §7). `lines_json` is
/// a list of `oosst_core::export::ResultLine`. For `decimal_comma`, see
/// [`shots_csv_json`].
#[wasm_bindgen]
pub fn results_csv_json(lines_json: &str, decimal_comma: bool) -> String {
    let lines = read::<Vec<export::ResultLine>>(lines_json);
    answer(lines.map(|lines| export::results_csv(&lines, csv_format(decimal_comma))))
}

/// JSON summary of a session (FR-DATA-004): `oosst.summary.v1`.
#[wasm_bindgen]
pub fn summary_json(input_json: &str) -> String {
    answer(read(input_json).map(|input| export::summary(&input)))
}

/// Personal bests per discipline and preset (FR-HIST-003). `entries_json`
/// is the answer of `GET /api/v1/history/progress`. `score_mode` as in
/// `session_statistics_json`.
#[wasm_bindgen]
pub fn personal_bests_json(entries_json: &str, score_mode: Option<String>) -> String {
    let bests = || {
        let mode = score_mode_of(score_mode)?;
        let entries: Vec<progress::ProgressEntry> = read(entries_json)?;
        Ok(progress::personal_bests(&entries, mode))
    };
    answer(bests())
}

/// The highlights of a session for the share image (FR-REP-010).
/// `input_json` is a `HighlightsInput`: the result shots, their metric rows
/// and the progress entries of the shooter. The result is `null` without a
/// shot.
#[wasm_bindgen]
pub fn session_highlights_json(input_json: &str) -> String {
    answer(read(input_json).map(|input| oosst_core::highlights::session_highlights(&input)))
}

/// The comparisons of a session with international results for the share
/// image (FR-REP-011). `input_json` is a `ComparisonInput`.
#[wasm_bindgen]
pub fn session_comparisons_json(input_json: &str) -> String {
    answer(read(input_json).and_then(|input| oosst_core::comparison::session_comparisons(&input)))
}

/// Shots per day and the dry and live share (FR-HIST-004).
#[wasm_bindgen]
pub fn training_volume_json(entries_json: &str, today: &str, weeks: u32) -> String {
    let entries = read::<Vec<progress::ProgressEntry>>(entries_json);
    answer(entries.map(|entries| progress::training_volume(&entries, today, weeks)))
}

/// The ranking of several sessions (FR-HUB-009, docs/12 §7a). The input is
/// `RankInput` as JSON: `by` is `integer` or `decimal`, and each entry
/// has `id`, `kind` and the `shots` of the session snapshot.
#[wasm_bindgen]
pub fn rank_sessions_json(input_json: &str) -> Result<String, JsValue> {
    let input: oosst_core::session::RankInput = read(input_json).map_err(js_error)?;
    write(&oosst_core::session::rank(&input.entries, input.by))
}
