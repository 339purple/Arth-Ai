//! DuckDuckGo HTML search scraper — no API key required.
//!
//! DuckDuckGo's HTML endpoint (https://html.duckduckgo.com/html/) is publicly
//! accessible and returns standard HTML that we parse locally. If DDG changes
//! their markup this module needs updating; it does not depend on a secret key
//! or paid tier.

use super::{SearchResult, MAX_RESULTS, MAX_PAGE_BYTES};
use crate::error::{AppError, AppResult};
use reqwest::Client;

const DDG_HTML_ENDPOINT: &str = "https://html.duckduckgo.com/html/";

pub async fn duckduckgo_html(client: &Client, query: &str) -> AppResult<Vec<SearchResult>> {
    let response = client
        .get(DDG_HTML_ENDPOINT)
        .query(&[("q", query), ("kl", "wt-wt"), ("kp", "-2")])
        .header("Accept", "text/html,application/xhtml+xml")
        .header("Accept-Language", "en-US,en;q=0.9")
        .send()
        .await
        .map_err(|e| AppError::Web(format!("Search request failed: {e}")))?;

    if !response.status().is_success() {
        return Err(AppError::Web(format!(
            "Search returned HTTP {}",
            response.status()
        )));
    }

    let body = response
        .text()
        .await
        .map_err(|e| AppError::Web(format!("Failed to read search response: {e}")))?;

    if body.len() > MAX_PAGE_BYTES * 4 {
        tracing::warn!("DDG response unusually large ({} bytes)", body.len());
    }

    parse_ddg_html(&body)
}

/// Parse DuckDuckGo HTML results page.
/// We look for `<a class="result__a"` anchors and adjacent snippets.
fn parse_ddg_html(html: &str) -> AppResult<Vec<SearchResult>> {
    let mut results = Vec::new();

    // Simple state-machine approach — avoids pulling in a full HTML parser crate.
    // DDG HTML structure (stable as of 2024):
    //   <div class="result results_links results_links_deep web-result">
    //     <h2 class="result__title">
    //       <a class="result__a" href="https://...">Title text</a>
    //     </h2>
    //     <a class="result__snippet">Snippet text</a>
    //   </div>

    let mut cursor = html;
    while results.len() < MAX_RESULTS {
        // Find the next result title anchor.
        let Some(anchor_start) = cursor.find("class=\"result__a\"") else {
            break;
        };
        cursor = &cursor[anchor_start..];

        // Extract href from the surrounding tag.
        let href = extract_attr(cursor, "href").unwrap_or_default();
        let url = decode_ddg_url(&href);
        if url.is_empty() || (!url.starts_with("http://") && !url.starts_with("https://")) {
            // Skip navigation links.
            cursor = &cursor[1..];
            continue;
        }

        // Extract title text content.
        let title = extract_tag_text(cursor).unwrap_or_default();

        // Advance past this anchor.
        let Some(close) = cursor.find('>') else {
            break;
        };
        cursor = &cursor[close..];

        // Find the next snippet anchor.
        let snippet = if let Some(snip_start) = cursor.find("class=\"result__snippet\"") {
            let snip_cursor = &cursor[snip_start..];
            extract_tag_text(snip_cursor).unwrap_or_default()
        } else {
            String::new()
        };

        if !title.is_empty() && !url.is_empty() {
            results.push(SearchResult {
                title: title.chars().take(200).collect(),
                url: url.chars().take(2048).collect(),
                snippet: snippet.chars().take(400).collect(),
            });
        }
    }

    Ok(results)
}

/// Extract the value of a named attribute from an HTML tag at the start of `s`.
fn extract_attr(s: &str, attr: &str) -> Option<String> {
    let search = format!("{attr}=\"");
    let start = s.find(&search)? + search.len();
    // Only search within a reasonable tag window.
    let window = s.get(..s.find('>')?.min(2048))?;
    let start_in_window = window.find(&search)? + search.len();
    let end = window[start_in_window..].find('"')? + start_in_window;
    let _ = start; // suppress warning
    Some(html_decode(&window[start_in_window..end]))
}

/// Extract the visible text between the first `>` and the matching `</`.
fn extract_tag_text(s: &str) -> Option<String> {
    let content_start = s.find('>')? + 1;
    let content = s.get(content_start..)?;
    // Limit search to avoid crossing into unrelated tags.
    let window = content.get(..content.find("</")?.min(1024))?;
    Some(strip_html_tags(window))
}

/// DDG often encodes result URLs as /l/?kh=-1&uddg=<url-encoded-url>.
/// We extract the real destination URL from the query parameter.
fn decode_ddg_url(href: &str) -> String {
    if href.starts_with("http://") || href.starts_with("https://") {
        return href.to_string();
    }
    if href.contains("uddg=") {
        let after = href.split("uddg=").nth(1).unwrap_or("");
        let encoded = after.split('&').next().unwrap_or(after);
        return percent_decode(encoded);
    }
    String::new()
}

/// Minimal percent-decoding of URL-encoded strings.
fn percent_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            let h1 = chars.next().unwrap_or('0');
            let h2 = chars.next().unwrap_or('0');
            let hex = format!("{h1}{h2}");
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                out.push(byte as char);
                continue;
            }
        }
        if ch == '+' {
            out.push(' ');
            continue;
        }
        out.push(ch);
    }
    out
}

/// Decode common HTML entities.
fn html_decode(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

/// Strip all HTML tags from a string.
fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut inside_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => inside_tag = true,
            '>' => inside_tag = false,
            _ if !inside_tag => out.push(ch),
            _ => {}
        }
    }
    html_decode(out.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAKE_DDG: &str = r#"
    <div class="result results_links">
      <h2 class="result__title">
        <a class="result__a" href="https://example.com/page">Example Domain</a>
      </h2>
      <a class="result__snippet">This domain is used for illustrative examples.</a>
    </div>
    <div class="result results_links">
      <h2 class="result__title">
        <a class="result__a" href="/l/?uddg=https%3A%2F%2Frust-lang.org%2F&kh=-1">The Rust Language</a>
      </h2>
      <a class="result__snippet">A systems language focused on safety and speed.</a>
    </div>
    "#;

    #[test]
    fn parses_direct_and_encoded_urls() {
        let results = parse_ddg_html(FAKE_DDG).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].url, "https://example.com/page");
        assert_eq!(results[0].title, "Example Domain");
        assert!(results[0].snippet.contains("illustrative"));
        assert_eq!(results[1].url, "https://rust-lang.org/");
    }

    #[test]
    fn percent_decode_works() {
        assert_eq!(percent_decode("hello%20world"), "hello world");
        assert_eq!(percent_decode("foo%2Bbar"), "foo+bar");
        assert_eq!(percent_decode("a+b"), "a b");
    }

    #[test]
    fn strip_html_tags_removes_markup() {
        assert_eq!(strip_html_tags("<b>Bold</b> &amp; <i>italic</i>"), "Bold & italic");
    }
}
