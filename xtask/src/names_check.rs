//! NFR-MAIN-007: no commercial product names in the repository. The deny
//! list `xtask/deny-names.txt` has one base64-encoded name per line, so the
//! plain names do not appear in the repository. The check scans the text
//! of every tracked file (`git ls-files`).
//!
//! A match is case-insensitive. It starts at the start of a word (the
//! previous character is not a letter or a digit) or at a camel-case
//! boundary (an upper-case letter after a lower-case one), and it ends
//! before a character that is not a lower-case letter. So a name matches
//! in plain text, in `NameGraphs`, `name_classic` and `timeNameClassic`,
//! and not inside longer ordinary words such as `scatter` or `Celsius`.

use std::path::Path;
use std::process::Command;

const DENY_FILE: &str = "xtask/deny-names.txt";

fn decode_base64(text: &str) -> Option<String> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => u32::from(c - b'A'),
            b'a'..=b'z' => u32::from(c - b'a') + 26,
            b'0'..=b'9' => u32::from(c - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        })
    };
    let bytes: Vec<u8> = text.bytes().filter(|b| *b != b'=').collect();
    let mut out = Vec::new();
    for chunk in bytes.chunks(4) {
        let mut acc = 0_u32;
        for (i, c) in chunk.iter().enumerate() {
            acc |= value(*c)? << (18 - 6 * i);
        }
        let full = [(acc >> 16) as u8, (acc >> 8) as u8, acc as u8];
        out.extend_from_slice(&full[..chunk.len().saturating_sub(1)]);
    }
    String::from_utf8(out).ok()
}

/// The names of the deny list, in lower case.
pub fn deny_names(text: &str) -> Result<Vec<String>, String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            decode_base64(line)
                .map(|n| n.to_lowercase())
                .ok_or_else(|| format!("{DENY_FILE}: bad line {line}"))
        })
        .collect()
}

/// The (1-based line, name) of each deny-listed name in `text`.
pub fn find_names(text: &str, names: &[String]) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let chars: Vec<char> = line.chars().collect();
        let lower: Vec<char> = chars.iter().flat_map(|c| c.to_lowercase()).collect();
        if lower.len() != chars.len() {
            continue; // Unusual case mappings: skip the line rather than misalign.
        }
        for name in names {
            let pattern: Vec<char> = name.chars().collect();
            if pattern.is_empty() || pattern.len() > lower.len() {
                continue;
            }
            for start in 0..=lower.len() - pattern.len() {
                if lower[start..start + pattern.len()] != pattern[..] {
                    continue;
                }
                let begins = start == 0
                    || !chars[start - 1].is_alphanumeric()
                    || (chars[start].is_uppercase() && chars[start - 1].is_lowercase());
                let end = start + pattern.len();
                let ends = end == chars.len() || !chars[end].is_lowercase();
                if begins && ends {
                    found.push((index + 1, name.clone()));
                    break;
                }
            }
        }
    }
    found
}

/// Scans the tracked files of the repository.
pub fn run(root: &Path) -> Result<(), String> {
    let names =
        deny_names(&std::fs::read_to_string(root.join(DENY_FILE)).map_err(|e| e.to_string())?)?;
    let output = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .map_err(|e| e.to_string())?;
    let mut problems = Vec::new();
    for path in output.stdout.split(|b| *b == 0).filter(|p| !p.is_empty()) {
        let path = String::from_utf8_lossy(path).into_owned();
        if path == DENY_FILE {
            continue;
        }
        for (line, name) in find_names(&path.to_lowercase(), &names) {
            let _ = line;
            problems.push(format!("{path}: file name contains {name}"));
        }
        let Ok(text) = std::fs::read_to_string(root.join(&path)) else {
            continue; // Binary or not UTF-8.
        };
        for (line, name) in find_names(&text, &names) {
            problems.push(format!("{path}:{line}: {name}"));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} commercial product name occurrence(s) (NFR-MAIN-007):\n{}",
            problems.len(),
            problems.join("\n")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<String> {
        deny_names(
            &std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/deny-names.txt"))
                .expect("list"),
        )
        .expect("names")
    }

    /// The first deny-listed name with a capital first letter.
    fn capital(name: &str) -> String {
        let mut chars = name.chars();
        chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect())
            .unwrap_or_default()
    }

    #[test]
    fn nfr_main_007_finds_names_in_text_and_identifiers() {
        let names = names();
        let n = &names[0];
        let text = format!(
            "Plain {} here\n{}Graphs.tsx\n{n}_classic\ntime{}Classic\nnothing\n",
            n.to_uppercase(),
            capital(n),
            capital(n)
        );
        let text = text.as_str();
        let lines: Vec<usize> = find_names(text, &names)
            .iter()
            .map(|(line, _)| *line)
            .collect();
        assert_eq!(lines, vec![1, 2, 3, 4]);
    }

    #[test]
    fn nfr_main_007_ignores_ordinary_words() {
        let names = names();
        let text = "scatter plot, scattered points, the mantissa, Celsius degrees\n";
        assert!(
            find_names(text, &names).is_empty(),
            "{:?}",
            find_names(text, &names)
        );
    }

    #[test]
    fn nfr_main_007_deny_list_decodes() {
        assert!(names().len() >= 9);
        assert!(deny_names("@@@").is_err());
    }
}
