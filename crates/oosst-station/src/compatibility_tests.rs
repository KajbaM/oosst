//! The names that other programs, files and older versions use (docs/17 §5,
//! docs/16 §7.1, NFR-DATA-004): routes, commands, messages, error codes,
//! setting keys and export columns. `testdata/compatibility/v1.txt` has one
//! name on each line. A name that goes away or that is new fails this test,
//! so nobody removes a name by accident.

use crate::access::{Class, COMMANDS, ROUTES};
use oosst_core::settings::Settings;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const WRITE: &str = "OOSST_WRITE_COMPATIBILITY";

const HEAD: &str = "\
# The names that the versions 1.x keep (docs/17 §5, docs/16 §7.1).
# Versions 1.x add lines. They remove no line and change no line.
# Write this file again after a new name:
# OOSST_WRITE_COMPATIBILITY=1 cargo test -p oosst-station --bins -- compatibility
";

fn list_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/compatibility/v1.txt")
}

/// The product code of the station: each source file without its tests.
fn sources(folder: &Path, into: &mut Vec<String>) {
    for entry in std::fs::read_dir(folder).expect("source folder") {
        let path = entry.expect("entry").path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.contains("tests") {
            continue;
        }
        if path.is_dir() {
            sources(&path, into);
        } else if name.ends_with(".rs") {
            let text = std::fs::read_to_string(&path).expect("source");
            into.push(without_tests(&text));
        }
    }
}

/// The text without its test modules. A module in a file of its own
/// (`mod tests;`) can stand at the start of the text, and product code
/// comes after it. A module in braces is the end of the text.
fn without_tests(text: &str) -> String {
    let mut parts = text.split("#[cfg(test)]\nmod ");
    let mut product = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        let Some((name, rest)) = part.split_once([';', '{']) else {
            break;
        };
        if part[name.len()..].starts_with('{') {
            break;
        }
        product.push_str(rest);
    }
    product
}

/// The text literals directly after `marker`, or after its first argument.
/// After the name of a field and after `emit(`, the literal must come at
/// once.
/// A name has only small letters, `_` and `.`.
fn names_after(source: &str, marker: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let at_once = ["\":", "kind:", "emit("]
        .iter()
        .any(|end| marker.ends_with(end));
    for rest in source.split(marker).skip(1) {
        let Some((before, rest)) = rest.split_once('"') else {
            continue;
        };
        let name = rest.split('"').next().unwrap_or_default();
        let near = before.len() < 60
            && !before.contains([';', '{', '}', ')'])
            && (!at_once || before.trim().is_empty());
        let is_name = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '_' || c == '.');
        if near && is_name {
            names.insert(name.to_owned());
        }
    }
    names
}

fn class_name(class: Class) -> &'static str {
    match class {
        Class::Public => "public",
        Class::Read => "read",
        Class::Coach => "coach",
        Class::Owner => "owner",
    }
}

/// The node of `key` in the settings schema, without references.
fn setting_node<'a>(schema: &'a Value, key: &str) -> Option<&'a Value> {
    let resolve = |mut node: &'a Value| loop {
        let reference = node["$ref"]
            .as_str()
            .or_else(|| node["allOf"][0]["$ref"].as_str());
        match reference.and_then(|path| schema.pointer(path.trim_start_matches('#'))) {
            Some(next) => node = next,
            None => return node,
        }
    };
    let mut node = resolve(schema);
    for part in key.split('.') {
        node = resolve(node["properties"].get(part)?);
    }
    Some(node)
}

/// The choices of a setting with a fixed list, for example ` = a|b`. A
/// stored file with a choice that is gone is not valid any more.
fn choices(node: &Value) -> String {
    let fixed = node["enum"].as_array().cloned().unwrap_or_default();
    let documented = node["oneOf"].as_array().cloned().unwrap_or_default();
    let all: Vec<String> = fixed
        .iter()
        .chain(documented.iter().map(|choice| &choice["const"]))
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    if all.is_empty() {
        String::new()
    } else {
        format!(" = {}", all.join("|"))
    }
}

fn current() -> BTreeSet<String> {
    let mut lines = BTreeSet::new();
    for (method, path, class) in ROUTES {
        lines.insert(format!("route {method} {path} {}", class_name(*class)));
    }
    for (name, class) in COMMANDS {
        lines.insert(format!("command {name} {}", class_name(*class)));
    }
    let schema = Settings::schema();
    for leaf in Settings::leaves() {
        let node = setting_node(&schema, &leaf.key).expect("setting in the schema");
        lines.insert(format!("setting {}{}", leaf.key, choices(node)));
    }
    for (table, columns) in [
        ("shots", &oosst_core::export::SHOT_COLUMNS[..]),
        ("trace", &oosst_core::export::TRACE_COLUMNS[..]),
        ("results", &oosst_core::export::RESULT_COLUMNS[..]),
    ] {
        for column in columns {
            lines.insert(format!("csv {table} {column}"));
        }
    }
    for key in oosst_core::export::metric_keys() {
        lines.insert(format!("csv shots {key}"));
    }

    let mut files = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut files,
    );
    for source in &files {
        for marker in [
            "StatusCode::",
            "CommandError::new(",
            "error_message(",
            "refuse(socket,",
            "Err((",
            "\"code\":",
        ] {
            for name in names_after(source, marker) {
                lines.insert(format!("error {name}"));
            }
        }
        for marker in [
            "\"type\":",
            ".emit(",
            "emit_shot(",
            "emit_shot_record(",
            "publish(",
            "const AIM: &str =",
            "const AIM_RETRACT: &str =",
            "const AIM_CONFIRM: &str =",
            "const CHANNEL: &str =",
            "Self::Add(_) =>",
            "Self::Edit { .. } =>",
            "Self::Delete { .. } =>",
        ] {
            for name in names_after(source, marker) {
                lines.insert(format!("message {name}"));
            }
        }
        // The messages of a client: the arms of `match` in `ws.rs`.
        if source.contains("\"subscribe\" =>") {
            for line in source.lines() {
                if let Some((name, _)) = line
                    .trim()
                    .strip_prefix('"')
                    .and_then(|rest| rest.split_once("\" =>"))
                {
                    lines.insert(format!("request {name}"));
                }
            }
        }
        for event in source.split("ServerEvent {").skip(1) {
            let event: String = event.chars().take(60).collect();
            for name in names_after(&event, "kind:") {
                lines.insert(format!("message {name}"));
            }
        }
    }
    lines
}

/// NFR-DATA-004 "A name of version 1 goes away".
#[test]
fn nfr_data_004_the_compatibility_list_has_each_name_of_the_station() {
    let current = current();
    for known in [
        "route GET /api/v1/info public",
        "command session.discard owner",
        "message shot.created",
        "message welcome",
        "message trace_settings",
        "request hello",
        "message annotation.created",
        "error invalid_args",
        "error unknown_command",
        "error revoked",
        "error rate_limited",
        "setting trace.outside_hold_ms",
        "csv shots aiming_time_s",
    ] {
        assert!(current.contains(known), "the scan does not find {known}");
    }
    let path = list_path();
    if std::env::var_os(WRITE).is_some() {
        let text: String = current.iter().map(|line| format!("{line}\n")).collect();
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(&path, format!("{HEAD}{text}")).expect("list");
    }
    let text = std::fs::read_to_string(&path).expect("testdata/compatibility/v1.txt");
    let listed: BTreeSet<String> = text
        .lines()
        .filter(|line| !line.starts_with('#'))
        .map(str::to_owned)
        .collect();
    let gone: Vec<&String> = listed.difference(&current).collect();
    assert!(
        gone.is_empty(),
        "these names are gone or different. The versions 1.x keep each name (docs/17 §5): {gone:#?}"
    );
    let new: Vec<&String> = current.difference(&listed).collect();
    assert!(
        new.is_empty(),
        "these names are new. Check them, then run the test with {WRITE}=1: {new:#?}"
    );
}
