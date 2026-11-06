//! Native cross-check plumbing (docs/20 M2 acceptance, NFR-MAIN-006).
//!
//! The build script runs the corpus natively and stores the digests.
//! This test runs the corpus again in the test binary and compares. The
//! wasm32 comparison is `cargo xtask crosscheck`: it builds the crate for
//! wasm32 with this feature and calls `crosscheck_report()` under Node.js.
#![cfg(feature = "crosscheck")]

use oosst_wasm::crosscheck::{report, run};
use oosst_wasm::NATIVE_CROSSCHECK;

#[test]
fn nfr_main_006_native_and_wasm_give_identical_outputs() {
    let here = report(&run());
    assert_eq!(here.lines().count(), 8, "{here}");
    assert_eq!(here, NATIVE_CROSSCHECK);
}
