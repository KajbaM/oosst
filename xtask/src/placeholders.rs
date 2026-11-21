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

/// The most placeholder requirements CI accepts. Lower it in each change
/// that replaces placeholders; never raise it (spec-consolidation 2.2).
pub const LIMIT: usize = 181;

/// The CI gate: fails when the count is above [`LIMIT`].
pub fn ratchet(root: &Path) -> Result<(), String> {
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
