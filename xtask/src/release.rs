//! Version and release checks (ci-release-process, NFR-MAIN-008/009).
//!
//! - `cargo xtask version <x.y.z[-rc.N]> [YYYY-MM-DD]` writes the workspace
//!   version in the root `Cargo.toml` and the version of `web/package.json`,
//!   and moves the "Unreleased" entries of `CHANGELOG.md` to a new
//!   `## [x.y.z] - date` section (default date: today, UTC).
//! - `cargo xtask release-check <tag>` fails when the tag is not
//!   `v<workspace version>`, when `web/package.json` has another version,
//!   or when `CHANGELOG.md` has no `## [<version>]` section.
//! - Changelog fragments (NFR-MAIN-011, `changelog-fragments`): each pull
//!   request writes its entries in `changelog.d/<name>.md`. `version` adds
//!   them to the release section and deletes them; `release-check` refuses
//!   a left fragment; `cargo xtask changelog` checks them and shows the
//!   "Unreleased" section with them.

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

/// The groups of Keep a Changelog, in their order.
pub const GROUPS: [&str; 6] = [
    "Added",
    "Changed",
    "Deprecated",
    "Removed",
    "Fixed",
    "Security",
];

/// The folder of the changelog fragments, below the workspace root.
pub const FRAGMENT_DIR: &str = "changelog.d";

/// One entry of a fragment: its group and its text (the `- ` line and its
/// continuation lines).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub group: String,
    pub text: String,
}

/// The entries of fragment `name` (NFR-MAIN-011). A fragment has group
/// headings (`### Added` …), entries that start with `- `, continuation
/// lines of an entry and blank lines. Anything else is an error that names
/// the fragment and the line.
pub fn parse_fragment(name: &str, text: &str) -> Result<Vec<Entry>, String> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut group: Option<String> = None;
    let mut open = false;
    for (index, line) in text.lines().enumerate() {
        let at = || format!("{name}:{}", index + 1);
        if let Some(heading) = line.strip_prefix("### ") {
            let heading = heading.trim();
            if !GROUPS.contains(&heading) {
                return Err(format!(
                    "{}: unknown group `{heading}` (use one of {})",
                    at(),
                    GROUPS.join(", ")
                ));
            }
            group = Some(heading.to_owned());
            open = false;
        } else if line.trim().is_empty() {
            open = false;
        } else if line.starts_with("- ") {
            let Some(group) = &group else {
                return Err(format!("{}: an entry before the first group heading", at()));
            };
            entries.push(Entry {
                group: group.clone(),
                text: line.trim_end().to_owned(),
            });
            open = true;
        } else if open && line.starts_with("  ") {
            if let Some(entry) = entries.last_mut() {
                entry.text.push('\n');
                entry.text.push_str(line.trim_end());
            }
        } else {
            return Err(format!(
                "{}: not a group heading, an entry (`- `) or a continuation line",
                at()
            ));
        }
    }
    if entries.is_empty() {
        return Err(format!("{name}: no entry"));
    }
    Ok(entries)
}

/// The changelog with `entries` at the top of their groups in the
/// "Unreleased" section. A group that the section does not have goes to
/// the end of the section, in the order of [`GROUPS`]. None when the
/// changelog has no "Unreleased" section.
pub fn add_entries(changelog: &str, entries: &[Entry]) -> Option<String> {
    let heading = "## [Unreleased]";
    let start = changelog
        .match_indices(heading)
        .map(|(at, _)| at)
        .find(|&at| at == 0 || changelog[..at].ends_with('\n'))?;
    if entries.is_empty() {
        return Some(changelog.to_owned());
    }
    let body_start = start + heading.len();
    let end = changelog[body_start..]
        .find("\n## ")
        .map_or(changelog.len(), |at| body_start + at + 1);
    let mut section = changelog[body_start..end].trim_end().to_owned();
    for group in GROUPS {
        let lines: Vec<&str> = entries
            .iter()
            .filter(|entry| entry.group == group)
            .map(|entry| entry.text.as_str())
            .collect();
        if lines.is_empty() {
            continue;
        }
        let block = lines.join("\n");
        let group_heading = format!("\n### {group}\n");
        match section.find(&group_heading) {
            Some(at) => {
                // After the heading and its blank line.
                let mut insert = at + group_heading.len();
                if section[insert..].starts_with('\n') {
                    insert += 1;
                }
                section.insert_str(insert, &format!("{block}\n"));
            }
            None => section.push_str(&format!("\n\n### {group}\n\n{block}")),
        }
    }
    let rest = &changelog[end..];
    let gap = if rest.is_empty() { "\n" } else { "\n\n" };
    Some(format!("{}{section}{gap}{rest}", &changelog[..body_start]))
}

/// The fragments of `root` as (file name, text), sorted by file name,
/// without `README.md`.
pub fn read_fragments(root: &Path) -> Result<Vec<(String, String)>, String> {
    let dir = root.join(FRAGMENT_DIR);
    let Ok(items) = std::fs::read_dir(&dir) else {
        return Ok(Vec::new());
    };
    let mut fragments = Vec::new();
    for item in items {
        let path = item.map_err(|e| e.to_string())?.path();
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if name == "README.md" || !name.ends_with(".md") {
            continue;
        }
        fragments.push((format!("{FRAGMENT_DIR}/{name}"), read(&path)?));
    }
    fragments.sort();
    Ok(fragments)
}

/// The entries of all fragments of `root`, or the errors of all wrong
/// fragments.
pub fn fragment_entries(root: &Path) -> Result<Vec<Entry>, String> {
    let mut entries = Vec::new();
    let mut problems = Vec::new();
    for (name, text) in read_fragments(root)? {
        match parse_fragment(&name, &text) {
            Ok(found) => entries.extend(found),
            Err(problem) => problems.push(problem),
        }
    }
    if problems.is_empty() {
        Ok(entries)
    } else {
        Err(problems.join("\n"))
    }
}

/// `cargo xtask changelog`: checks the fragments and prints the
/// "Unreleased" section with them.
pub fn show_changelog(root: &Path) -> Result<(), String> {
    let entries = fragment_entries(root)?;
    let changelog = add_entries(&read(&root.join("CHANGELOG.md"))?, &entries)
        .ok_or("CHANGELOG.md has no ## [Unreleased] section")?;
    let start = changelog.find("## [Unreleased]").unwrap_or(0);
    let end = changelog[start + 1..]
        .find("\n## ")
        .map_or(changelog.len(), |at| start + 1 + at);
    println!("{}", &changelog[start..end]);
    eprintln!(
        "xtask changelog: {} entries in {} fragments",
        entries.len(),
        read_fragments(root)?.len()
    );
    Ok(())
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
    let fragments = read_fragments(root)?;
    let with_fragments = add_entries(&read(&changelog_path)?, &fragment_entries(root)?)
        .ok_or("CHANGELOG.md has no ## [Unreleased] section")?;
    let changelog = release_changelog(&with_fragments, version, date)
        .ok_or("CHANGELOG.md has no ## [Unreleased] section")?;
    std::fs::write(&manifest_path, manifest).map_err(|e| e.to_string())?;
    std::fs::write(&package_path, package).map_err(|e| e.to_string())?;
    std::fs::write(&changelog_path, changelog).map_err(|e| e.to_string())?;
    // The release section has the entries now (NFR-MAIN-011).
    for (name, _) in &fragments {
        std::fs::remove_file(root.join(name)).map_err(|e| format!("{name}: {e}"))?;
    }
    if !fragments.is_empty() {
        eprintln!(
            "xtask version: {} changelog fragments added to ## [{version}] and deleted",
            fragments.len()
        );
    }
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
    // A left fragment is an entry that the release section does not have
    // (NFR-MAIN-011): run `cargo xtask version` again.
    for (name, _) in read_fragments(root)? {
        problems.push(format!(
            "{name} is not in a release section (run cargo xtask version {version})"
        ));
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

    /// The text of a job of `ci.yml`: the lines up to the next job.
    fn ci_job<'a>(ci: &'a str, name: &str) -> &'a str {
        let start = ci
            .find(&format!("\n  {name}:\n"))
            .unwrap_or_else(|| panic!("no job {name}"))
            + 1;
        let mut end = start;
        for line in ci[start..].split_inclusive('\n') {
            let next_job = line.starts_with("  ") && !line[2..].starts_with([' ', '#']);
            if end > start && next_job {
                break;
            }
            end += line.len();
        }
        &ci[start..end]
    }

    /// Only `main` saves the Rust build caches. The caches of pull requests
    /// pushed the caches of `main` out of the 10 GB of the repository.
    #[test]
    fn nfr_main_004_only_main_saves_the_build_caches() {
        let setup = std::fs::read_to_string(
            crate::workspace_root().join(".github/actions/setup/action.yml"),
        )
        .expect("action.yml");
        assert!(setup.contains(
            "save-if: ${{ github.ref == 'refs/heads/main' && inputs.save-cache == 'true' }}"
        ));
    }

    #[test]
    fn nfr_main_004_ci_runs_every_gate_on_windows_and_linux_for_pull_requests() {
        let ci = std::fs::read_to_string(crate::workspace_root().join(".github/workflows/ci.yml"))
            .expect("ci.yml")
            .replace("\r\n", "\n");
        assert!(ci.contains("\n  pull_request:"), "no pull_request trigger");
        // The two parts of `cargo xtask ci` are all Rust gates (`main.rs`),
        // and the two parts of the e2e suite are the full suite.
        let matrix = "os: [ubuntu-22.04, windows-latest]\n";
        for (name, gates) in [
            (
                "checks",
                &["run: cargo xtask ci checks\n", "run: cargo xtask web\n"][..],
            ),
            ("rust-tests", &["run: cargo xtask ci tests\n"]),
            ("build", &["run: cargo build -p oosst-station\n"]),
            (
                "e2e",
                &[
                    "part: [shared, alone]\n",
                    "run: npx playwright test\n",
                    "OOSST_E2E_PART: ${{ matrix.part != 'viewing' && matrix.part || '' }}\n",
                ],
            ),
        ] {
            let job = ci_job(&ci, name);
            assert!(job.contains(matrix), "{name} does not run on both systems");
            for gate in gates {
                assert!(job.contains(gate), "the job {name} does not have {gate}");
            }
        }
        // The required checks of `main` are the job `test`. It fails when a
        // gate fails, and also when a gate did not run: GitHub counts a
        // skipped required check as passed.
        let test = ci_job(&ci, "test");
        for line in [
            matrix,
            "    if: always()\n",
            "    needs: [checks, rust-tests, build, e2e]\n",
            r#"test "$(jq -r '[.[].result] | unique | join(" ")' <<< "$GATES")" = success"#,
            "GATES: ${{ toJSON(needs) }}\n",
        ] {
            assert!(test.contains(line), "the job test does not have {line}");
        }
        assert!(!test.contains("name:"), "a required check has another name");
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

    /// A push to a branch cancels the Nightly runs of its older commits: the
    /// workflow `nightly-cancel.yml` is in the group of `nightly.yml`. The
    /// Nightly runs of `main` and the runs of a branch with a push of
    /// documents only continue (ci-release-process 2.6).
    #[test]
    fn nfr_main_004_a_push_to_a_branch_cancels_its_stale_nightly_runs() {
        let root = crate::workspace_root().join(".github/workflows");
        let cancel = std::fs::read_to_string(root.join("nightly-cancel.yml"))
            .expect("nightly-cancel.yml")
            .replace("\r\n", "\n");
        assert!(
            cancel.contains("  push:\n    branches-ignore: [main]\n    paths-ignore:\n"),
            "nightly-cancel.yml cancels the runs of main"
        );
        for path in ["docs/**", "openspec/**", "changelog.d/**", "**.md"] {
            assert!(
                cancel.contains(&format!("      - '{path}'\n")),
                "a push that changes only {path} cancels a run"
            );
        }
        let nightly = std::fs::read_to_string(root.join("nightly.yml")).expect("nightly.yml");
        let group = "concurrency:\n  group: nightly-${{ github.ref }}\n";
        assert!(nightly.replace("\r\n", "\n").contains(group));
        assert!(
            cancel.contains(&format!("{group}  cancel-in-progress: true\n")),
            "nightly-cancel.yml is not in the group of nightly.yml"
        );
    }

    /// NFR-REL-015 "Random input each night": the Nightly runs each kind of
    /// random test of `tools/random/run.mjs` and keeps the logs of a failure.
    #[test]
    fn nfr_rel_015_nightly_runs_each_kind_of_random_test() {
        let root = crate::workspace_root();
        let read = |path: &str| {
            std::fs::read_to_string(root.join(path))
                .unwrap_or_else(|error| panic!("{path}: {error}"))
                .replace("\r\n", "\n")
        };
        let runner = read("tools/random/run.mjs");
        let kinds: Vec<&str> = runner
            .split_once("const KINDS = {\n")
            .and_then(|(_, rest)| rest.split_once("\n};"))
            .expect("KINDS")
            .0
            .lines()
            .filter_map(|line| line.trim().split_once(": () => import("))
            .map(|(kind, _)| kind.trim_matches('\''))
            .collect();
        assert!(kinds.len() >= 8, "{kinds:?}");
        let nightly = read(".github/workflows/nightly.yml");
        let job = nightly
            .split_once("\n  random-tests:\n")
            .expect("random-tests")
            .1;
        assert!(job.contains(&format!("        kind: [{}]\n", kinds.join(", "))));
        assert!(job.contains("SEED: ${{ github.run_number }}\n      - if: failure()\n"));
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

    /// The draft release has a place for the results of the checklist, and
    /// the checklist has each part that NFR-MAIN-010 names. The checks
    /// themselves are manual.
    #[test]
    fn nfr_main_010_draft_release_notes_link_the_checklist() {
        let read = |path: &str| {
            std::fs::read_to_string(crate::workspace_root().join(path)).expect("repository file")
        };
        let workflow = read(".github/workflows/release.yml");
        for text in [
            "/RELEASING.md#release-checklist",
            "- Tested cameras:",
            "- Tested microphones:",
            "- Tested operating systems:",
            "--notes-file notes.md",
        ] {
            assert!(workflow.contains(text), "release.yml has no {text}");
        }
        let checklist = read("RELEASING.md");
        for text in [
            "## Release checklist",
            "| Quick start |",
            "## Hardware matrix",
            "| Linux machine |",
            "| Windows machines |",
            "| Cameras |",
            "| Microphones |",
        ] {
            assert!(checklist.contains(text), "RELEASING.md has no {text}");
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

    const LOG: &str = "# Changelog\n\n## [Unreleased]\n\n### Changed\n\n- Old change.\n\n## [1.0.0] - 2026-12-01\n\n### Fixed\n\n- Old fix.\n";

    #[test]
    fn nfr_main_011_fragment_entries_go_to_the_top_of_their_group() {
        let entries = parse_fragment(
            "changelog.d/a.md",
            "### Changed\n\n- New change,\n  on two lines.\n\n### Added\n\n- New feature.\n",
        )
        .expect("fragment");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].text, "- New change,\n  on two lines.");
        let changelog = add_entries(LOG, &entries).expect("unreleased");
        assert_eq!(
            changelog,
            "# Changelog\n\n## [Unreleased]\n\n### Changed\n\n- New change,\n  on two lines.\n- Old change.\n\n### Added\n\n- New feature.\n\n## [1.0.0] - 2026-12-01\n\n### Fixed\n\n- Old fix.\n"
        );
        // No fragment: the changelog does not change.
        assert_eq!(add_entries(LOG, &[]).as_deref(), Some(LOG));
    }

    #[test]
    fn nfr_main_011_wrong_fragments_name_the_file() {
        for (text, problem) in [
            ("### Changes\n\n- A.\n", "unknown group `Changes`"),
            ("### Fixed\n\n", "no entry"),
            ("- A.\n", "before the first group heading"),
            ("### Fixed\n\nSome text.\n", "not a group heading"),
        ] {
            let error = parse_fragment("changelog.d/x.md", text).expect_err(text);
            assert!(error.starts_with("changelog.d/x.md"), "{error}");
            assert!(error.contains(problem), "{error}");
        }
    }

    #[test]
    fn nfr_main_011_release_adds_and_deletes_the_fragments() {
        let root = std::env::temp_dir().join(format!("oosst-fragments-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("web")).expect("folder");
        std::fs::create_dir_all(root.join(FRAGMENT_DIR)).expect("fragments");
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
        .expect("log");
        std::fs::write(root.join("changelog.d/README.md"), "Not a fragment.\n").expect("readme");
        std::fs::write(root.join("changelog.d/a.md"), "### Fixed\n\n- Fix A.\n").expect("a");
        std::fs::write(root.join("changelog.d/b.md"), "### Added\n\n- Feature B.\n").expect("b");
        set_version(&root, "1.1.0", "2026-12-22").expect("version");
        let changelog = std::fs::read_to_string(root.join("CHANGELOG.md")).expect("read");
        assert_eq!(
            changelog,
            "# Changelog\n\n## [Unreleased]\n\n## [1.1.0] - 2026-12-22\n\n### Added\n\n- Feature B.\n\n### Fixed\n\n- Fix A.\n"
        );
        let left: Vec<String> = read_fragments(&root)
            .expect("fragments")
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert!(left.is_empty(), "{left:?}");
        assert!(root.join("changelog.d/README.md").exists());
        assert!(release_check(&root, "v1.1.0").is_ok());
        // A fragment after the version step: the release check fails.
        std::fs::write(root.join("changelog.d/c.md"), "### Fixed\n\n- Late fix.\n").expect("c");
        let error = release_check(&root, "v1.1.0").expect_err("left fragment");
        assert!(
            error.contains("changelog.d/c.md is not in a release section"),
            "{error}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The fragments of the repository have the right format (NFR-MAIN-011).
    #[test]
    fn nfr_main_011_repository_fragments_are_valid() {
        fragment_entries(&crate::workspace_root()).expect("valid fragments");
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
