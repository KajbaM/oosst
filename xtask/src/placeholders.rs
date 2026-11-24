//! Placeholder scenario report (spec-consolidation phase 2, NFR-MAIN-005).
//! A requirement migrated from the frozen tables has the scenario
//! "Behaviour matches the referenced specification" with the THEN line
//! "the result satisfies the requirement text above". The report counts
//! these requirements per capability in `openspec/specs/`, so the work to
//! replace them with concrete scenarios is visible. `--max N` fails when
//! the total is more than N (a ratchet for CI).

use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

const MARKER: &str = "the result satisfies the requirement text above";

/// `(capability, requirement heading)` of each placeholder requirement.
pub fn placeholders(root: &Path) -> Result<Vec<(String, String)>, String> {
    let specs = root.join("openspec").join("specs");
    let mut out = Vec::new();
    let mut folders: Vec<_> = std::fs::read_dir(&specs)
        .map_err(|e| format!("{}: {e}", specs.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.join("spec.md").is_file())
        .collect();
    folders.sort();
    for folder in folders {
        let capability = folder
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        let text = std::fs::read_to_string(folder.join("spec.md")).map_err(|e| e.to_string())?;
        let mut current = String::new();
        let mut counted = false;
        for line in text.lines() {
            if let Some(heading) = line.strip_prefix("### Requirement: ") {
                current = heading.trim().to_owned();
                counted = false;
            } else if line.contains(MARKER) && !counted && !current.is_empty() {
                out.push((capability.clone(), current.clone()));
                counted = true;
            }
        }
    }
    Ok(out)
}

/// The requirement blocks of a spec text by heading. A block ends at the
/// next requirement or at the next `## ` section.
fn blocks(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut current: Option<(String, String)> = None;
    for line in text.lines() {
        let heading = line.strip_prefix("### Requirement: ");
        if heading.is_some() || line.starts_with("## ") {
            if let Some((name, body)) = current.take() {
                out.insert(name, body);
            }
        }
        if let Some(heading) = heading {
            current = Some((heading.trim().to_owned(), String::new()));
        } else if let Some((_, body)) = current.as_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    if let Some((name, body)) = current {
        out.insert(name, body);
    }
    out
}

/// `(change, requirement)` of each MODIFIED block of an open change that
/// still has the placeholder scenario while the main spec has concrete
/// scenarios. Its archive would bring the placeholder back.
pub fn stale_deltas(root: &Path) -> Result<Vec<(String, String)>, String> {
    let openspec = root.join("openspec");
    let mut main = BTreeMap::new();
    for (capability, _) in specs(&openspec.join("specs"))? {
        let text =
            std::fs::read_to_string(openspec.join("specs").join(&capability).join("spec.md"))
                .map_err(|e| e.to_string())?;
        main.insert(capability, blocks(&text));
    }
    let mut out = Vec::new();
    let changes = openspec.join("changes");
    let mut names: Vec<String> = std::fs::read_dir(&changes)
        .map_err(|e| format!("{}: {e}", changes.display()))?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name != "archive")
        .collect();
    names.sort();
    for change in names {
        for (capability, path) in specs(&changes.join(&change).join("specs")).unwrap_or_default() {
            let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            let Some(modified) = text.split("## MODIFIED Requirements").nth(1) else {
                continue;
            };
            let modified = modified.split("\n## ").next().unwrap_or_default();
            for (heading, body) in blocks(modified) {
                let current = main.get(&capability).and_then(|spec| spec.get(&heading));
                if body.contains(MARKER) && current.is_some_and(|text| !text.contains(MARKER)) {
                    out.push((change.clone(), heading));
                }
            }
        }
    }
    Ok(out)
}

/// The capability folders of a `specs` folder with their `spec.md`.
fn specs(folder: &Path) -> Result<Vec<(String, std::path::PathBuf)>, String> {
    let mut out: Vec<(String, std::path::PathBuf)> = std::fs::read_dir(folder)
        .map_err(|e| format!("{}: {e}", folder.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.join("spec.md").is_file())
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.to_owned();
            Some((name, path.join("spec.md")))
        })
        .collect();
    out.sort();
    Ok(out)
}

/// The most placeholder requirements CI accepts. Lower it in each change
/// that replaces placeholders; never raise it (spec-consolidation 2.2).
pub const LIMIT: usize = 21;

/// The CI gate: fails when the count is above [`LIMIT`].
pub fn ratchet(root: &Path) -> Result<(), String> {
    let stale = stale_deltas(root)?;
    if !stale.is_empty() {
        let list: Vec<String> = stale
            .iter()
            .map(|(change, requirement)| format!("{change}: {requirement}"))
            .collect();
        return Err(format!(
            "open changes would bring placeholder scenarios back; copy the current scenarios into: {}",
            list.join("; ")
        ));
    }
    let count = placeholders(root)?.len();
    if count > LIMIT {
        return Err(format!(
            "{count} placeholder requirements, more than the limit {LIMIT}; write concrete scenarios"
        ));
    }
    Ok(())
}

/// `cargo xtask placeholders [--list] [--max N]`.
pub fn run(root: &Path, args: &[String]) -> ExitCode {
    let found = match placeholders(root) {
        Ok(found) => found,
        Err(error) => {
            eprintln!("xtask placeholders: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut per: BTreeMap<&str, usize> = BTreeMap::new();
    for (capability, _) in &found {
        *per.entry(capability).or_default() += 1;
    }
    for (capability, count) in &per {
        println!("{count:4}  {capability}");
    }
    println!("{:4}  total placeholder requirements", found.len());
    if args.iter().any(|arg| arg == "--list") {
        for (capability, requirement) in &found {
            println!("{capability}: {requirement}");
        }
    }
    if let Some(max) = args
        .iter()
        .position(|arg| arg == "--max")
        .and_then(|index| args.get(index + 1))
        .and_then(|value| value.parse::<usize>().ok())
    {
        if found.len() > max {
            eprintln!(
                "xtask placeholders: {} placeholders, more than the limit {max}",
                found.len()
            );
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_main_005_finds_an_open_change_that_brings_a_placeholder_back() {
        let root = std::env::temp_dir().join(format!("oosst-stale-{}", std::process::id()));
        let main = root.join("openspec/specs/demo");
        let change = root.join("openspec/changes/old/specs/demo");
        std::fs::create_dir_all(&main).expect("main");
        std::fs::create_dir_all(&change).expect("change");
        std::fs::create_dir_all(root.join("openspec/changes/archive")).expect("archive");
        std::fs::write(
            main.join("spec.md"),
            format!(
                "## Requirements\n### Requirement: FR-A one\n#### Scenario: x\n- **THEN** concrete\n\
                 ### Requirement: FR-B two\n#### Scenario: y\n- **THEN** {MARKER}\n"
            ),
        )
        .expect("main spec");
        std::fs::write(
            change.join("spec.md"),
            format!(
                "## MODIFIED Requirements\n### Requirement: FR-A one\n#### Scenario: x\n- **THEN** {MARKER}\n\
                 ### Requirement: FR-B two\n#### Scenario: y\n- **THEN** {MARKER}\n"
            ),
        )
        .expect("delta");
        let stale = stale_deltas(&root).expect("report");
        assert_eq!(stale, vec![("old".to_owned(), "FR-A one".to_owned())]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn nfr_main_005_counts_each_placeholder_requirement_once() {
        let root = std::env::temp_dir().join(format!("oosst-placeholders-{}", std::process::id()));
        let folder = root.join("openspec").join("specs").join("demo");
        std::fs::create_dir_all(&folder).expect("folder");
        std::fs::write(
            folder.join("spec.md"),
            format!(
                "### Requirement: FR-A one\\n#### Scenario: x\\n- **THEN** {MARKER}\\n- **THEN** {MARKER}\\n\
                 ### Requirement: FR-B two\\n#### Scenario: y\\n- **THEN** a concrete result\\n"
            )
            .replace("\\n", "\n"),
        )
        .expect("spec");
        let found = placeholders(&root).expect("report");
        assert_eq!(found, vec![("demo".to_owned(), "FR-A one".to_owned())]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
