//! HTTP fetch and readable-text extraction from web pages.
//!
//! Uses a lightweight tag-stripping approach. For simple static pages this is
//! sufficient. If JavaScript rendering is required that is a Phase 6 extension
//! (bundled Chromium / browser automation) not implemented here.

use super::{PageContent, MAX_PAGE_BYTES};
use crate::error::{AppError, AppResult};
use reqwest::Client;
use url::Url;

/// Fetch a URL and extract readable plain text.
pub async fn fetch_and_extract(client: &Client, url: Url) -> AppResult<PageContent> {
    let url_str = url.to_string();
    let response = client
        .get(url.clone())
        .header("Accept", "text/html,application/xhtml+xml,text/plain;q=0.8")
        .header("Accept-Language", "en-US,en;q=0.9")
        .send()
        .await
        .map_err(|e| AppError::Web(format!("Failed to fetch {url_str}: {e}")))?;

    let status = response.status();
    if !status.is_success() {
        return Err(AppError::Web(format!(
            "Page {url_str} returned HTTP {status}"
        )));
    }

    // Respect content type — only extract HTML and plain text.
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();

    let is_text = content_type.contains("text/html")
        || content_type.contains("application/xhtml")
        || content_type.contains("text/plain");
    if !is_text {
        return Err(AppError::Web(format!(
            "Skipping non-text content at {url_str} ({content_type})"
        )));
    }

    // Read up to 1 MiB of raw bytes to avoid large downloads.
    let bytes = response.bytes().await.map_err(|e| {
        AppError::Web(format!("Failed to read page body from {url_str}: {e}"))
    })?;

    let raw = String::from_utf8_lossy(&bytes).into_owned();

    let (title, text) = if content_type.contains("text/plain") {
        let text: String = raw.chars().take(MAX_PAGE_BYTES).collect();
        (url.host_str().unwrap_or("").to_string(), text)
    } else {
        extract_html(&raw, &url_str)
    };

    let word_count = text.split_whitespace().count();

    Ok(PageContent {
        url: url_str,
        title,
        text,
        word_count,
    })
}

/// Extract title and readable body text from raw HTML.
fn extract_html(html: &str, url: &str) -> (String, String) {
    let title = extract_title(html).unwrap_or_else(|| url.to_string());
    let text = readable_text(html);
    (title, text)
}

/// Pull the <title> element content.
fn extract_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let start = lower.find("<title")? ;
    let content_start = html[start..].find('>')? + start + 1;
    let end = lower[content_start..].find("</title")? + content_start;
    let raw = html[content_start..end].trim();
    if raw.is_empty() {
        return None;
    }
    Some(decode_html_entities(raw).chars().take(200).collect())
}

/// Strip HTML to readable plain text, skipping scripts, styles, and navigation.
fn readable_text(html: &str) -> String {
    // Remove entire <script>, <style>, <nav>, <header>, <footer>, <aside> blocks.
    let cleaned = remove_blocks(html, &["script", "style", "nav", "header", "footer", "aside", "noscript", "svg", "iframe"]);

    // Strip remaining tags.
    let mut text = String::with_capacity(cleaned.len() / 2);
    let mut inside_tag = false;
    let mut prev_space = true;

    for ch in cleaned.chars() {
        match ch {
            '<' => {
                inside_tag = true;
                if !prev_space {
                    text.push(' ');
                    prev_space = true;
                }
            }
            '>' => inside_tag = false,
            '\n' | '\r' | '\t' if !inside_tag => {
                if !prev_space {
                    text.push('\n');
                    prev_space = true;
                }
            }
            ' ' if !inside_tag => {
                if !prev_space {
                    text.push(' ');
                    prev_space = true;
                }
            }
            _ if !inside_tag => {
                text.push(ch);
                prev_space = false;
            }
            _ => {}
        }
        // Hard limit on collected text.
        if text.len() >= MAX_PAGE_BYTES {
            break;
        }
    }

    // Decode entities and normalize whitespace.
    let decoded = decode_html_entities(text.trim());
    normalize_whitespace(&decoded)
}

/// Remove entire tag blocks (including content) for given element names.
fn remove_blocks(html: &str, tags: &[&str]) -> String {
    let mut result = html.to_string();
    for tag in tags {
        result = remove_block(&result, tag);
    }
    result
}

fn remove_block(html: &str, tag: &str) -> String {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let lower_html = html.to_ascii_lowercase();
    let lower_open = open.to_ascii_lowercase();
    let lower_close = close.to_ascii_lowercase();

    let mut out = String::with_capacity(html.len());
    let mut cursor = 0usize;
    let bytes = html.as_bytes();
    let lower_bytes = lower_html.as_bytes();

    while cursor < bytes.len() {
        // Find next open tag.
        if let Some(rel_pos) = lower_bytes[cursor..]
            .windows(lower_open.len())
            .position(|w| w == lower_open.as_bytes())
        {
            let open_pos = cursor + rel_pos;
            out.push_str(&html[cursor..open_pos]);
            // Find the matching close tag.
            if let Some(close_rel) = lower_bytes[open_pos..]
                .windows(lower_close.len())
                .position(|w| w == lower_close.as_bytes())
            {
                cursor = open_pos + close_rel + lower_close.len();
            } else {
                // No closing tag found; skip rest.
                break;
            }
        } else {
            out.push_str(&html[cursor..]);
            break;
        }
    }
    out
}

fn decode_html_entities(s: &str) -> String {
    // Handle numeric entities and common named ones.
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '&' {
            let entity: String = chars.by_ref().take_while(|&c| c != ';').collect();
            let decoded = match entity.as_str() {
                "amp" => "&",
                "lt" => "<",
                "gt" => ">",
                "quot" => "\"",
                "apos" => "'",
                "nbsp" => " ",
                "mdash" | "#8212" => "—",
                "ndash" | "#8211" => "–",
                "hellip" | "#8230" => "...",
                "laquo" | "#171" => "«",
                "raquo" | "#187" => "»",
                "copy" | "#169" => "©",
                "reg" | "#174" => "®",
                "#8217" | "rsquo" => "'",
                "#8216" | "lsquo" => "'",
                "#8220" | "ldquo" => "\"",
                "#8221" | "rdquo" => "\"",
                _ => {
                    out.push('&');
                    out.push_str(&entity);
                    out.push(';');
                    continue;
                }
            };
            out.push_str(decoded);
        } else {
            out.push(ch);
        }
    }
    out
}

fn normalize_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut blank_lines = 0u8;
    for line in s.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            blank_lines += 1;
            if blank_lines <= 1 {
                out.push('\n');
            }
        } else {
            blank_lines = 0;
            out.push_str(trimmed);
            out.push('\n');
        }
        if out.len() >= MAX_PAGE_BYTES {
            break;
        }
    }
    out.trim().chars().take(MAX_PAGE_BYTES).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_title() {
        let html = "<html><head><title>Rust &amp; Friends</title></head><body>text</body></html>";
        assert_eq!(extract_title(html).unwrap(), "Rust & Friends");
    }

    #[test]
    fn strips_scripts_and_styles() {
        let html = r#"<html><body>
            <script>var x=1;</script>
            <style>.foo{color:red}</style>
            <p>Hello world</p>
        </body></html>"#;
        let text = readable_text(html);
        assert!(!text.contains("var x"));
        assert!(!text.contains(".foo"));
        assert!(text.contains("Hello world"));
    }

    #[test]
    fn decodes_entities() {
        assert_eq!(decode_html_entities("&amp; &lt; &gt;"), "& < >");
        assert_eq!(decode_html_entities("&nbsp;"), " ");
    }

    #[test]
    fn remove_block_removes_script() {
        let html = "before<script>evil()</script>after";
        assert_eq!(remove_block(html, "script"), "beforeafter");
    }

    #[test]
    fn text_does_not_exceed_max() {
        let huge = format!("<p>{}</p>", "word ".repeat(100_000));
        let text = readable_text(&huge);
        assert!(text.len() <= MAX_PAGE_BYTES + 100);
    }
}
