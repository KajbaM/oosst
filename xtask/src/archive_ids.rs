//! Id check of the archived requirement tables (`spec-consolidation` task
//! 3.1, NFR-MAIN-005).
//!
//! `docs/archive/` keeps the frozen requirement tables (docs/04, docs/05 and
//! `traceability.md`). `openspec/specs/` is the normative source. Each FR or
//! NFR id in the archive must have a requirement in `openspec/specs/` or in
//! the delta spec of an open change in `openspec/changes/`.

use std::collections::BTreeSet;
use std::path::Path;

/// The archived files that the check reads.
pub const ARCHIVE: [&str; 3] = [
    "docs/archive/04-functional-requirements.md",
    "docs/archive/05-non-functional-requirements.md",
    "docs/archive/traceability.md",
];

/// The requirement ids (`FR-XXX-nnn`, `NFR-XXX-nnn`) in `text`.
pub fn ids(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter(|token| is_id(token))
        .map(str::to_owned)
        .collect()
}

fn is_id(token: &str) -> bool {
    let rest = token
        .strip_prefix("NFR-")
        .or_else(|| token.strip_prefix("FR-"));
    let Some(rest) = rest else {
        return false;
    };
    let Some((area, number)) = rest.split_once('-') else {
        return false;
    };
    !area.is_empty()
        && area
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && number.len() == 3
        && number.chars().all(|c| c.is_ascii_digit())
}

/// The ids of the `### Requirement:` headings in `text`.
pub fn requirement_ids(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|line| line.strip_prefix("### Requirement: "))
        .filter_map(|title| title.split_whitespace().next())
        .filter(|id| is_id(id))
        .map(str::to_owned)
        .collect()
}

/// The `spec.md` files of `folder/*/` and `folder/*/specs/*/`.
fn spec_files(folder: &Path, nested: bool) -> Vec<std::path::PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if nested {
            if path.file_name().is_some_and(|name| name == "archive") {
                continue;
            }
            out.extend(spec_files(&path.join("specs"), false));
        } else if path.join("spec.md").is_file() {
            out.push(path.join("spec.md"));
        }
    }
    out.sort();
    out
}

/// The CI gate.
pub fn check(root: &Path) -> Result<(), String> {
    let mut archived = BTreeSet::new();
    for file in ARCHIVE {
        let path = root.join(file);
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        archived.extend(ids(&text));
    }
    let mut known = BTreeSet::new();
    let openspec = root.join("openspec");
    let files = spec_files(&openspec.join("specs"), false)
        .into_iter()
        .chain(spec_files(&openspec.join("changes"), true));
    for path in files {
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        known.extend(requirement_ids(&text));
    }
    let missing: Vec<&String> = archived.difference(&known).collect();
    if missing.is_empty() {
        eprintln!(
            "xtask: {} archived requirement ids have a requirement in openspec",
            archived.len()
        );
        Ok(())
    } else {
        Err(format!(
            "archived requirement ids without a requirement in openspec/specs or an open change: {}",
            missing
                .iter()
                .map(|id| id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_main_005_ids_are_found_in_text_and_headings() {
        let text = "| FR-SCO-003 | see NFR-PERF-001, FR-PAR-004/005 and FR-X-1 (`FR-CAL-013`). FRX-ABC-001";
        let found: Vec<String> = ids(text).into_iter().collect();
        assert_eq!(
            found,
            ["FR-CAL-013", "FR-PAR-004", "FR-SCO-003", "NFR-PERF-001"]
        );
        let spec = "### Requirement: FR-SCO-003 Decimal score\n#### Scenario: FR-SCO-004 here\n";
        let headings: Vec<String> = requirement_ids(spec).into_iter().collect();
        assert_eq!(headings, ["FR-SCO-003"]);
    }

    #[test]
    fn nfr_main_005_archived_id_without_a_requirement_fails() {
        let root = std::env::temp_dir().join(format!("oosst-archive-ids-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs/archive")).expect("archive");
        std::fs::create_dir_all(root.join("openspec/specs/scoring")).expect("specs");
        std::fs::create_dir_all(root.join("openspec/changes/open-one/specs/tools"))
            .expect("change");
        std::fs::create_dir_all(root.join("openspec/changes/archive/old/specs/tools"))
            .expect("archived change");
        for file in ARCHIVE {
            std::fs::write(root.join(file), "FR-SCO-003 FR-TOOL-001\n").expect("table");
        }
        std::fs::write(
            root.join("openspec/specs/scoring/spec.md"),
            "### Requirement: FR-SCO-003 Score\n",
        )
        .expect("spec");
        std::fs::write(
            root.join("openspec/changes/archive/old/specs/tools/spec.md"),
            "### Requirement: FR-TOOL-001 Print\n",
        )
        .expect("archived delta");
        let error = check(&root).expect_err("an archived change does not count");
        assert!(error.contains("FR-TOOL-001"), "{error}");
        std::fs::write(
            root.join("openspec/changes/open-one/specs/tools/spec.md"),
            "### Requirement: FR-TOOL-001 Print\n",
        )
        .expect("open delta");
        assert_eq!(check(&root), Ok(()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
