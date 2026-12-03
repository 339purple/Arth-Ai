//! Restricted local web research — Phase 6.
//!
//! Permitted operations:
//!   web_search(query)  → search results from DuckDuckGo HTML (no API key)
//!   read_page(url)     → extract readable text from a public URL
//!   research(query)    → orchestrate search + multi-page extraction
//!
//! Restrictions enforced here (not only in the UI):
//!   - Only GET requests; no POST, PUT, PATCH, DELETE.
//!   - URLs must use https:// or http:// schemes only.
//!   - No localhost, 127.x, 10.x, 192.168.x, 172.16–31.x (SSRF protection).
//!   - Maximum page content: 64 KiB extracted text.
//!   - Maximum simultaneous pages: 8 (caller-enforced via `max_pages` cap).
//!   - No cookies persisted between requests.
//!   - No automatic redirects to non-http(s) schemes.
//!   - The LLM never directly executes web requests.

pub mod commands;
mod extractor;
mod search;

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, Ipv6Addr};
use url::Url;

/// Persisted web research settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebSettings {
    pub enabled: bool,
    pub max_pages: usize,
}

impl Default for WebSettings {
    fn default() -> Self {
        Self { enabled: false, max_pages: 4 }
    }
}

/// Maximum extracted text kept per page (bytes).
pub const MAX_PAGE_BYTES: usize = 65_536;
/// Hard cap on pages regardless of caller request.
pub const MAX_PAGES: usize = 8;
/// Maximum search results to return.
pub const MAX_RESULTS: usize = 14;
/// HTTP request timeout in seconds.
pub const REQUEST_TIMEOUT_SECS: u64 = 15;

/// A single web search result.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

/// Extracted text from a fetched web page.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageContent {
    pub url: String,
    pub title: String,
    pub text: String,
    pub word_count: usize,
}

/// A cited web source attached to a research answer.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebSource {
    pub label: String,
    pub url: String,
    pub title: String,
    pub excerpt: String,
}

/// Progress event emitted during a research session.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResearchProgress {
    /// "searching" | "reading" | "done" | "error"
    pub stage: String,
    pub message: String,
    pub results_found: usize,
    pub pages_read: usize,
}

/// The stateless research service.  Clone-cheap via inner Arc.
#[derive(Clone)]
pub struct WebResearchService {
    client: reqwest::Client,
}

impl WebResearchService {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .user_agent("Mozilla/5.0 (compatible; Arthai/1.0; +https://arthai.app)")
            .timeout(std::time::Duration::from_secs(REQUEST_TIMEOUT_SECS))
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                // Only follow http/https redirects; block everything else.
                let url = attempt.url();
                if url.scheme() == "http" || url.scheme() == "https" {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .no_proxy()
            .build()
            .expect("web research HTTP client");
        Self { client }
    }

    /// Search DuckDuckGo HTML (no API key required).
    pub async fn search(&self, query: &str) -> AppResult<Vec<SearchResult>> {
        let query = sanitize_query(query)?;
        search::duckduckgo_html(&self.client, &query).await
    }

    /// Download and extract readable text from a single URL.
    pub async fn read_page(&self, raw_url: &str) -> AppResult<PageContent> {
        let url = validate_url(raw_url)?;
        extractor::fetch_and_extract(&self.client, url).await
    }

    /// High-level research: search + read up to `max_pages` sources.
    pub async fn research(
        &self,
        query: &str,
        max_pages: usize,
    ) -> AppResult<(Vec<PageContent>, Vec<SearchResult>)> {
        let limit = max_pages.clamp(1, MAX_PAGES);
        let results = self.search(query).await?;
        let urls: Vec<String> = results
            .iter()
            .take(limit)
            .map(|r| r.url.clone())
            .collect();
        let mut pages = Vec::new();
        for url in &urls {
            match self.read_page(url).await {
                Ok(page) => pages.push(page),
                Err(error) => {
                    tracing::warn!("web research: skipping {url}: {error}");
                }
            }
        }
        Ok((pages, results))
    }
}

impl Default for WebResearchService {
    fn default() -> Self {
        Self::new()
    }
}

/// Validate and return a URL that passes SSRF and scheme checks.
pub fn validate_url(raw: &str) -> AppResult<Url> {
    if raw.len() > 2048 {
        return Err(AppError::Validation("URL too long".into()));
    }
    let url = Url::parse(raw)
        .map_err(|_| AppError::Validation(format!("Not a valid URL: {raw}")))?;
    match url.scheme() {
        "http" | "https" => {}
        _ => return Err(AppError::Validation("Only http/https URLs are permitted".into())),
    }
    // Block private/loopback ranges (SSRF protection).
    if let Some(host) = url.host() {
        if is_private_url_host(host) {
            return Err(AppError::Validation(
                "Requests to local network addresses are not permitted".into(),
            ));
        }
    }
    Ok(url)
}

fn is_private_url_host(host: url::Host<&str>) -> bool {
    match host {
        url::Host::Ipv4(v4) => is_private_v4(v4),
        url::Host::Ipv6(v6) => is_private_v6(v6),
        url::Host::Domain(domain) => {
            let lower = domain.to_lowercase();
            lower == "localhost" || lower.ends_with(".local") || lower.ends_with(".internal")
        }
    }
}

fn is_private_v4(ip: Ipv4Addr) -> bool {
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_unspecified()
        || {
            // 172.16.0.0/12
            let octets = ip.octets();
            octets[0] == 172 && (16..=31).contains(&octets[1])
        }
}

fn is_private_v6(ip: Ipv6Addr) -> bool {
    ip.is_loopback() || ip.is_unspecified()
}

fn sanitize_query(query: &str) -> AppResult<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() || trimmed.len() > 500 {
        return Err(AppError::Validation(
            "Search query must be 1–500 characters".into(),
        ));
    }
    Ok(trimmed.to_string())
}

/// Build a context block from web pages for injection into the LLM prompt.
pub fn build_web_context(pages: &[PageContent], budget: usize) -> (String, Vec<WebSource>) {
    if pages.is_empty() {
        return (String::new(), vec![]);
    }
    let mut sources = Vec::new();
    let mut block = String::from("Web research results:\n\n");
    let per_page = (budget / pages.len()).max(512);

    for (index, page) in pages.iter().enumerate() {
        let label = format!("[W{}]", index + 1);
        let excerpt: String = page.text.chars().take(per_page).collect();
        let excerpt = excerpt.trim().to_string();
        if excerpt.is_empty() {
            continue;
        }
        block.push_str(&format!("{label} {}\n{excerpt}\n\n", page.title));
        sources.push(WebSource {
            label: label.clone(),
            url: page.url.clone(),
            title: page.title.clone(),
            excerpt: page.text.chars().take(300).collect(),
        });
        if block.len() >= budget {
            break;
        }
    }
    (block, sources)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_private_ips() {
        for url in [
            "http://127.0.0.1/secret",
            "http://localhost/admin",
            "http://192.168.1.1/",
            "http://10.0.0.1/",
            "http://172.20.0.5/",
            "http://[::1]/",
        ] {
            assert!(validate_url(url).is_err(), "should reject: {url}");
        }
    }

    #[test]
    fn accepts_public_https() {
        assert!(validate_url("https://example.com/page?q=test").is_ok());
        assert!(validate_url("http://example.org/").is_ok());
    }

    #[test]
    fn rejects_non_http_schemes() {
        for url in ["ftp://example.com/", "file:///etc/passwd", "javascript:alert(1)"] {
            assert!(validate_url(url).is_err(), "should reject scheme: {url}");
        }
    }

    #[test]
    fn web_context_respects_budget() {
        let pages = vec![
            PageContent {
                url: "https://a.com".into(),
                title: "A".into(),
                text: "word ".repeat(1000),
                word_count: 1000,
            },
            PageContent {
                url: "https://b.com".into(),
                title: "B".into(),
                text: "other ".repeat(1000),
                word_count: 1000,
            },
        ];
        let (block, sources) = build_web_context(&pages, 2048);
        assert!(block.len() <= 2048 + 256); // small tolerance for labels
        assert!(!sources.is_empty());
    }

    #[test]
    fn empty_query_rejected() {
        assert!(sanitize_query("").is_err());
        assert!(sanitize_query("   ").is_err());
        assert!(sanitize_query(&"x".repeat(501)).is_err());
        assert!(sanitize_query("valid query").is_ok());
    }
}
