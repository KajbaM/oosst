//! Core purity gate (NFR-MAIN-001, AGENTS.md A1): `oosst-core` forbids
//! `unsafe`, has only pure dependencies, and its non-test code does no I/O,
//! starts no thread and reads no clock or environment. `cargo xtask ci`
//! also builds and lints the core for `wasm32-unknown-unknown`.

use std::path::{Path, PathBuf};

/// The dependencies the core may use: maths, serialisation, the schema
/// generator and the seeded random generator (A15).
const ALLOWED_DEPENDENCIES: &[&str] = &[
    "libm",
    "serde",
    "serde_json",
    "schemars",
    "rand_chacha",
    "rand_core",
];

/// Uses that mean I/O, threads, clocks or the environment.
const FORBIDDEN: &[&str] = &[
    "std::fs",
    "std::thread",
    "std::process",
    "std::env",
    "std::io::stdin",
    "SystemTime",
    "Instant::now",
    "TcpStream",
    "UdpSocket",
    "TcpListener",
];

fn rust_files(folder: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn is_test_file(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    name.starts_with("tests") || name.ends_with("_tests.rs") || name == "testutil.rs"
}

/// The `[dependencies]` names of a Cargo.toml text.
fn dependencies(manifest: &str) -> Vec<String> {
    let section = manifest
        .split("\n[dependencies]")
        .nth(1)
        .unwrap_or_default()
        .split("\n[")
        .next()
        .unwrap_or_default();
    section
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| line.split(['=', '.']).next())
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

/// The problems of a core crate folder; empty when it is pure.
pub fn problems(core: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let lib = std::fs::read_to_string(core.join("src/lib.rs")).unwrap_or_default();
    if !lib.contains("#![forbid(unsafe_code)]") {
        out.push("src/lib.rs does not have #![forbid(unsafe_code)]".to_owned());
    }
    let manifest = std::fs::read_to_string(core.join("Cargo.toml")).unwrap_or_default();
    for name in dependencies(&manifest) {
        if !ALLOWED_DEPENDENCIES.contains(&name.as_str()) {
            out.push(format!(
                "Cargo.toml: dependency `{name}` is not in the allow list"
            ));
        }
    }
    let mut files = Vec::new();
    rust_files(&core.join("src"), &mut files);
    for path in files.iter().filter(|path| !is_test_file(path)) {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        // Code after the first test module belongs to the tests.
        let code = text.split("#[cfg(test)]").next().unwrap_or_default();
        for (number, line) in code.lines().enumerate() {
            let line = line.split("//").next().unwrap_or_default();
            for pattern in FORBIDDEN {
                if line.contains(pattern) {
                    // Forward slashes on every platform, so the report and
                    // its test do not depend on the OS.
                    let shown = path
                        .strip_prefix(core)
                        .unwrap_or(path)
                        .to_string_lossy()
                        .replace('\\', "/");
                    out.push(format!("{shown}:{}: uses `{pattern}`", number + 1));
                }
            }
        }
    }
    out
}

/// The CI gate.
pub fn check(root: &Path) -> Result<(), String> {
    let found = problems(&root.join("crates").join("oosst-core"));
    if found.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "oosst-core is not pure (A1):\n{}",
            found.join("\n")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_main_001_repository_core_is_pure() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        assert_eq!(
            problems(&root.join("crates/oosst-core")),
            Vec::<String>::new()
        );
    }

    #[test]
    fn nfr_main_001_finds_unsafe_io_and_extra_dependencies() {
        let core = std::env::temp_dir().join(format!("oosst-purity-{}", std::process::id()));
        std::fs::create_dir_all(core.join("src")).expect("folder");
        std::fs::write(core.join("src/lib.rs"), "pub mod a;\n").expect("lib");
        std::fs::write(
            core.join("src/a.rs"),
            "// std::fs in a comment is fine\npub fn f() { let _ = std::fs::read(\"x\"); }\n\
             #[cfg(test)]\nmod tests { fn g() { let _ = std::time::Instant::now(); } }\n",
        )
        .expect("a");
        std::fs::write(
            core.join("src/b_tests.rs"),
            "fn h() { std::thread::sleep(d); }\n",
        )
        .expect("b");
        std::fs::write(
            core.join("Cargo.toml"),
            "[package]\nname = \"c\"\n\n[dependencies]\nlibm.workspace = true\ntokio = \"1\"\n\n[dev-dependencies]\nrand = \"1\"\n",
        )
        .expect("manifest");
        let found = problems(&core);
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found[0].contains("forbid(unsafe_code)"));
        assert!(found[1].contains("`tokio`"));
        assert!(
            found[2].starts_with("src/a.rs:2: uses `std::fs`"),
            "{found:?}"
        );
        let _ = std::fs::remove_dir_all(&core);
    }
}
