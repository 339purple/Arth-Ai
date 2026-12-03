//! Privacy-preserving structured diagnostic bundle export (Phase 8).
//!
//! SPEC REQUIREMENT:
//! "Create structured local logs. Do not record conversation text by default.
//!  Provide an Export Diagnostic Logs button.
//!  Never include user content, chat text, document contents, memories, or image contents."

use crate::{error::AppResult, storage::Database};
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStats {
    pub models_bytes: u64,
    pub attachments_bytes: u64,
    pub database_bytes: u64,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticReport {
    pub exported_at: String,
    pub os: String,
    pub architecture: String,
    pub cpu: String,
    pub total_ram_gb: f32,
    pub gpu: Option<String>,
    pub backend: String,
    pub installed_models_count: usize,
    pub conversations_count: usize,
    pub messages_count: usize,
    pub documents_count: usize,
    pub memories_count: usize,
    pub web_research_enabled: bool,
    pub storage: StorageStats,
}

pub fn generate_report(
    database: &Database,
    models_dir: &Path,
    attachments_dir: &Path,
    db_path: &Path,
    profile: super::HardwareProfile,
) -> AppResult<DiagnosticReport> {
    let db = database.connection()?;

    let conversations_count: i64 = db
        .query_row("SELECT count(*) FROM conversations", [], |r| r.get(0))
        .unwrap_or(0);
    let messages_count: i64 = db
        .query_row("SELECT count(*) FROM messages", [], |r| r.get(0))
        .unwrap_or(0);
    let documents_count: i64 = db
        .query_row("SELECT count(*) FROM documents", [], |r| r.get(0))
        .unwrap_or(0);
    let memories_count: i64 = db
        .query_row("SELECT count(*) FROM memories", [], |r| r.get(0))
        .unwrap_or(0);
    let installed_models_count: i64 = db
        .query_row("SELECT count(*) FROM models WHERE managed=1", [], |r| {
            r.get(0)
        })
        .unwrap_or(0);

    let web_enabled: bool = db
        .query_row(
            "SELECT value FROM settings WHERE key='web_enabled'",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .map(|v| v == "1" || v == "true")
        .unwrap_or(false);

    // Filesystem enumeration must not hold the shared connection lock.
    drop(db);
    let models_bytes = dir_size(models_dir);
    let attachments_bytes = dir_size(attachments_dir);
    let database_bytes = std::fs::metadata(db_path).map(|m| m.len()).unwrap_or(0);
    let total_bytes = models_bytes + attachments_bytes + database_bytes;

    Ok(DiagnosticReport {
        exported_at: chrono::Utc::now().to_rfc3339(),
        os: profile.os,
        architecture: profile.architecture,
        cpu: profile.cpu,
        total_ram_gb: (profile.total_ram_bytes as f32 / (1024.0 * 1024.0 * 1024.0) * 10.0).round()
            / 10.0,
        gpu: profile.gpu.map(|g| format!("{} ({})", g.name, g.vendor)),
        backend: profile.backend,
        installed_models_count: installed_models_count as usize,
        conversations_count: conversations_count as usize,
        messages_count: messages_count as usize,
        documents_count: documents_count as usize,
        memories_count: memories_count as usize,
        web_research_enabled: web_enabled,
        storage: StorageStats {
            models_bytes,
            attachments_bytes,
            database_bytes,
            total_bytes,
        },
    })
}

fn dir_size(path: &Path) -> u64 {
    if !path.is_dir() {
        return 0;
    }
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    total += meta.len();
                } else if meta.is_dir() {
                    total += dir_size(&entry.path());
                }
            }
        }
    }
    total
}

use rusqlite::OptionalExtension;
