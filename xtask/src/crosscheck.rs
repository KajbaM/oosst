//! Native-versus-WASM cross-check (docs/20 M2 acceptance, NFR-MAIN-006).
//!
//! 1. The `oosst-wasm` build script runs the corpus `src/crosscheck.rs`
//!    natively. A native test compares a second native run with it.
//! 2. `wasm-pack` builds the same crate for wasm32 (release, as the web
//!    app ships it) with the `crosscheck` feature.
//! 3. Node.js loads the package and compares `crosscheck_report()` (run
//!    in wasm32) with `crosscheck_native_report()`, section by section.

use std::path::Path;
use std::process::Command;

/// The Node.js check. It prints each section and exits with 1 on a
/// difference.
const NODE_CHECK: &str = r#"
const pkg = require(process.argv[1]);
const wasm = pkg.crosscheck_report();
const native = pkg.crosscheck_native_report();
const a = wasm.trim().split('\n');
const b = native.trim().split('\n');
let failed = a.length !== b.length || a.length === 0;
for (let i = 0; i < Math.max(a.length, b.length); i++) {
  const same = a[i] === b[i];
  if (!same) failed = true;
  console.log(`${same ? 'same' : 'DIFFERENT'}  wasm32 ${a[i]}  native ${b[i]}`);
}
process.exit(failed ? 1 : 0);
"#;

/// True when `wasm-pack` and `node` are installed.
pub fn available() -> bool {
    super::tool_available("wasm-pack", &["--version"])
        && super::tool_available("node", &["--version"])
}

pub fn run(root: &Path) -> Result<(), String> {
    super::run(
        root,
        "cargo",
        &[
            "test",
            "-p",
            "oosst-wasm",
            "--features",
            "crosscheck",
            "--test",
            "crosscheck",
        ],
    )?;
    if !available() {
        return Err("wasm-pack and node are needed for the wasm32 cross-check".into());
    }
    let out_dir = root.join("target").join("crosscheck-pkg");
    let out = out_dir.to_string_lossy().into_owned();
    super::run(
        root,
        "wasm-pack",
        &[
            "build",
            "crates/oosst-wasm",
            "--target",
            "nodejs",
            "--release",
            "--no-pack",
            "--out-dir",
            &out,
            "--out-name",
            "oosst_wasm",
            "--",
            "--features",
            "crosscheck",
        ],
    )?;
    let module = out_dir.join("oosst_wasm.js");
    eprintln!("xtask: $ node -e <cross-check> {}", module.display());
    let status = Command::new("node")
        .args(["-e", NODE_CHECK])
        .arg(&module)
        .current_dir(root)
        .status()
        .map_err(|e| format!("could not start `node`: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("native and wasm32 outputs differ (see the DIFFERENT lines)".into())
    }
}
