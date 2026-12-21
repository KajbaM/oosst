//! Version and release checks (ci-release-process, NFR-MAIN-008/009).
//!
//! - `cargo xtask version <x.y.z[-rc.N]> [YYYY-MM-DD]` writes the workspace
//!   version in the root `Cargo.toml` and the version of `web/package.json`,
//!   and moves the "Unreleased" entries of `CHANGELOG.md` to a new
//!   `## [x.y.z] - date` section (default date: today, UTC).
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

/// The changelog with the entries of `## [Unreleased]` under a new
/// `## [version] - date` heading, and an empty "Unreleased" section above
/// it (Keep a Changelog). A changelog that already has the version stays as
/// it is. None when the changelog has no "Unreleased" section.
pub fn release_changelog(changelog: &str, version: &str, date: &str) -> Option<String> {
    if changelog_has(changelog, version) {
        return Some(changelog.to_owned());
    }
    let heading = "## [Unreleased]";
    let start = changelog
        .match_indices(heading)
        .map(|(at, _)| at)
        .find(|&at| at == 0 || changelog[..at].ends_with('\n'))?;
    let end = start + heading.len();
    Some(format!(
        "{}\n\n## [{version}] - {date}{}",
        &changelog[..end],
        &changelog[end..]
    ))
}

/// The UTC calendar date `YYYY-MM-DD` of a Unix time in seconds (civil
/// date from the day count, proleptic Gregorian calendar).
pub fn utc_date(unix_seconds: u64) -> String {
    let days = i64::try_from(unix_seconds / 86_400).unwrap_or(i64::MAX) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Today as `YYYY-MM-DD`, UTC.
pub fn today_utc() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    utc_date(seconds)
}

pub fn set_version(root: &Path, version: &str, date: &str) -> Result<(), String> {
    if !valid_version(version) {
        return Err(format!("version {version} is not x.y.z or x.y.z-rc.N"));
    }
    let date_shape = date.len() == 10
        && date.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    if !date_shape {
        return Err(format!("date {date} is not YYYY-MM-DD"));
    }
    let manifest_path = root.join("Cargo.toml");
    let manifest = set_workspace_version(&read(&manifest_path)?, version)
        .ok_or("Cargo.toml has no [workspace.package] version")?;
    let package_path = root.join("web").join("package.json");
    let package = set_package_version(&read(&package_path)?, version)
        .ok_or("web/package.json has no version")?;
    let changelog_path = root.join("CHANGELOG.md");
    let changelog = release_changelog(&read(&changelog_path)?, version, date)
        .ok_or("CHANGELOG.md has no ## [Unreleased] section")?;
    std::fs::write(&manifest_path, manifest).map_err(|e| e.to_string())?;
    std::fs::write(&package_path, package).map_err(|e| e.to_string())?;
    std::fs::write(&changelog_path, changelog).map_err(|e| e.to_string())?;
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
        // A Windows failure blocks the merge (ci-release-process 4.1): no
        // job continues on an error.
        assert!(!ci.contains("continue-on-error"), "a CI job does not block");
    }

    /// A new push to a pull request cancels the older CI run of that pull
    /// request. A push to `main` does not cancel the running CI run: it
    /// waits, so that each merge to `main` gets a result. Only one Nightly
    /// run is active at a time (ci-release-process 2.5).
    #[test]
    fn nfr_main_004_workflows_cancel_only_stale_pull_request_runs() {
        let root = crate::workspace_root().join(".github/workflows");
        let ci = std::fs::read_to_string(root.join("ci.yml")).expect("ci.yml");
        assert!(
            ci.contains(
                "concurrency:\n  group: ci-${{ github.event.pull_request.number || github.ref }}\n  cancel-in-progress: ${{ github.event_name == 'pull_request' }}\n"
            ),
            "ci.yml does not cancel only the stale pull request runs"
        );
        let nightly = std::fs::read_to_string(root.join("nightly.yml")).expect("nightly.yml");
        assert!(
            nightly.contains(
                "concurrency:\n  group: nightly-${{ github.ref }}\n  cancel-in-progress: false\n"
            ),
            "nightly.yml does not queue a second run"
        );
        let release = std::fs::read_to_string(root.join("release.yml")).expect("release.yml");
        assert!(
            release.contains("cancel-in-progress: ${{ github.event_name == 'pull_request' }}"),
            "release.yml cancels a tag run"
        );
    }

    #[test]
    fn nfr_port_002_the_windows_ci_job_runs_the_playwright_suite_on_edge() {
        let root = crate::workspace_root();
        let ci = std::fs::read_to_string(root.join(".github/workflows/ci.yml")).expect("ci.yml");
        assert!(
            ci.contains("OOSST_E2E_CHANNEL: ${{ runner.os == 'Windows' && 'msedge' || '' }}"),
            "the Windows e2e does not use Edge"
        );
        let config = std::fs::read_to_string(root.join("web/playwright.config.ts"))
            .expect("playwright config");
        assert!(
            config.contains("process.env.OOSST_E2E_CHANNEL"),
            "the Playwright config does not read OOSST_E2E_CHANNEL"
        );
        assert!(
            config.contains("...devices['Desktop Chrome'], channel"),
            "the Playwright projects do not use the channel"
        );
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
    fn nfr_main_009_version_moves_unreleased_to_a_new_section() {
        let changelog = "# Changelog\n\nIntro.\n\n## [Unreleased]\n\n### Added\n\n- A.\n\n## [0.9.0] - 2026-11-01\n\n- B.\n";
        let next = release_changelog(changelog, "1.1.0", "2026-12-03").expect("released");
        assert_eq!(
            next,
            "# Changelog\n\nIntro.\n\n## [Unreleased]\n\n## [1.1.0] - 2026-12-03\n\n### Added\n\n- A.\n\n## [0.9.0] - 2026-11-01\n\n- B.\n"
        );
        assert!(changelog_has(&next, "1.1.0"));
        // A second run keeps the changelog as it is.
        assert_eq!(
            release_changelog(&next, "1.1.0", "2026-12-04").as_deref(),
            Some(next.as_str())
        );
        assert_eq!(
            release_changelog("# Changelog\n", "1.1.0", "2026-12-03"),
            None
        );
    }

    #[test]
    fn nfr_main_009_version_sets_versions_and_changelog() {
        let root = std::env::temp_dir().join(format!("oosst-version-{}", std::process::id()));
        std::fs::create_dir_all(root.join("web")).expect("folder");
        std::fs::write(
            root.join("Cargo.toml"),
            "[workspace.package]\nversion = \"0.1.0\"\n",
        )
        .expect("manifest");
        std::fs::write(
            root.join("web/package.json"),
            "{\n  \"version\": \"0.1.0\"\n}\n",
        )
        .expect("package");
        std::fs::write(
            root.join("CHANGELOG.md"),
            "# Changelog\n\n## [Unreleased]\n\n- A.\n",
        )
        .expect("changelog");
        assert!(set_version(&root, "1.1.0", "3 December").is_err());
        set_version(&root, "1.1.0", "2026-12-03").expect("set");
        assert!(release_check(&root, "v1.1.0").is_ok());
        let changelog = std::fs::read_to_string(root.join("CHANGELOG.md")).expect("read");
        assert!(changelog.contains("## [Unreleased]\n\n## [1.1.0] - 2026-12-03\n\n- A.\n"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn nfr_main_009_utc_date_from_unix_seconds() {
        assert_eq!(utc_date(0), "1970-01-01");
        assert_eq!(utc_date(951_782_400), "2000-02-29");
        assert_eq!(utc_date(1_796_299_200), "2026-12-03");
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
