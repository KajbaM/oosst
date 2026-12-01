//! Version and release checks (ci-release-process, NFR-MAIN-008/009).
//!
//! - `cargo xtask version <x.y.z[-rc.N]>` writes the workspace version in
//!   the root `Cargo.toml` and the version of `web/package.json`.
//! - `cargo xtask release-check <tag>` fails when the tag is not
//!   `v<workspace version>`, when `web/package.json` has another version,
//!   or when `CHANGELOG.md` has no `## [<version>]` section.

use std::path::Path;

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// True for `x.y.z` and `x.y.z-rc.N` with numbers only.
pub fn valid_version(version: &str) -> bool {
    let (core, pre) = match version.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (version, None),
    };
    let numbers = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|part| numbers(part))
        && pre.is_none_or(|pre| pre.strip_prefix("rc.").is_some_and(numbers))
}

/// The `version = "…"` of `[workspace.package]` in a Cargo manifest.
pub fn workspace_version(manifest: &str) -> Option<String> {
    let mut inside = false;
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            inside = trimmed == "[workspace.package]";
        } else if inside {
            if let Some(value) = trimmed.strip_prefix("version") {
                let value = value.trim_start().strip_prefix('=')?.trim();
                return Some(value.trim_matches('"').to_owned());
            }
        }
    }
    None
}

/// The manifest with a new workspace version.
pub fn set_workspace_version(manifest: &str, version: &str) -> Option<String> {
    let mut inside = false;
    let mut done = false;
    let lines: Vec<String> = manifest
        .lines()
        .map(|line| {
            let trimmed = line.trim();
            if trimmed.starts_with('[') {
                inside = trimmed == "[workspace.package]";
            } else if inside && !done && trimmed.starts_with("version") {
                done = true;
                return format!("version = \"{version}\"");
            }
            line.to_owned()
        })
        .collect();
    done.then(|| lines.join("\n") + "\n")
}

/// The top-level `"version"` of a package.json text.
pub fn package_version(text: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    value["version"].as_str().map(str::to_owned)
}

/// The package.json text with a new top-level version (the first
/// `"version"` line, which npm writes at the top level).
pub fn set_package_version(text: &str, version: &str) -> Option<String> {
    let start = text.find("\"version\"")?;
    let colon = start + text[start..].find(':')?;
    let open = colon + text[colon..].find('"')?;
    let close = open + 1 + text[open + 1..].find('"')?;
    Some(format!(
        "{}\"{version}\"{}",
        &text[..open],
        &text[close + 1..]
    ))
}

/// True when the changelog has a `## [version]` heading.
pub fn changelog_has(changelog: &str, version: &str) -> bool {
    changelog
        .lines()
        .any(|line| line.trim_start().starts_with(&format!("## [{version}]")))
}

pub fn set_version(root: &Path, version: &str) -> Result<(), String> {
    if !valid_version(version) {
        return Err(format!("version {version} is not x.y.z or x.y.z-rc.N"));
    }
    let manifest_path = root.join("Cargo.toml");
    let manifest = set_workspace_version(&read(&manifest_path)?, version)
        .ok_or("Cargo.toml has no [workspace.package] version")?;
    let package_path = root.join("web").join("package.json");
    let package = set_package_version(&read(&package_path)?, version)
        .ok_or("web/package.json has no version")?;
    std::fs::write(&manifest_path, manifest).map_err(|e| e.to_string())?;
    std::fs::write(&package_path, package).map_err(|e| e.to_string())?;
    eprintln!("xtask version: {version} (run `cargo update -w` and `npm --prefix web install` to update the lock files)");
    Ok(())
}

pub fn release_check(root: &Path, tag: &str) -> Result<(), String> {
    let version =
        workspace_version(&read(&root.join("Cargo.toml"))?).ok_or("no workspace version")?;
    let mut problems = Vec::new();
    if tag != format!("v{version}") {
        problems.push(format!("tag {tag} is not v{version}"));
    }
    if package_version(&read(&root.join("web").join("package.json"))?).as_deref()
        != Some(version.as_str())
    {
        problems.push(format!("web/package.json does not have version {version}"));
    }
    if !changelog_has(&read(&root.join("CHANGELOG.md"))?, &version) {
        problems.push(format!("CHANGELOG.md has no section ## [{version}]"));
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_main_004_ci_runs_every_gate_on_windows_and_linux_for_pull_requests() {
        let ci = std::fs::read_to_string(crate::workspace_root().join(".github/workflows/ci.yml"))
            .expect("ci.yml");
        assert!(ci.contains("\n  pull_request:"), "no pull_request trigger");
        assert!(
            ci.contains("os: [ubuntu-22.04, windows-latest]"),
            "no OS matrix"
        );
        for gate in [
            "run: cargo xtask ci",
            "run: cargo xtask web",
            "run: npm --prefix web run e2e",
        ] {
            assert!(ci.contains(gate), "the test job does not {gate}");
        }
    }

    #[test]
    fn nfr_main_008_versions_are_x_y_z_or_release_candidates() {
        assert!(valid_version("1.0.0"));
        assert!(valid_version("0.9.0-rc.2"));
        assert!(!valid_version("1.0"));
        assert!(!valid_version("1.0.0-beta"));
        assert!(!valid_version("v1.0.0"));
    }

    #[test]
    fn nfr_main_008_version_writes_the_manifest_and_package() {
        let manifest = "[workspace]\nmembers = []\n\n[workspace.package]\nedition = \"2021\"\nversion = \"0.1.0\"\n\n[workspace.dependencies]\nversion = \"x\"\n";
        let next = set_workspace_version(manifest, "1.0.0").expect("set");
        assert_eq!(workspace_version(&next).as_deref(), Some("1.0.0"));
        assert!(next.contains("[workspace.dependencies]\nversion = \"x\""));
        let package =
            "{\n  \"name\": \"web\",\n  \"version\": \"0.1.0\",\n  \"dependencies\": {}\n}\n";
        let next = set_package_version(package, "1.0.0").expect("set");
        assert_eq!(package_version(&next).as_deref(), Some("1.0.0"));
    }

    #[test]
    fn nfr_main_009_release_check_needs_tag_and_changelog() {
        let root = std::env::temp_dir().join(format!("oosst-release-{}", std::process::id()));
        std::fs::create_dir_all(root.join("web")).expect("folder");
        std::fs::write(
            root.join("Cargo.toml"),
            "[workspace.package]\nversion = \"1.0.0\"\n",
        )
        .expect("manifest");
        std::fs::write(root.join("web/package.json"), "{\"version\": \"1.0.0\"}").expect("package");
        std::fs::write(
            root.join("CHANGELOG.md"),
            "# Changelog\n\n## [Unreleased]\n",
        )
        .expect("changelog");
        let error = release_check(&root, "v1.0.1").expect_err("refused");
        assert!(error.contains("tag v1.0.1 is not v1.0.0"));
        assert!(error.contains("no section ## [1.0.0]"));
        std::fs::write(
            root.join("CHANGELOG.md"),
            "# Changelog\n\n## [1.0.0] - 2026-12-01\n",
        )
        .expect("changelog");
        assert!(release_check(&root, "v1.0.0").is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }
}
