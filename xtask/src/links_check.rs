//! Markdown link check of the user-facing documents (user-documentation,
//! NFR-USA-007): every relative link of `docs/user/**/*.md`, `docs/dev/*.md`
//! and the root `README.md`, `CONTRIBUTING.md` and `SECURITY.md` must point
//! to a file or a folder that exists. External links (`http:`, `https:`,
//! `mailto:`) and in-page anchors are not checked.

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

/// Broken links as `file: target`.
pub fn broken(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    markdown_files(&root.join("docs").join("user"), &mut files);
    markdown_files(&root.join("docs").join("dev"), &mut files);
    for name in ["README.md", "CONTRIBUTING.md", "SECURITY.md"] {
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

pub fn run(root: &Path) -> Result<(), String> {
    let broken = broken(root);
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
}
