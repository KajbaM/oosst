//! Developer task runner (AGENTS.md §7): `cargo xtask <task>`.
//!
//! - `ci`   Rust quality gates of docs/19 §1 (fmt, clippy, tests, deny, schema).
//! - `web`  Web gates (prettier, eslint, typecheck, vitest).
//! - `all`  Both.
//! - `schema` Regenerate `web/src/generated/settings.schema.json`.
//! - `coverage` oosst-core line coverage gate (docs/20 M1: ≥ 85 %).
//! - `bench` docs/08 §9 performance budgets scaled by a calibration factor
//!   (docs/20 M2, docs/19 §2.7). Not part of `ci`: timing is noisy on shared
//!   machines.
//! - `crosscheck` Native-versus-WASM cross-check (docs/20 M2, NFR-MAIN-006).
//!   `ci` also runs it when `wasm-pack` and `node` are installed.
//! - `golden` Replays `testdata/golden` and compares with `expected.json`
//!   (FR-DATA-009, docs/19 §3). `ci` runs it.
//! - `ci` also checks that each id of `docs/archive` has a requirement in
//!   openspec (`spec-consolidation` 3.1).
//! - `traceability [--list]` Requirement ids without a test (docs/19 §5,
//!   NFR-MAIN-002). `ci` fails when the uncovered Must ids grow.

mod archive_ids;
mod bench;
mod core_purity;
mod crosscheck;
#[cfg(test)]
mod defaults_check;
mod docs_html;
mod golden;
mod links_check;
mod names_check;
mod package;
mod placeholders;
mod release;
mod settings_check;
mod test_retry;
mod third_party;
mod traceability;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let task = std::env::args().nth(1).unwrap_or_default();
    let root = workspace_root();
    let result = match task.as_str() {
        "ci" => rust_gates(&root),
        "web" => web_gates(&root),
        "all" => rust_gates(&root).and_then(|()| web_gates(&root)),
        "schema" => settings_check::write_schema(&root),
        "coverage" => core_coverage(&root),
        "bench" => bench::run(&root),
        "crosscheck" => crosscheck::run(&root),
        "names" => names_check::run(&root),
        "links" => links_check::run(&root),
        "docs" => docs_html::run(&root),
        "version" => match std::env::args().nth(2) {
            Some(version) => {
                let date = std::env::args().nth(3).unwrap_or_else(release::today_utc);
                release::set_version(&root, &version, &date)
            }
            None => Err("usage: cargo xtask version <x.y.z[-rc.N]> [YYYY-MM-DD]".to_owned()),
        },
        "licenses" => third_party::licenses(&root),
        "sbom" => third_party::sbom(&root),
        "package" => match std::env::args().nth(2).as_deref() {
            Some("linux") => package::linux(&root),
            Some("windows") => package::windows(&root),
            _ => Err("usage: cargo xtask package <linux|windows>".to_owned()),
        },
        "release-check" => match std::env::args().nth(2) {
            Some(tag) => release::release_check(&root, &tag),
            None => Err("usage: cargo xtask release-check <tag>".to_owned()),
        },
        "golden" => golden::run(&root),
        "traceability" => {
            return traceability::run(&root, &std::env::args().skip(2).collect::<Vec<_>>())
        }
        "placeholders" => {
            return placeholders::run(&root, &std::env::args().skip(2).collect::<Vec<_>>())
        }
        _ => {
            eprintln!("usage: cargo xtask <ci|web|all|schema|coverage|bench|crosscheck|names|links|placeholders|traceability|golden|version|release-check|package|licenses|sbom|docs>");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => {
            eprintln!("xtask {task}: all gates passed");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("xtask {task}: FAILED: {message}");
            ExitCode::FAILURE
        }
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn rust_gates(root: &Path) -> Result<(), String> {
    run(root, "cargo", &["fmt", "--all", "--", "--check"])?;
    run(
        root,
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    run(
        root,
        "cargo",
        &[
            "clippy",
            "-p",
            "oosst-core",
            "--target",
            "wasm32-unknown-unknown",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    // Run every test binary, so one CI run reports all failures. In CI a
    // failed test runs once more (docs/19 §2.6).
    test_retry::run(root)?;
    eprintln!("xtask: no commercial product names (NFR-MAIN-007)");
    names_check::run(root)?;
    eprintln!("xtask: documentation links (NFR-USA-007)");
    links_check::run(root)?;
    eprintln!("xtask: placeholder scenarios do not grow (NFR-MAIN-005)");
    placeholders::ratchet(root)?;
    traceability::ratchet(root)?;
    eprintln!("xtask: archived requirement ids exist in openspec (NFR-MAIN-005)");
    archive_ids::check(root)?;
    core_purity::check(root)?;
    golden::run(root)?;
    eprintln!("xtask: settings schema file and appendix A sync");
    settings_check::check_schema(root)?;
    settings_check::check_appendix(root)?;
    if tool_available("cargo", &["deny", "--version"]) {
        run(root, "cargo", &["deny", "check"])?;
    } else {
        return Err("cargo-deny is not installed (cargo install cargo-deny --locked)".into());
    }
    if crosscheck::available() {
        crosscheck::run(root)?;
    } else {
        eprintln!("xtask: SKIPPED the native-versus-WASM cross-check: install wasm-pack and node");
    }
    Ok(())
}

fn web_gates(root: &Path) -> Result<(), String> {
    let web = root.join("web");
    let npm = if cfg!(windows) { "npm.cmd" } else { "npm" };
    run(&web, npm, &["run", "format:check"])?;
    run(&web, npm, &["run", "lint"])?;
    run(&web, npm, &["run", "typecheck"])?;
    run(&web, npm, &["test"])?;
    third_party::web_licenses_check(root)
}

/// docs/20 M1 acceptance: `oosst-core` line coverage ≥ 85 %.
const CORE_COVERAGE_MIN_PCT: &str = "85";

fn core_coverage(root: &Path) -> Result<(), String> {
    if !tool_available("cargo", &["llvm-cov", "--version"]) {
        return Err(
            "cargo-llvm-cov is not installed (cargo install cargo-llvm-cov --locked)".into(),
        );
    }
    run(
        root,
        "cargo",
        &[
            "llvm-cov",
            "-p",
            "oosst-core",
            "--summary-only",
            "--fail-under-lines",
            CORE_COVERAGE_MIN_PCT,
        ],
    )
}

fn tool_available(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn run(dir: &Path, program: &str, args: &[&str]) -> Result<(), String> {
    eprintln!("xtask: $ {program} {}", args.join(" "));
    let status = Command::new(program)
        .args(args)
        .current_dir(dir)
        .status()
        .map_err(|e| format!("could not start `{program}`: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "`{program} {}` exited with {status}",
            args.join(" ")
        ))
    }
}
