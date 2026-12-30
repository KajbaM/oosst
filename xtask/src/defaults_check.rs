//! NFR-MAIN-003 (AGENTS.md A3): the defaults of the `display`, `analysis`,
//! `camera` and `preview` settings come only from the core settings schema
//! (`oosst_core::settings`). No other struct and no UI code restates them.
//!
//! The check has three parts:
//!
//! 1. Value check. Each struct outside the schema that holds one of these
//!    settings under another name must take the schema default. The check
//!    compares the two values.
//! 2. Rust source scan. The watched names are the last part of each leaf key
//!    of the four groups, plus the aliases in [`ALIASES`]. The scan reads
//!    every `crates/*/src` file outside `oosst-core/src/settings/` and outside
//!    test files. It finds two forms:
//!    - a field initializer `name: <literal>` in an `impl Default for X`,
//!      where `X` ends with `Settings`, `Preferences`, `Config`, `Options`
//!      or `Params`;
//!    - a function `default_<name>()` whose body is only a literal.
//! 3. TypeScript source scan of `web/src` (not tests, not `generated/`). It
//!    finds two forms:
//!    - a `useViewSetting(view, 'name', codec, <literal>)` call;
//!    - a `?? <literal>` fallback on a line that names a watched setting.
//!      This form uses only names with `_` (and their camelCase form),
//!      because short names such as `width` also name other values.
//!
//! A literal is a number, `true`, `false`, a string, a constant or an enum
//! variant. A call such as `defaultAt('display.zoom')` is not a literal.
//! Each finding fails the check, except the entries in [`ALLOWED`]. Each
//! [`ALLOWED`] entry must still match a finding, so the list cannot become
//! stale.

use oosst_core::settings::Settings;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The setting groups that this check watches.
const GROUPS: [&str; 4] = ["display.", "analysis.", "camera.", "preview."];

/// Names that hold a schema setting under another name: `(name, key)`.
const ALIASES: [(&str, &str); 7] = [
    ("line_width", "display.trace_line_width_px"),
    ("speed_max_rings_s", "display.speed_max_rings_per_s"),
    ("shot_scope", "display.show_shots"),
    ("ghost", "display.ghost_previous"),
    ("trace_palette", "display.trace_color_preset"),
    ("selected_device_id", "camera.device_id"),
    // The control window of the History analysis preferences.
    ("control_ms", "metrics.control_time_ms"),
];

/// Known findings that are not duplicates: `(path, name, reason)`.
const ALLOWED: [(&str, &str, &str); 4] = [
    (
        "crates/oosst-core/src/vision/synth.rs",
        "width",
        "not a duplicate: the docs/08 §10 synthetic test image size, not a camera mode",
    ),
    (
        "crates/oosst-core/src/vision/synth.rs",
        "height",
        "not a duplicate: the docs/08 §10 synthetic test image size, not a camera mode",
    ),
    (
        "web/src/useTargetZoom.ts",
        "zoom",
        "not a duplicate: live.zoom is the manual zoom factor, not the display.zoom fit mode",
    ),
    (
        "web/src/scoreMode.ts",
        "score_mode",
        "not a duplicate: display.score_mode is null (session totals mode, decimal for now)",
    ),
];

/// One literal default outside the schema.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    pub path: String,
    pub line: usize,
    pub name: String,
    pub text: String,
}

/// Runs the three parts and returns one message per problem.
pub fn check(root: &Path) -> Vec<String> {
    let mut problems = value_problems();
    let names = watched_names();
    let mut findings = Vec::new();
    for path in files(&root.join("crates"), &["rs"]) {
        let relative = relative(root, &path);
        if relative.contains("oosst-core/src/settings/")
            || relative.ends_with("tests.rs")
            || relative.contains("/tests/")
        {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        findings.extend(scan_rust(&relative, &text, &names));
    }
    for path in files(&root.join("web/src"), &["ts", "tsx"]) {
        let relative = relative(root, &path);
        if relative.contains(".test.") || relative.contains("/generated/") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        findings.extend(scan_typescript(&relative, &text, &names));
    }
    for (path, name, _) in ALLOWED {
        if !findings.iter().any(|f| f.path == path && f.name == name) {
            problems.push(format!("stale ALLOWED entry {path} `{name}`: remove it"));
        }
    }
    problems.extend(
        findings
            .into_iter()
            .filter(|f| !ALLOWED.iter().any(|(p, n, _)| f.path == *p && f.name == *n))
            .map(|f| {
                format!(
                    "{}:{}: `{}` restates a schema default: {}",
                    f.path, f.line, f.name, f.text
                )
            }),
    );
    problems
}

/// Part 1: the structs that hold a setting under another name take the
/// schema default.
fn value_problems() -> Vec<String> {
    let schema = Settings::default();
    let display = oosst_core::display::DisplaySettings::default();
    let analysis = oosst_core::metrics::AnalysisPreferences::default();
    let trace = oosst_core::trace::TraceSettings::default();
    let checks = [
        (
            "display::DisplaySettings.line_width",
            display.line_width.to_bits() == schema.display.trace_line_width_px.to_bits(),
        ),
        (
            "display::DisplaySettings.shot_scope",
            display.shot_scope == schema.display.show_shots,
        ),
        (
            "display::DisplaySettings.speed_max_rings_s",
            display.speed_max_rings_s.to_bits() == schema.display.speed_max_rings_per_s.to_bits(),
        ),
        (
            "display::DisplaySettings.color_mode",
            display.color_mode == oosst_core::display::color_mode_name(schema.display.color_mode),
        ),
        (
            "metrics::AnalysisPreferences.control_ms",
            analysis.control_ms == schema.metrics.control_time_ms,
        ),
        (
            "trace::TraceSettings.outside_hold_ms",
            trace.outside_hold_ms == schema.trace.outside_hold_ms,
        ),
    ];
    let mut problems: Vec<String> = checks
        .iter()
        .filter(|(_, same)| !same)
        .map(|(field, _)| format!("{field}: default differs from the settings schema"))
        .collect();
    let keys: BTreeSet<String> = Settings::leaves().into_iter().map(|l| l.key).collect();
    for (alias, key) in ALIASES {
        if !keys.contains(key) {
            problems.push(format!("alias `{alias}`: `{key}` is not a setting"));
        }
    }
    problems
}

/// The last part of each watched leaf key, plus the aliases.
pub fn watched_names() -> BTreeSet<String> {
    let mut names: BTreeSet<String> = Settings::leaves()
        .into_iter()
        .filter(|leaf| GROUPS.iter().any(|group| leaf.key.starts_with(group)))
        .filter_map(|leaf| leaf.key.rsplit('.').next().map(str::to_owned))
        .collect();
    names.extend(ALIASES.iter().map(|(alias, _)| (*alias).to_owned()));
    names
}

/// Part 2: literal defaults in Rust settings-like structs.
pub fn scan_rust(path: &str, text: &str, names: &BTreeSet<String>) -> Vec<Finding> {
    const SUFFIXES: [&str; 5] = ["Settings", "Preferences", "Config", "Options", "Params"];
    let lines: Vec<&str> = text.lines().collect();
    let mut findings = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index].trim();
        let default_impl = line
            .split_once("Default for ")
            .filter(|_| line.starts_with("impl"))
            .map(|(_, rest)| rest.trim_end_matches('{').trim())
            .is_some_and(|name| SUFFIXES.iter().any(|s| name.ends_with(s)));
        let default_fn = line
            .split_once("fn default_")
            .and_then(|(_, rest)| rest.split_once('('))
            .filter(|(name, _)| names.contains(*name))
            .map(|(name, _)| name.to_owned());
        if !default_impl && default_fn.is_none() {
            index += 1;
            continue;
        }
        let end = block_end(&lines, index);
        let body = &lines[index + 1..end];
        if let Some(name) = default_fn {
            let code: Vec<&str> = body
                .iter()
                .map(|l| l.trim())
                .filter(|l| *l != "}")
                .collect();
            if code.len() == 1 && is_rust_literal(code[0]) {
                findings.push(finding(path, index, &name, code[0]));
            }
        } else {
            for (offset, field) in body.iter().enumerate() {
                let Some((name, value)) = field.trim().split_once(": ") else {
                    continue;
                };
                if names.contains(name) && is_rust_literal(value) {
                    findings.push(finding(path, index + 1 + offset, name, field.trim()));
                }
            }
        }
        index = end;
    }
    findings
}

/// Part 3: literal defaults in the TypeScript UI.
pub fn scan_typescript(path: &str, text: &str, names: &BTreeSet<String>) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("useViewSetting") {
        let after = &rest[start + "useViewSetting".len()..];
        let consumed = text.len() - after.len();
        rest = after;
        // A call is `useViewSetting(` or `useViewSetting<T>(`. Skip imports.
        let open = match after.chars().next() {
            Some('(') => 0,
            Some('<') => match after.find(">(") {
                Some(close) => close + 1,
                None => continue,
            },
            _ => continue,
        };
        let args = call_arguments(&after[open + 1..]);
        if let [_, key, _, default] = args.as_slice() {
            let key = key.trim().trim_matches(|c| c == '\'' || c == '"');
            if names.contains(key) && is_ts_literal(default) {
                let line = text[..consumed].lines().count().max(1) - 1;
                findings.push(finding(path, line, key, default.trim()));
            }
        }
    }
    let compound: Vec<(&String, String)> = names
        .iter()
        .filter(|name| name.contains('_'))
        .map(|name| (name, camel_case(name)))
        .collect();
    for (index, line) in text.lines().enumerate() {
        let Some((_, fallback)) = line.split_once("?? ") else {
            continue;
        };
        let token = fallback.split([',', ')', ';', ' ']).next().unwrap_or("");
        if !is_ts_literal(token) {
            continue;
        }
        for (name, camel) in &compound {
            if has_word(line, name) || has_word(line, camel) {
                findings.push(finding(path, index, name, line.trim()));
            }
        }
    }
    findings
}

fn finding(path: &str, index: usize, name: &str, text: &str) -> Finding {
    Finding {
        path: path.to_owned(),
        line: index + 1,
        name: name.to_owned(),
        text: text.to_owned(),
    }
}

/// The index of the line that closes the block opened on line `start`.
fn block_end(lines: &[&str], start: usize) -> usize {
    let mut depth = 0_i32;
    for (index, line) in lines.iter().enumerate().skip(start) {
        depth += line.matches('{').count() as i32 - line.matches('}').count() as i32;
        if depth <= 0 && index > start {
            return index;
        }
    }
    lines.len()
}

/// The top-level arguments of a call, from the text after its `(`.
fn call_arguments(text: &str) -> Vec<String> {
    let (mut args, mut current, mut depth) = (Vec::new(), String::new(), 0_i32);
    for c in text.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth == 0 => break,
            ')' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                args.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(c);
    }
    if !current.trim().is_empty() {
        args.push(current);
    }
    args
}

fn is_rust_literal(value: &str) -> bool {
    let mut value = value.trim().trim_end_matches(',').trim();
    for suffix in [".into()", ".to_owned()", ".to_string()"] {
        value = value.strip_suffix(suffix).unwrap_or(value);
    }
    if let Some(inner) = value
        .strip_prefix("String::from(")
        .and_then(|v| v.strip_suffix(')'))
    {
        value = inner;
    }
    let is_constant = !value.is_empty()
        && !value.contains('(')
        && value.chars().any(|c| c.is_ascii_uppercase())
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ':');
    is_constant && value != "None" || is_number(value) || is_bool_or_string(value, '"')
}

fn is_ts_literal(value: &str) -> bool {
    let value = value.trim();
    is_number(value) || is_bool_or_string(value, '\'') || is_bool_or_string(value, '"')
}

fn is_bool_or_string(value: &str, quote: char) -> bool {
    value == "true"
        || value == "false"
        || (value.len() >= 2 && value.starts_with(quote) && value.ends_with(quote))
}

fn is_number(value: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    digits.chars().next().is_some_and(|c| c.is_ascii_digit())
        && digits
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
}

fn camel_case(name: &str) -> String {
    let mut parts = name.split('_');
    let mut out = parts.next().unwrap_or("").to_owned();
    for part in parts {
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars);
        }
    }
    out
}

fn has_word(line: &str, word: &str) -> bool {
    line.match_indices(word).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + word.len()..].chars().next();
        let boundary = |c: Option<char>| !c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        boundary(before) && boundary(after)
    })
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Every file below `dir` with one of `extensions`, sorted.
fn files(dir: &Path, extensions: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| extensions.contains(&e))
            {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// NFR-MAIN-003: no display, analysis, camera or preview default is
    /// restated outside the core settings schema.
    #[test]
    fn nfr_main_003_defaults_defined_once() {
        let root = crate::workspace_root();
        let problems = check(&root);
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    /// The scan is not a no-op: it finds each form of a duplicate.
    #[test]
    fn nfr_main_003_scan_finds_duplicate_defaults() {
        let names = watched_names();
        let rust = "impl Default for ViewSettings {\n    fn default() -> Self {\n        Self {\n            zoom: ZoomMode::FitBlack,\n            trace_heading_ms: 0,\n            language: \"en\".into(),\n            device_id: None,\n            theme: theme_from_schema(),\n        }\n    }\n}\nfn default_max_fps() -> u32 {\n    25\n}\n";
        let found: Vec<String> = scan_rust("a.rs", rust, &names)
            .into_iter()
            .map(|f| f.name)
            .collect();
        assert_eq!(found, ["zoom", "trace_heading_ms", "language", "max_fps"]);
        let typescript = "const [a] = useViewSetting('live', 'distance_mode', boolCodec, false);\nconst [b] = useViewSetting(\n  'live',\n  'smoothing',\n  codec,\n  defaultAt<string>('display.smoothing'),\n);\nconst c = options.spikeDelay ?? true;\nconst d = size.width ?? 0;\n";
        let found: Vec<String> = scan_typescript("a.ts", typescript, &names)
            .into_iter()
            .map(|f| f.name)
            .collect();
        assert_eq!(found, ["distance_mode", "spike_delay"]);
    }
}
