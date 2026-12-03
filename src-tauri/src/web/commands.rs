//! Tauri commands for restricted web research (Phase 6).

use super::{PageContent, ResearchProgress, SearchResult, WebSettings};
use crate::{error::AppResult, AppState};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, State};

#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WebSettingsPayload {
    pub enabled: bool,
    pub max_pages: usize,
    pub search_mode: String,
}

#[tauri::command]
pub async fn web_search(
    query: String,
    state: State<'_, AppState>,
) -> AppResult<Vec<SearchResult>> {
    state.web.search(&query).await
}

#[tauri::command]
pub async fn web_read_page(
    url: String,
    state: State<'_, AppState>,
) -> AppResult<PageContent> {
    state.web.read_page(&url).await
}

#[tauri::command]
pub async fn web_research(
    query: String,
    max_pages: usize,
    conversation_id: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> AppResult<WebResearchResult> {
    // Check setting: web research must be explicitly enabled.
    let settings = state.database.web_settings()?;
    if !settings.enabled {
        return Err(crate::error::AppError::Validation(
            "Web research is disabled. Enable it in Settings > Web.".into(),
        ));
    }
    let limit = max_pages.clamp(1, super::MAX_PAGES);

    // Emit: searching.
    let _ = app.emit(
        "web://progress",
        ResearchProgress {
            stage: "searching".into(),
            message: format!("Searching the web for: {query}"),
            results_found: 0,
            pages_read: 0,
        },
    );

    let results = state.web.search(&query).await?;
    let found = results.len();

    let _ = app.emit(
        "web://progress",
        ResearchProgress {
            stage: "reading".into(),
            message: format!("Found {found} results. Reading sources…"),
            results_found: found,
            pages_read: 0,
        },
    );

    let urls: Vec<String> = results.iter().take(limit).map(|r| r.url.clone()).collect();
    let mut pages = Vec::new();
    for (index, url) in urls.iter().enumerate() {
        match state.web.read_page(url).await {
            Ok(page) => {
                pages.push(page.clone());
                let _ = app.emit(
                    "web://progress",
                    ResearchProgress {
                        stage: "reading".into(),
                        message: format!("Read: {}", page.title),
                        results_found: found,
                        pages_read: index + 1,
                    },
                );
            }
            Err(error) => {
                tracing::warn!("web_research: skipping {url}: {error}");
            }
        }
    }

    // Persist sources to the database.
    let saved_sources = state.database.save_web_sources(&conversation_id, &pages)?;

    let _ = app.emit(
        "web://progress",
        ResearchProgress {
            stage: "done".into(),
            message: format!("Read {} sources.", pages.len()),
            results_found: found,
            pages_read: pages.len(),
        },
    );

    Ok(WebResearchResult {
        pages,
        search_results: results,
        sources: saved_sources,
    })
}

#[tauri::command]
pub fn get_web_settings(state: State<'_, AppState>) -> AppResult<WebSettings> {
    state.database.web_settings()
}

#[tauri::command]
pub fn set_web_settings(
    enabled: bool,
    max_pages: usize,
    state: State<'_, AppState>,
) -> AppResult<()> {
    state.database.set_web_settings(enabled, max_pages)
}

#[tauri::command]
pub async fn web_status() -> WebStatus {
    WebStatus { available: true }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebResearchResult {
    pub pages: Vec<PageContent>,
    pub search_results: Vec<SearchResult>,
    pub sources: Vec<crate::web::WebSource>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebStatus {
    pub available: bool,
}
