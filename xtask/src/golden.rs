//! Golden dataset gate (FR-DATA-009, docs/19 §3): replays each
//! `testdata/golden/<name>` with the release station and compares the
//! outputs with its `expected.json` within the docs/19 §3.3 tolerances
//! (`oosst_core::dataset::compare`). A dataset changes only through
//! `oosst-station replay --emit` with a human approval (AGENTS.md rule 7).

use oosst_core::dataset::{compare, Expected, Manifest};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The dataset folders: each has `manifest.json` and `expected.json`.
pub fn datasets(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root.join("testdata").join("golden")) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.join("manifest.json").is_file() && path.join("expected.json").is_file())
        .collect();
    out.sort();
    out
}

fn text(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// The largest number of replays at the same time. A replay keeps its dataset
/// in memory.
const AT_ONCE: usize = 4;

/// `cargo xtask golden`, also a step of `cargo xtask ci`.
pub fn run(root: &Path) -> Result<(), String> {
    let found = datasets(root);
    if found.is_empty() {
        eprintln!("xtask golden: no dataset in testdata/golden");
        return Ok(());
    }
    crate::run(
        root,
        "cargo",
        &["build", "--release", "-p", "oosst-station"],
    )?;
    // The folder of the build above: another folder can hold an old station.
    let target_dir = std::env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into());
    let station = root.join(target_dir).join("release/oosst-station");
    // A replay runs in real time and mostly waits, and its result does not
    // depend on the load (FR-DATA-009). So some replays run at the same time.
    let mut failures = Vec::new();
    for group in found.chunks(AT_ONCE) {
        let results = std::thread::scope(|scope| {
            let replays: Vec<_> = group
                .iter()
                .map(|folder| scope.spawn(|| replay(root, &station, folder)))
                .collect();
            replays
                .into_iter()
                .map(|replay| {
                    replay
                        .join()
                        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
                })
                .collect::<Vec<_>>()
        });
        for differences in results {
            failures.extend(differences?);
        }
    }
    if failures.is_empty() {
        eprintln!("xtask golden: {} datasets pass", found.len());
        Ok(())
    } else {
        Err(format!("golden datasets differ:\n{}", failures.join("\n")))
    }
}

/// Replays the dataset in `folder` with `station` and gives the differences
/// from its `expected.json`.
fn replay(root: &Path, station: &Path, folder: &Path) -> Result<Vec<String>, String> {
    let name = folder
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_owned();
    let work = std::env::temp_dir().join(format!("oosst-golden-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|error| error.to_string())?;
    let actual_path = work.join("actual.json");
    let output = Command::new(station)
        .arg("replay")
        .arg(folder)
        .arg("--emit")
        .arg(&actual_path)
        .env("OOSST_HISTORY_PATH", work.join("oosst.db"))
        .env("OOSST_SETTINGS_PATH", work.join("station-settings.json"))
        .env("OOSST_APP_SETTINGS_PATH", work.join("app-settings.json"))
        .env("OOSST_NO_TRAY", "1")
        .output()
        .map_err(|error| format!("{}: {error}", station.display()))?;
    eprint!(
        "xtask golden: replay {name}\n{}",
        String::from_utf8_lossy(&output.stdout)
    );
    if !output.status.success() {
        return Ok(vec![format!(
            "{name}: replay failed ({})\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        )]);
    }
    let parse_error = |file: &str, error: serde_json::Error| format!("{name}/{file}: {error}");
    let manifest: Manifest = serde_json::from_str(&text(&folder.join("manifest.json"))?)
        .map_err(|error| parse_error("manifest.json", error))?;
    let expected: Expected = serde_json::from_str(&text(&folder.join("expected.json"))?)
        .map_err(|error| parse_error("expected.json", error))?;
    let actual: Expected = serde_json::from_str(&text(&actual_path)?)
        .map_err(|error| parse_error("actual.json", error))?;
    let target = std::fs::read_to_string(
        root.join("data/targets")
            .join(format!("{}.json", manifest.target_id)),
    )
    .ok()
    .and_then(|json| oosst_core::Target::load(&json).ok());
    let _ = std::fs::remove_dir_all(&work);
    Ok(compare(&expected, &actual, target.as_ref())
        .into_iter()
        .map(|difference| format!("{name}: {difference}"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_data_009_datasets_need_a_manifest_and_an_expected_file() {
        let root = std::env::temp_dir().join(format!("oosst-golden-list-{}", std::process::id()));
        let golden = root.join("testdata/golden");
        for (name, files) in [
            ("b_full", &["manifest.json", "expected.json"][..]),
            ("a_half", &["manifest.json"][..]),
        ] {
            std::fs::create_dir_all(golden.join(name)).expect("folder");
            for file in files {
                std::fs::write(golden.join(name).join(file), "{}").expect("file");
            }
        }
        assert_eq!(datasets(&root), vec![golden.join("b_full")]);
        assert!(datasets(&root.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
