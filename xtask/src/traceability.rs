//! Requirement traceability report (docs/19 §5, NFR-MAIN-002). Each
//! requirement id of `openspec/specs/` must have at least one automated
//! test or a manual check in the release checklist (`RELEASING.md`).
//!
//! A test covers an id when:
//! - a Rust file has the id in snake case (`fr_sco_003`), the test-name
//!   convention of AGENTS.md, or
//! - a web test (`web/src/**/*.test.ts(x)`, `web/e2e/**/*.ts`) or a Rust
//!   test file (under `tests/`, or named `tests*.rs` or `*_tests.rs`) has
//!   the id as written (`FR-SCO-003`).
//!
//! `cargo xtask traceability [--list]` prints the uncovered ids per
//! priority. `cargo xtask ci` fails when the uncovered **Must** ids are
//! more than [`LIMIT`] (a ratchet, as for the placeholder scenarios).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// One requirement of `openspec/specs/`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Requirement {
    pub id: String,
    pub capability: String,
    /// `M`, `S`, `C` or `?` from the `Priority:` line.
    pub priority: char,
}

/// The requirement ids and priorities of the main specs.
pub fn requirements(root: &Path) -> Result<Vec<Requirement>, String> {
    let specs = root.join("openspec").join("specs");
    let mut folders: Vec<PathBuf> = std::fs::read_dir(&specs)
        .map_err(|e| format!("{}: {e}", specs.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.join("spec.md").is_file())
        .collect();
    folders.sort();
    let mut out = Vec::new();
    for folder in folders {
        let capability = folder
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        let text = std::fs::read_to_string(folder.join("spec.md")).map_err(|e| e.to_string())?;
        out.extend(parse_spec(&capability, &text));
    }
    Ok(out)
}

/// The requirements of one spec text.
pub fn parse_spec(capability: &str, text: &str) -> Vec<Requirement> {
    let mut out: Vec<Requirement> = Vec::new();
    for line in text.lines() {
        if let Some(heading) = line.strip_prefix("### Requirement: ") {
            let id = heading.split_whitespace().next().unwrap_or_default();
            if is_id(id) {
                out.push(Requirement {
                    id: id.to_owned(),
                    capability: capability.to_owned(),
                    priority: '?',
                });
            }
        } else if let Some(rest) = line.strip_prefix("Priority: ") {
            if let Some(last) = out.last_mut() {
                if last.priority == '?' {
                    last.priority = rest.chars().next().unwrap_or('?');
                }
            }
        }
    }
    out
}

/// `FR-SCO-003`, `NFR-MAIN-002`: a prefix, a group and a number.
fn is_id(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    parts.len() == 3
        && (parts[0] == "FR" || parts[0] == "NFR")
        && !parts[1].is_empty()
        && parts[1]
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && !parts[2].is_empty()
        && parts[2].chars().all(|c| c.is_ascii_digit())
}

fn files(folder: &Path, keep: &dyn Fn(&Path) -> bool, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if path.is_dir() {
            if !matches!(
                name,
                "target" | "node_modules" | "pkg" | "dist" | "generated"
            ) {
                files(&path, keep, out);
            }
        } else if keep(&path) {
            out.push(path);
        }
    }
}

fn is_rust_test_file(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    path.components().any(|part| part.as_os_str() == "tests")
        || name.starts_with("tests")
        || name.ends_with("_tests.rs")
}

/// The texts in which an id counts as covered: `(snake-case texts, as-written texts)`.
fn sources(root: &Path) -> (String, String) {
    let mut rust = Vec::new();
    for folder in ["crates", "xtask"] {
        files(
            &root.join(folder),
            &|path| path.extension().is_some_and(|e| e == "rs"),
            &mut rust,
        );
    }
    let mut web = Vec::new();
    files(
        &root.join("web").join("src"),
        &|path| {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            name.ends_with(".test.ts") || name.ends_with(".test.tsx")
        },
        &mut web,
    );
    files(
        &root.join("web").join("e2e"),
        &|path| path.extension().is_some_and(|e| e == "ts"),
        &mut web,
    );
    let mut snake = String::new();
    let mut written = String::new();
    for path in &rust {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        snake.push_str(&text);
        snake.push('\n');
        if is_rust_test_file(path) {
            written.push_str(&text);
            written.push('\n');
        }
    }
    for path in &web {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        snake.push_str(&text);
        snake.push('\n');
        written.push_str(&text);
        written.push('\n');
    }
    (snake, written)
}

/// True when `text` has `word` with no letter or digit directly before it
/// and no digit directly after it. So `FR-SCO-003` does not match
/// `NFR-SCO-003` or `FR-SCO-0031`, and a test name can join several ids
/// (`fr_net_003_nfr_sec_004_…`).
fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(|c| c.is_ascii_alphanumeric())
            && !after.is_some_and(|c| c.is_ascii_digit())
    })
}

/// The requirements that no test and no manual check covers.
pub fn uncovered(
    all: &[Requirement],
    snake: &str,
    written: &str,
    manual: &str,
) -> Vec<Requirement> {
    all.iter()
        .filter(|requirement| {
            let lower = requirement.id.to_ascii_lowercase().replace('-', "_");
            !(has_word(snake, &lower)
                || has_word(written, &requirement.id)
                || has_word(manual, &requirement.id))
        })
        .cloned()
        .collect()
}

/// The most uncovered **Must** requirements CI accepts. Lower it when a
/// change adds a test for one; never raise it.
pub const LIMIT: usize = 12;

fn report(root: &Path) -> Result<(Vec<Requirement>, Vec<Requirement>), String> {
    let all = requirements(root)?;
    let (snake, written) = sources(root);
    let manual = std::fs::read_to_string(root.join("RELEASING.md")).unwrap_or_default();
    let missing = uncovered(&all, &snake, &written, &manual);
    Ok((all, missing))
}

/// The CI gate: fails when the uncovered Must requirements are more than [`LIMIT`].
pub fn ratchet(root: &Path) -> Result<(), String> {
    let (_, missing) = report(root)?;
    let must: Vec<&str> = missing
        .iter()
        .filter(|requirement| requirement.priority == 'M')
        .map(|requirement| requirement.id.as_str())
        .collect();
    if must.len() > LIMIT {
        return Err(format!(
            "{} Must requirements without a test, more than the limit {LIMIT}: {}",
            must.len(),
            must.join(", ")
        ));
    }
    Ok(())
}

/// `cargo xtask traceability [--list]`.
pub fn run(root: &Path, args: &[String]) -> ExitCode {
    let (all, missing) = match report(root) {
        Ok(found) => found,
        Err(error) => {
            eprintln!("xtask traceability: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut per: BTreeMap<char, (usize, usize)> = BTreeMap::new();
    for requirement in &all {
        per.entry(requirement.priority).or_default().0 += 1;
    }
    for requirement in &missing {
        per.entry(requirement.priority).or_default().1 += 1;
    }
    for (priority, (total, open)) in &per {
        println!("{open:4} of {total:4} priority {priority} requirements without a test");
    }
    if args.iter().any(|arg| arg == "--list") {
        let ids: BTreeSet<_> = missing
            .iter()
            .map(|r| (r.priority, r.capability.as_str(), r.id.as_str()))
            .collect();
        for (priority, capability, id) in ids {
            println!("{priority} {capability}: {id}");
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_main_002_reads_ids_and_priorities() {
        let text =
            "### Requirement: FR-SCO-003 Scoring\nText.\n\nPriority: M (Must) · Milestone: M1\n\n\
                    ### Requirement: NFR-MAIN-002 Coverage\nPriority: S (Should)\n\
                    ### Requirement: Not an id\nPriority: M (Must)\n";
        let found = parse_spec("demo", text);
        assert_eq!(
            found
                .iter()
                .map(|r| (r.id.as_str(), r.priority))
                .collect::<Vec<_>>(),
            vec![("FR-SCO-003", 'M'), ("NFR-MAIN-002", 'S')]
        );
    }

    #[test]
    fn nfr_main_002_finds_uncovered_requirements() {
        let all = parse_spec(
            "demo",
            "### Requirement: FR-A-001 a\nPriority: M\n### Requirement: FR-A-002 b\nPriority: M\n\
             ### Requirement: FR-A-003 c\nPriority: S\n### Requirement: FR-A-004 d\nPriority: M\n",
        );
        let snake = "fn fr_a_001_works() {}\nfn nfr_a_002_other() {}\nfn x_fr_a_003_joined() {}";
        let written = "test('FR-A-0031 not this one', ...)";
        let manual = "- [ ] FR-A-004 checked by hand";
        let missing: Vec<String> = uncovered(&all, snake, written, manual)
            .into_iter()
            .map(|r| r.id)
            .collect();
        assert_eq!(missing, vec!["FR-A-002"]);
    }
}
