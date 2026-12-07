//! Runs the workspace tests. In CI, a failed test runs one more time
//! (docs/19 §2.6, project owner decision 2026-12-07).
//!
//! GitHub runners are slow and shared, so a test with real-time timing can
//! fail once. The retry runs only the failed tests, by exact name. A test
//! that passes on the retry is "flaky": the run prints a warning and, on
//! GitHub Actions, an annotation and a line in the job summary. A test that
//! fails on each try fails the gate. Local runs do not retry.

use std::{
    collections::BTreeSet,
    env,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};

/// More failed tests than this are not a timing problem: no retry.
const MAX_RETRIED: usize = 5;

/// Runs `cargo test --workspace --no-fail-fast` with retries.
pub fn run(root: &Path) -> Result<(), String> {
    let retries = retries_from_env(
        env::var("OOSST_TEST_RETRIES").ok().as_deref(),
        env::var("CI").ok().as_deref(),
    )?;
    let base = ["test", "--workspace", "--no-fail-fast"];
    let (ok, output) = cargo_test(root, &base, &[])?;
    if ok {
        return Ok(());
    }
    let mut failed = failed_tests(&output);
    if retries == 0 {
        return Err("`cargo test --workspace --no-fail-fast` failed".into());
    }
    if failed.is_empty() || failed.iter().any(|name| !retryable(name)) {
        return Err(
            "`cargo test --workspace --no-fail-fast` failed (a build or doc test failure; no retry)"
                .into(),
        );
    }
    if failed.len() > MAX_RETRIED {
        return Err(format!(
            "{} tests failed; more than {MAX_RETRIED} is not a timing problem, so no retry",
            failed.len()
        ));
    }
    let mut flaky = Vec::new();
    for attempt in 1..=retries {
        eprintln!(
            "xtask: retry {attempt} of {retries} for {} failed test(s): {}",
            failed.len(),
            failed.iter().cloned().collect::<Vec<_>>().join(", ")
        );
        let mut filter: Vec<&str> = vec!["--exact"];
        filter.extend(failed.iter().map(String::as_str));
        let (_, output) = cargo_test(root, &base, &filter)?;
        let passed = passed_tests(&output);
        let still: BTreeSet<String> = failed
            .iter()
            .filter(|name| !passed.contains(*name))
            .cloned()
            .collect();
        flaky.extend(failed.difference(&still).cloned());
        failed = still;
        if failed.is_empty() {
            break;
        }
    }
    report_flaky(&flaky);
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "tests failed on each try: {}",
            failed.into_iter().collect::<Vec<_>>().join(", ")
        ))
    }
}

/// `OOSST_TEST_RETRIES` wins; else 1 retry when `CI` is set, else none.
fn retries_from_env(retries: Option<&str>, ci: Option<&str>) -> Result<u32, String> {
    match retries {
        Some(value) => value
            .trim()
            .parse()
            .map_err(|_| format!("OOSST_TEST_RETRIES is not a number: {value:?}")),
        None => Ok(u32::from(ci.is_some_and(|value| {
            !value.is_empty() && value != "0" && value != "false"
        }))),
    }
}

/// Runs cargo test, prints its standard output line by line and returns it.
fn cargo_test(root: &Path, base: &[&str], filter: &[&str]) -> Result<(bool, String), String> {
    let mut args: Vec<&str> = base.to_vec();
    if !filter.is_empty() {
        args.push("--");
        args.extend_from_slice(filter);
    }
    eprintln!("xtask: $ cargo {}", args.join(" "));
    let mut child = Command::new("cargo")
        .args(&args)
        .current_dir(root)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not start `cargo`: {e}"))?;
    let mut output = String::new();
    if let Some(stdout) = child.stdout.take() {
        let mut out = std::io::stdout().lock();
        for line in BufReader::new(stdout).lines() {
            let line = line.map_err(|e| format!("could not read the cargo output: {e}"))?;
            // A closed terminal must not stop the tests.
            let _ = writeln!(out, "{line}");
            output.push_str(&line);
            output.push('\n');
        }
    }
    let status = child
        .wait()
        .map_err(|e| format!("could not wait for `cargo`: {e}"))?;
    Ok((status.success(), output))
}

/// Names of the tests that libtest reports as `FAILED`.
fn failed_tests(output: &str) -> BTreeSet<String> {
    tests_with_result(output, "FAILED")
}

/// Names of the tests that libtest reports as `ok`.
fn passed_tests(output: &str) -> BTreeSet<String> {
    tests_with_result(output, "ok")
}

fn tests_with_result(output: &str, result: &str) -> BTreeSet<String> {
    let suffix = format!(" ... {result}");
    output
        .lines()
        .filter_map(|line| line.trim_end().strip_prefix("test "))
        .filter_map(|rest| rest.strip_suffix(suffix.as_str()))
        .map(str::to_owned)
        .collect()
}

/// A doc test name ("src/lib.rs - item (line 3)") cannot be selected with
/// `--exact` in each test binary, so it is not retried.
fn retryable(name: &str) -> bool {
    !name.contains(' ')
}

fn report_flaky(flaky: &[String]) {
    if flaky.is_empty() {
        return;
    }
    let github = env::var_os("GITHUB_ACTIONS").is_some();
    for name in flaky {
        eprintln!("xtask: FLAKY: {name} failed, then passed on the retry");
        if github {
            println!(
                "::warning title=Flaky test::{name} failed, then passed on the retry. \
                 Add it to openspec/GAPS.md, Flaky tests."
            );
        }
    }
    if let Some(path) = env::var_os("GITHUB_STEP_SUMMARY") {
        let mut text = String::from("### Flaky Rust tests (passed on the retry)\n\n");
        for name in flaky {
            text.push_str(&format!("- `{name}`\n"));
        }
        let written = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .and_then(|mut file| file.write_all(text.as_bytes()));
        if let Err(error) = written {
            eprintln!("xtask: could not write the job summary: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTPUT: &str = "\
running 3 tests
test diagnostics::tests::fr_set_010_diagnostics ... FAILED
test hub::tests::fr_net_001_order ... ok
test nfr_lat_004_nfr_lat_005_shot_and_command_latency_at_two_clients ... FAILED
test nfr_lat_004_nfr_lat_005_shot_and_command_latency_at_two_clients has been running for over 60 seconds
test src/lib.rs - score (line 12) ... FAILED
test slow_one ... ignored

failures:
    diagnostics::tests::fr_set_010_diagnostics

test result: FAILED. 1 passed; 2 failed; 1 ignored; 0 measured; 0 filtered out
";

    #[test]
    fn ci_test_retry_reads_failed_and_passed_test_names() {
        let failed: Vec<_> = failed_tests(OUTPUT).into_iter().collect();
        assert_eq!(
            failed,
            [
                "diagnostics::tests::fr_set_010_diagnostics",
                "nfr_lat_004_nfr_lat_005_shot_and_command_latency_at_two_clients",
                "src/lib.rs - score (line 12)",
            ]
        );
        let passed: Vec<_> = passed_tests(OUTPUT).into_iter().collect();
        assert_eq!(passed, ["hub::tests::fr_net_001_order"]);
    }

    #[test]
    fn ci_test_retry_does_not_retry_doc_tests() {
        assert!(retryable("diagnostics::tests::fr_set_010_diagnostics"));
        assert!(!retryable("src/lib.rs - score (line 12)"));
    }

    #[test]
    fn ci_test_retry_retries_once_only_in_ci() {
        assert_eq!(retries_from_env(None, None), Ok(0));
        assert_eq!(retries_from_env(None, Some("")), Ok(0));
        assert_eq!(retries_from_env(None, Some("false")), Ok(0));
        assert_eq!(retries_from_env(None, Some("true")), Ok(1));
        assert_eq!(retries_from_env(Some("2"), None), Ok(2));
        assert_eq!(retries_from_env(Some("0"), Some("true")), Ok(0));
        assert!(retries_from_env(Some("x"), None).is_err());
    }
}
