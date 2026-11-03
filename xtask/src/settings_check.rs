//! Keeps the generated settings schema and appendix A in sync with
//! `oosst-core::settings` (appendix A preamble, AGENTS.md A3).

use oosst_core::settings::{SettingLeaf, Settings};
use std::collections::BTreeMap;
use std::path::Path;

pub const SCHEMA_PATH: &str = "web/src/generated/settings.schema.json";
pub const APPENDIX_PATH: &str = "oosst-spec/docs/appendix-a-configuration-reference.md";

pub fn rendered_schema() -> Result<String, String> {
    serde_json::to_string_pretty(&Settings::schema())
        .map(|text| text + "\n")
        .map_err(|e| e.to_string())
}

/// Writes the generated schema file.
pub fn write_schema(root: &Path) -> Result<(), String> {
    let path = root.join(SCHEMA_PATH);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, rendered_schema()?).map_err(|e| format!("{}: {e}", path.display()))
}

/// Fails when the committed schema file is stale.
pub fn check_schema(root: &Path) -> Result<(), String> {
    let path = root.join(SCHEMA_PATH);
    let committed = std::fs::read_to_string(&path).unwrap_or_default();
    if committed == rendered_schema()? {
        Ok(())
    } else {
        Err(format!("{SCHEMA_PATH} is stale; run `cargo xtask schema`"))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct AppendixRow {
    pub scope: String,
    pub apply: String,
}

/// Parses every setting row of appendix A into `key → (scope, apply)`.
pub fn parse_appendix(markdown: &str) -> BTreeMap<String, AppendixRow> {
    let mut rows = BTreeMap::new();
    for line in markdown.lines() {
        // Escaped pipes (`\|`) belong to the cell, not the table.
        let line = line.replace("\\|", "\u{1}");
        let cells: Vec<&str> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        // Setting rows have 6 columns and a backticked key cell.
        if cells.len() < 6 || !cells[0].starts_with('`') {
            continue;
        }
        let key_cell = cells[0].replace('\u{1}', "|");
        let scope = cells[4]
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let apply = match cells[5] {
            "L" => "live",
            "R" => "restart",
            other => other,
        }
        .to_owned();
        for key in expand_keys(&key_cell) {
            rows.insert(
                key,
                AppendixRow {
                    scope: scope.clone(),
                    apply: apply.clone(),
                },
            );
        }
    }
    rows
}

/// Expands a key cell such as "`orientation.mirror_h` / `mirror_v`",
/// "`shot.gates.<dry|air|cartridge>.G1…G7`" or "`shot.delay_us.<fire_mode>`".
fn expand_keys(cell: &str) -> Vec<String> {
    let spans: Vec<&str> = cell.split('`').skip(1).step_by(2).collect();
    let first_parent = spans
        .first()
        .and_then(|k| k.rsplit_once('.'))
        .map(|(parent, _)| parent.to_owned());
    let mut keys = Vec::new();
    for span in spans {
        let key = match (&first_parent, span.contains('.')) {
            (Some(parent), false) => format!("{parent}.{span}"),
            _ => span.to_owned(),
        };
        keys.extend(expand_patterns(&key));
    }
    keys
}

fn expand_patterns(key: &str) -> Vec<String> {
    if let Some(start) = key.find('<') {
        let Some(end) = key[start..].find('>').map(|i| start + i) else {
            return vec![key.to_owned()];
        };
        let inner = &key[start + 1..end];
        let options: Vec<&str> = if inner == "fire_mode" {
            vec!["dry", "air", "cartridge"]
        } else {
            inner.split('|').collect()
        };
        return options
            .into_iter()
            .flat_map(|option| {
                expand_patterns(&format!("{}{option}{}", &key[..start], &key[end + 1..]))
            })
            .collect();
    }
    if let Some(prefix) = key.strip_suffix("G1…G7") {
        return (1..=7).map(|i| format!("{prefix}G{i}")).collect();
    }
    vec![key.to_owned()]
}

/// Compares the schema leaves with appendix A: same keys, scopes and apply modes.
pub fn check_appendix(root: &Path) -> Result<(), String> {
    let path = root.join(APPENDIX_PATH);
    let markdown =
        std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    compare(&parse_appendix(&markdown), &Settings::leaves())
}

pub fn compare(
    appendix: &BTreeMap<String, AppendixRow>,
    leaves: &[SettingLeaf],
) -> Result<(), String> {
    let mut problems = Vec::new();
    let schema: BTreeMap<&str, &SettingLeaf> = leaves.iter().map(|l| (l.key.as_str(), l)).collect();
    for (key, row) in appendix {
        match schema.get(key.as_str()) {
            None => problems.push(format!(
                "appendix A lists `{key}` but the schema has no such setting"
            )),
            Some(leaf) => {
                if leaf.scope != row.scope {
                    problems.push(format!(
                        "`{key}`: appendix scope `{}`, schema scope `{}`",
                        row.scope, leaf.scope
                    ));
                }
                if leaf.apply != row.apply {
                    problems.push(format!(
                        "`{key}`: appendix apply `{}`, schema apply `{}`",
                        row.apply, leaf.apply
                    ));
                }
            }
        }
    }
    for key in schema.keys() {
        if !appendix.contains_key(*key) {
            problems.push(format!("schema setting `{key}` is missing from appendix A"));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "settings schema and appendix A disagree:\n  {}",
            problems.join("\n  ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn m0_expands_appendix_key_patterns() {
        assert_eq!(
            expand_keys("`orientation.mirror_h` / `mirror_v`"),
            ["orientation.mirror_h", "orientation.mirror_v"]
        );
        assert_eq!(
            expand_keys("`shot.gates.<dry|air|cartridge>.G1…G7`").len(),
            21
        );
        assert_eq!(
            expand_keys("`shot.delay_us.<fire_mode>`"),
            [
                "shot.delay_us.dry",
                "shot.delay_us.air",
                "shot.delay_us.cartridge"
            ]
        );
        assert_eq!(
            expand_keys("`camera.width` / `camera.height`"),
            ["camera.width", "camera.height"]
        );
    }

    #[test]
    fn m0_parses_scope_and_apply_columns() {
        let rows = parse_appendix(
            "| `metrics.control_time_ms` | int | 1000 | 200–5000 | Session (recomputable) | L |\n\
             | **App** | Global station setting |\n\
             | `station.port` | int | 8080 | x | App | R |",
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(
            rows["metrics.control_time_ms"],
            AppendixRow {
                scope: "session".into(),
                apply: "live".into()
            }
        );
        assert_eq!(rows["station.port"].apply, "restart");
    }

    #[test]
    fn m0_appendix_a_matches_the_settings_schema() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        check_appendix(&root).unwrap();
    }
}
