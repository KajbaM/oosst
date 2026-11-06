//! With the `crosscheck` feature, runs the cross-check corpus natively on
//! the build machine and writes the digests to
//! `$OUT_DIR/native_crosscheck.txt` (docs/20 M2, NFR-MAIN-006). The WASM
//! test compares its own digests with this file.

#[cfg(feature = "crosscheck")]
#[allow(dead_code)]
#[path = "src/crosscheck.rs"]
mod crosscheck;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/crosscheck.rs");
    #[cfg(feature = "crosscheck")]
    {
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"))
            .join("native_crosscheck.txt");
        let report = crosscheck::report(&crosscheck::run());
        std::fs::write(&out, report).expect("write the native cross-check digests");
    }
}
