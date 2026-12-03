//! Offline help (user-documentation, NFR-USA-008). `cargo xtask docs`
//! renders the user guide `docs/user/` to HTML in `web/public/help/`; the
//! web build copies it into `web/dist/help/`, and the station serves it
//! from the binary at `/help/` (no network, A14).
//!
//! The renderer covers the Markdown that `docs/user/STYLE.md` allows:
//! headings, paragraphs, bullet and numbered lists, tables, block quotes,
//! fenced code, inline code, bold, italic, links and images. A link to a
//! `.md` page becomes a link to its `.html` page.

use std::path::Path;

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A link target for the HTML pages: `page.md#x` → `page.html#x`.
fn target(link: &str) -> String {
    if link.starts_with("http://") || link.starts_with("https://") || link.starts_with('#') {
        return link.to_owned();
    }
    let (path, anchor) = link
        .split_once('#')
        .map_or((link, None), |(p, a)| (p, Some(a)));
    let path = path
        .strip_suffix(".md")
        .map_or_else(|| path.to_owned(), |base| format!("{base}.html"));
    match anchor {
        Some(anchor) => format!("{path}#{anchor}"),
        None => path,
    }
}

/// Inline Markdown: code spans, images, links, bold and italic.
pub fn inline(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('`') {
            if let Some(end) = after.find('`') {
                out.push_str(&format!("<code>{}</code>", escape(&after[..end])));
                rest = &after[end + 1..];
                continue;
            }
        }
        let image = rest.starts_with("![");
        if image || rest.starts_with('[') {
            let open = if image { 2 } else { 1 };
            // A link whose label is an image (`[![alt](img)](url)`): the
            // label ends after the image, not at the first `](`.
            let label_from = if !image && rest[1..].starts_with("![") {
                rest.find(')').map_or(0, |end| end + 1)
            } else {
                0
            };
            if let Some(close) = rest[label_from..].find("](").map(|at| at + label_from) {
                if let Some(end) = rest[close..].find(')') {
                    let label = &rest[open..close];
                    let link = rest[close + 2..close + end]
                        .split_whitespace()
                        .next()
                        .unwrap_or_default();
                    if image {
                        out.push_str(&format!(
                            "<img src=\"{}\" alt=\"{}\">",
                            escape(link),
                            escape(label)
                        ));
                    } else {
                        out.push_str(&format!(
                            "<a href=\"{}\">{}</a>",
                            escape(&target(link)),
                            inline(label)
                        ));
                    }
                    rest = &rest[close + end + 1..];
                    continue;
                }
            }
        }
        if let Some(after) = rest.strip_prefix("**") {
            if let Some(end) = after.find("**") {
                out.push_str(&format!("<strong>{}</strong>", inline(&after[..end])));
                rest = &after[end + 2..];
                continue;
            }
        }
        if let Some(after) = rest.strip_prefix('*') {
            if let Some(end) = after.find('*') {
                if end > 0 {
                    out.push_str(&format!("<em>{}</em>", inline(&after[..end])));
                    rest = &after[end + 1..];
                    continue;
                }
            }
        }
        let next = rest
            .char_indices()
            .nth(1)
            .map_or(rest.len(), |(index, _)| index);
        out.push_str(&escape(&rest[..next]));
        rest = &rest[next..];
    }
    out
}

fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_owned())
        .collect()
}

/// The HTML body of a Markdown text.
pub fn body(markdown: &str) -> String {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut out = String::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        let trimmed = line.trim_start();
        if trimmed.is_empty() {
            index += 1;
        } else if trimmed.starts_with("```") {
            let mut code = Vec::new();
            index += 1;
            while index < lines.len() && !lines[index].trim_start().starts_with("```") {
                code.push(lines[index]);
                index += 1;
            }
            index += 1;
            out.push_str(&format!(
                "<pre><code>{}</code></pre>\n",
                escape(&code.join("\n"))
            ));
        } else if let Some(level) =
            (1..=6).find(|level| trimmed.starts_with(&format!("{} ", "#".repeat(*level))))
        {
            out.push_str(&format!(
                "<h{level}>{}</h{level}>\n",
                inline(trimmed[level + 1..].trim())
            ));
            index += 1;
        } else if trimmed.starts_with('|') {
            let header = cells(trimmed);
            index += 2; // the header and the separator row
            out.push_str("<table><thead><tr>");
            for cell in &header {
                out.push_str(&format!("<th>{}</th>", inline(cell)));
            }
            out.push_str("</tr></thead><tbody>\n");
            while index < lines.len() && lines[index].trim_start().starts_with('|') {
                out.push_str("<tr>");
                for cell in cells(lines[index]) {
                    out.push_str(&format!("<td>{}</td>", inline(&cell)));
                }
                out.push_str("</tr>\n");
                index += 1;
            }
            out.push_str("</tbody></table>\n");
        } else if trimmed.starts_with("> ") {
            let mut quote = Vec::new();
            while index < lines.len() && lines[index].trim_start().starts_with('>') {
                quote.push(lines[index].trim_start().trim_start_matches('>').trim());
                index += 1;
            }
            out.push_str(&format!(
                "<blockquote><p>{}</p></blockquote>\n",
                inline(&quote.join(" "))
            ));
        } else if trimmed.starts_with("- ") || ordered(trimmed).is_some() {
            let numbered = ordered(trimmed).is_some();
            // A list that continues after an image or a paragraph keeps its
            // numbers: `start` is the number of its first item.
            let first: u32 = trimmed
                .split('.')
                .next()
                .and_then(|number| number.parse().ok())
                .unwrap_or(1);
            if !numbered {
                out.push_str("<ul>\n");
            } else if first > 1 {
                out.push_str(&format!("<ol start=\"{first}\">\n"));
            } else {
                out.push_str("<ol>\n");
            }
            while index < lines.len() {
                let item = lines[index].trim_start();
                let text = if numbered {
                    ordered(item)
                } else {
                    item.strip_prefix("- ")
                };
                let Some(text) = text else { break };
                let text = text
                    .strip_prefix("[ ] ")
                    .or_else(|| text.strip_prefix("[x] "))
                    .unwrap_or(text);
                out.push_str(&format!("<li>{}</li>\n", inline(text)));
                index += 1;
            }
            out.push_str(if numbered { "</ol>\n" } else { "</ul>\n" });
        } else {
            let mut paragraph = Vec::new();
            while index < lines.len() {
                let next = lines[index].trim_start();
                if next.is_empty()
                    || next.starts_with('#')
                    || next.starts_with('|')
                    || next.starts_with("- ")
                    || next.starts_with("```")
                    || next.starts_with("> ")
                    || ordered(next).is_some()
                {
                    break;
                }
                paragraph.push(next);
                index += 1;
            }
            out.push_str(&format!("<p>{}</p>\n", inline(&paragraph.join(" "))));
        }
    }
    out
}

/// The text after `12. `, when the line is a numbered list item.
fn ordered(line: &str) -> Option<&str> {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0)
        .then(|| line[digits..].strip_prefix(". "))
        .flatten()
}

/// A full HTML page with the title of the first heading.
pub fn page(markdown: &str, depth: usize) -> String {
    let title = markdown
        .lines()
        .find_map(|line| line.strip_prefix("# "))
        .unwrap_or("OOSST help")
        .trim();
    let up = "../".repeat(depth);
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{} · OOSST help</title>\n<link rel=\"stylesheet\" href=\"{up}help.css\">\n\
         <link rel=\"icon\" type=\"image/svg+xml\" href=\"{up}../favicon.svg\">\n</head>\n\
         <body>\n<nav><a href=\"{up}index.html\">OOSST help</a></nav>\n<main>\n{}</main>\n</body>\n</html>\n",
        escape(title),
        body(markdown)
    )
}

const CSS: &str = "body{margin:0;font-family:system-ui,sans-serif;line-height:1.5;color:#1d2321;background:#f7f7f3}\
nav{padding:10px 16px;background:#171b19}nav a{color:#edece5;text-decoration:none;font-weight:600}\
main{max-width:860px;margin:0 auto;padding:16px}img{max-width:100%;border:1px solid #ccd}\
table{border-collapse:collapse;width:100%}th,td{border:1px solid #ccd;padding:6px;text-align:left;vertical-align:top}\
code{background:#e8e9e3;padding:0 3px}pre{background:#e8e9e3;padding:8px;overflow:auto}\
blockquote{margin:0;padding:4px 12px;border-left:4px solid #8ed35b;background:#eef1ea}\n";

/// Renders `docs/user/` into `out` (pages, images and the style sheet).
pub fn render(root: &Path, out: &Path) -> Result<usize, String> {
    let source = root.join("docs").join("user");
    let _ = std::fs::remove_dir_all(out);
    let mut count = 0;
    let mut stack = vec![(source.clone(), 0usize)];
    while let Some((folder, depth)) = stack.pop() {
        for entry in std::fs::read_dir(&folder)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
        {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "_templates" {
                    stack.push((path, depth + 1));
                }
                continue;
            }
            let relative = path.strip_prefix(&source).map_err(|e| e.to_string())?;
            let target_path = out.join(relative);
            std::fs::create_dir_all(target_path.parent().unwrap_or(out))
                .map_err(|e| e.to_string())?;
            if name.ends_with(".md") {
                if name == "STYLE.md" {
                    continue;
                }
                let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
                std::fs::write(target_path.with_extension("html"), page(&text, depth))
                    .map_err(|e| e.to_string())?;
                count += 1;
            } else {
                std::fs::copy(&path, &target_path).map_err(|e| e.to_string())?;
            }
        }
    }
    std::fs::write(out.join("help.css"), CSS).map_err(|e| e.to_string())?;
    Ok(count)
}

pub fn run(root: &Path) -> Result<(), String> {
    let out = root.join("web").join("public").join("help");
    let count = render(root, &out)?;
    eprintln!("xtask docs: {count} pages in web/public/help/");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nfr_usa_008_renders_links_images_lists_and_tables() {
        let html = body("# Title\n\nSee [Setup](setup/calibration.md#steps) and **Start**.\n\n![Live](images/live.png)\n\n1. One.\n2. Two `x<y`.\n\n| A | B |\n|---|---|\n| 1 | 2 |\n");
        assert!(html.contains("<h1>Title</h1>"));
        assert!(html.contains("<a href=\"setup/calibration.html#steps\">Setup</a>"));
        assert!(html.contains("<strong>Start</strong>"));
        assert!(html.contains("<img src=\"images/live.png\" alt=\"Live\">"));
        assert!(html.contains("<ol>\n<li>One.</li>\n<li>Two <code>x&lt;y</code>.</li>\n</ol>"));
        // A list that continues after an image keeps its numbers.
        let continued = body("1. One.\n\n   ![Shot](images/a.png)\n\n2. Two.\n");
        assert!(
            continued.contains("<ol start=\"2\">\n<li>Two.</li>"),
            "{continued}"
        );
        assert!(html.contains("<th>A</th><th>B</th>"));
        assert!(html.contains("<td>1</td><td>2</td>"));
    }

    #[test]
    fn nfr_usa_008_renders_an_image_inside_a_link() {
        let html = inline("[![Donate](images/support.svg)](https://example.org/a) and [b](b.md)");
        assert_eq!(
            html,
            "<a href=\"https://example.org/a\"><img src=\"images/support.svg\" alt=\"Donate\"></a> and <a href=\"b.html\">b</a>"
        );
    }

    #[test]
    fn nfr_usa_008_page_links_the_style_sheet_by_depth() {
        let html = page("# Calibration\n\nText.\n", 1);
        assert!(html.contains("<title>Calibration · OOSST help</title>"));
        assert!(html.contains("href=\"../help.css\""));
        assert!(html.contains("href=\"../index.html\""));
    }
}
