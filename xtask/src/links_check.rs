//! Markdown link check of the user-facing documents (user-documentation,
//! NFR-USA-007): every relative link of `docs/**/*.md`, of the Markdown files
//! in the root and of the `README.md` files of the tools and packages must
//! point to a file or a folder that exists. External links (`http:`, `https:`,
//! `mailto:`) and in-page anchors are not checked.
//!
//! A scenario names the test that checks it. Each source file in backticks
//! in `openspec/specs/` and `docs/design/` must exist too.

use std::path::{Path, PathBuf};

fn markdown_files(folder: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            markdown_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "md") {
            out.push(path);
        }
    }
}

/// The link targets of a Markdown text: `](target)` and `](target "title")`.
pub fn links(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("](") {
        let after = &rest[start + 2..];
        let Some(end) = after.find(')') else {
            break;
        };
        let target = after[..end].split_whitespace().next().unwrap_or_default();
        out.push(target.trim_matches(|c| c == '<' || c == '>').to_owned());
        rest = &after[end..];
    }
    out
}

fn external(target: &str) -> bool {
    target.is_empty()
        || target.starts_with('#')
        || ["http://", "https://", "mailto:"]
            .iter()
            .any(|scheme| target.starts_with(scheme))
}

/// The Markdown files with links outside `docs/`. `CHANGELOG.md` is history:
/// its links can name files that a later release removed.
const ROOT_FILES: [&str; 8] = [
    "AGENTS.md",
    "CODE_OF_CONDUCT.md",
    "CONTRIBUTING.md",
    "README.md",
    "RELEASING.md",
    "SECURITY.md",
    "packaging/linux/README.md",
    "tools/vm/README.md",
];

/// Broken links as `file: target`.
pub fn broken(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    markdown_files(&root.join("docs"), &mut files);
    for name in ROOT_FILES {
        files.push(root.join(name));
    }
    files.sort();
    let mut out = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        // Template placeholders are not links.
        if file
            .components()
            .any(|part| part.as_os_str() == "_templates")
        {
            continue;
        }
        let folder = file.parent().unwrap_or(root);
        for target in links(&text) {
            if external(&target) {
                continue;
            }
            let path = target.split('#').next().unwrap_or_default();
            if !folder.join(path).exists() {
                out.push(format!(
                    "{}: {target}",
                    file.strip_prefix(root).unwrap_or(&file).display()
                ));
            }
        }
    }
    out
}

/// The folders whose files a document names with the full path.
const SOURCE_FOLDERS: [&str; 4] = ["crates/", "web/", "tools/", "xtask/"];
/// The extensions of files that a person writes. A build makes the others.
const SOURCE_EXTENSIONS: [&str; 8] = ["rs", "ts", "tsx", "mjs", "css", "sh", "ps1", "py"];

/// The source files in backticks in a Markdown text.
fn source_files(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .flat_map(|line| line.split('`').skip(1).step_by(2))
        .filter(|name| {
            SOURCE_FOLDERS.iter().any(|folder| name.starts_with(folder))
                && !name.contains(|c: char| c.is_whitespace() || "*<{".contains(c))
                && Path::new(name)
                    .extension()
                    .is_some_and(|ext| SOURCE_EXTENSIONS.iter().any(|known| ext == *known))
        })
}

/// The named source files that do not exist, as `file: name`.
fn missing_sources(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    markdown_files(&root.join("openspec").join("specs"), &mut files);
    markdown_files(&root.join("docs").join("design"), &mut files);
    files.sort();
    let mut out = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        for name in source_files(&text).filter(|name| !root.join(name).exists()) {
            out.push(format!(
                "{}: {name}",
                file.strip_prefix(root).unwrap_or(&file).display()
            ));
        }
    }
    out.dedup();
    out
}

pub fn run(root: &Path) -> Result<(), String> {
    let mut broken = broken(root);
    broken.extend(missing_sources(root));
    if broken.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "broken documentation links:\n{}",
            broken.join("\n")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_usa_007_finds_link_targets() {
        let text = "See [a](a.md), [b](../b.md#part \"Title\"), [web](https://x.org) and ![i](images/x.png).";
        assert_eq!(
            links(text),
            vec!["a.md", "../b.md#part", "https://x.org", "images/x.png"]
        );
        assert!(external("https://x.org"));
        assert!(external("#top"));
        assert!(!external("a.md"));
    }

    #[test]
    fn nfr_main_005_finds_the_source_files_of_a_requirement() {
        let text = "- **WHEN** a frame comes (`crates/a/src/b.rs`, `web/e2e/x.spec.ts`)\n\
                    Not checked: `web/pkg/x.wasm`, `crates/*/src/lib.rs`, `b.rs`, web/src/y.ts\n\
                    `cargo run crates/x.rs`";
        assert_eq!(
            source_files(text).collect::<Vec<_>>(),
            ["crates/a/src/b.rs", "web/e2e/x.spec.ts"]
        );
    }
}
