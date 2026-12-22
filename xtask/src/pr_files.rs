//! Tests of `tools/ci/check-pr-files.sh`, the check of the changed files of
//! a pull request (NFR-MAIN-005, NFR-MAIN-009). The script runs in the CI
//! job `changelog` on Linux, without a Rust build.

#![cfg(all(test, unix))]

use std::io::Write;
use std::process::{Command, Stdio};

/// True when the script accepts the changed `files`.
fn passes(check: &str, files: &[&str]) -> bool {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../tools/ci/check-pr-files.sh");
    let mut child = Command::new("sh")
        .args([script, check])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .expect("sh runs");
    child
        .stdin
        .take()
        .expect("standard input")
        .write_all((files.join("\n") + "\n").as_bytes())
        .expect("file list");
    child.wait().expect("exit status").success()
}

#[test]
fn nfr_main_005_product_code_needs_a_spec_change() {
    let core = "crates/oosst-core/src/trace.rs";
    assert!(!passes("spec", &[core]));
    assert!(!passes("spec", &["web/src/App.tsx", "changelog.d/a.md"]));
    assert!(!passes(
        "spec",
        &["data/targets/a.json", "openspec/GAPS.md"]
    ));
    assert!(passes("spec", &[core, "openspec/changes/a/tasks.md"]));
    assert!(passes("spec", &[core, "openspec/specs/shot/spec.md"]));
    assert!(passes("spec", &["web/src/App.tsx", "docs/design/13-ui.md"]));
}

#[test]
fn nfr_main_005_tests_docs_and_generated_files_need_no_spec_change() {
    assert!(passes(
        "spec",
        &[
            "crates/oosst-station/src/audio_tests.rs",
            "crates/oosst-station/src/session_actor/tests_outbox.rs",
            "crates/oosst-station/tests/soak.rs",
            "crates/oosst-core/benches/vision.rs",
            "web/src/App.test.tsx",
            "web/src/generated/settings.schema.json",
            "docs/user/README.md",
            "xtask/src/main.rs",
        ]
    ));
    assert!(passes("spec", &[]));
}

#[test]
fn nfr_main_009_code_needs_a_changelog_entry() {
    let code = "xtask/src/main.rs";
    assert!(!passes("changelog", &[code]));
    assert!(!passes("changelog", &[code, "changelog.d/README.md"]));
    assert!(passes("changelog", &[code, "changelog.d/a.md"]));
    assert!(passes("changelog", &[code, "CHANGELOG.md"]));
    assert!(passes("changelog", &["docs/user/README.md"]));
}
