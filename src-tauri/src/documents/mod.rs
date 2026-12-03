//! Local document extraction, persistent indexing and citation-backed retrieval.
pub mod commands;
mod extraction;
pub mod service;
use crate::error::{AppError, AppResult};
use serde::Serialize;
pub use service::{Citation, DocumentService};
use sha2::{Digest, Sha256};
use std::{io::Read, path::Path};

const MAX_SOURCE_BYTES: usize = 1024 * 1024;
const MAX_CHUNKS: usize = 6000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceChunk {
    pub ordinal: usize,
    pub content: String,
    pub byte_start: usize,
    pub byte_end: usize,
    pub line_start: usize,
    pub line_end: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextDocumentPreview {
    pub name: String,
    pub sha256: String,
    pub size_bytes: usize,
    pub chunks: Vec<SourceChunk>,
}

/// Conservative UTF-8 byte limits leave room in BGE's 512-token context.
/// Offsets refer to the original decoded source; no whitespace normalization
/// or Markdown execution occurs. Line numbers are one-based and inclusive.
pub fn chunk_text(
    text: &str,
    chunk_bytes: usize,
    overlap_bytes: usize,
) -> AppResult<Vec<SourceChunk>> {
    if !(64..=480).contains(&chunk_bytes) || overlap_bytes > chunk_bytes / 2 {
        return Err(AppError::Validation("Chunk size must be 64–480 UTF-8 bytes, with overlap no greater than half the chunk size".into()));
    }
    if text.len() > MAX_SOURCE_BYTES || text.trim().is_empty() || text.contains('\0') {
        return Err(AppError::Validation(
            "Choose a nonempty UTF-8 text document under 1 MiB without binary NUL bytes".into(),
        ));
    }
    let mut line_starts = vec![0];
    line_starts.extend(text.match_indices('\n').map(|(offset, _)| offset + 1));
    let mut chunks = Vec::new();
    let mut start = 0;
    while start < text.len() {
        if chunks.len() >= MAX_CHUNKS {
            return Err(AppError::Validation(
                "Too many chunks; increase chunk size or use a smaller document".into(),
            ));
        }
        let mut end = (start + chunk_bytes).min(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        // Prefer a line break in the latter half without exceeding the budget.
        if end < text.len() {
            if let Some(relative) = text[start..end].rfind('\n') {
                if relative + 1 >= chunk_bytes / 2 {
                    end = start + relative + 1;
                }
            }
        }
        chunks.push(SourceChunk {
            ordinal: chunks.len(),
            content: text[start..end].into(),
            byte_start: start,
            byte_end: end,
            line_start: line_starts.partition_point(|offset| *offset <= start),
            line_end: line_starts.partition_point(|offset| *offset < end),
        });
        if end == text.len() {
            break;
        }
        let mut next = end.saturating_sub(overlap_bytes).max(start + 1);
        while !text.is_char_boundary(next) {
            next += 1;
        }
        start = next;
    }
    Ok(chunks)
}

pub fn preview(
    path: &Path,
    chunk_bytes: usize,
    overlap_bytes: usize,
) -> AppResult<TextDocumentPreview> {
    let extension = path
        .extension()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ![
        "txt", "md", "markdown", "csv", "rs", "py", "js", "jsx", "ts", "tsx", "json", "yaml",
        "yml", "toml", "html", "css", "go", "c", "cpp", "h", "java", "sql", "log",
    ]
    .contains(&extension.as_str())
    {
        return Err(AppError::Validation("This extractor currently supports UTF-8 text, Markdown, CSV and source-code files. PDF/DOCX extraction is not available yet.".into()));
    }
    let file = std::fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(AppError::Validation("Choose a regular text file".into()));
    }
    let mut bytes = Vec::new();
    file.take((MAX_SOURCE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_SOURCE_BYTES {
        return Err(AppError::Validation(
            "Text document exceeds the 1 MiB import limit".into(),
        ));
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| {
        AppError::Validation(
            "The text document is not UTF-8; convert its encoding before importing".into(),
        )
    })?;
    let chunks = chunk_text(text, chunk_bytes, overlap_bytes)?;
    Ok(TextDocumentPreview {
        name: path
            .file_name()
            .and_then(|v| v.to_str())
            .unwrap_or("document")
            .chars()
            .take(200)
            .collect(),
        sha256: hex::encode(Sha256::digest(&bytes)),
        size_bytes: bytes.len(),
        chunks,
    })
}

#[tauri::command]
pub async fn preview_text_document(
    path: String,
    chunk_bytes: Option<usize>,
    overlap_bytes: Option<usize>,
) -> AppResult<TextDocumentPreview> {
    tokio::task::spawn_blocking(move || {
        preview(
            Path::new(&path),
            chunk_bytes.unwrap_or(448),
            overlap_bytes.unwrap_or(64),
        )
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_chunks_cover_source_with_valid_offsets_and_line_citations() {
        let text = format!(
            "{}\r\n{}\n{}",
            "漢字🙂".repeat(40),
            "second line ".repeat(30),
            "final line"
        );
        let chunks = chunk_text(&text, 128, 24).unwrap();
        assert!(chunks.len() > 2);
        assert_eq!(chunks.first().unwrap().byte_start, 0);
        assert_eq!(chunks.last().unwrap().byte_end, text.len());
        for chunk in &chunks {
            assert_eq!(chunk.content, text[chunk.byte_start..chunk.byte_end]);
            assert!(chunk.content.len() <= 128);
            assert_eq!(
                chunk.line_start,
                text[..chunk.byte_start]
                    .bytes()
                    .filter(|v| *v == b'\n')
                    .count()
                    + 1
            );
            assert_eq!(
                chunk.line_end,
                text.as_bytes()[..chunk.byte_end - 1]
                    .iter()
                    .filter(|v| **v == b'\n')
                    .count()
                    + 1
            );
        }
        for pair in chunks.windows(2) {
            assert!(pair[1].byte_start > pair[0].byte_start);
            assert!(pair[1].byte_start <= pair[0].byte_end);
        }
    }
    #[test]
    fn rejects_binary_empty_and_invalid_budgets() {
        for text in ["", " \n", "binary\0data"] {
            assert!(chunk_text(text, 448, 64).is_err());
        }
        for (size, overlap) in [(0, 0), (481, 0), (128, 65), (usize::MAX, 0)] {
            assert!(chunk_text("text", size, overlap).is_err());
        }
        assert!(chunk_text(&"a".repeat(MAX_SOURCE_BYTES + 1), 448, 64).is_err());
        assert!(chunk_text(&"a".repeat(MAX_SOURCE_BYTES), 64, 32).is_err());
    }
    #[test]
    fn import_preview_hashes_source_and_does_not_modify_it() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("document.md");
        std::fs::write(&source, "# Test\nLocal document content.").unwrap();
        let result = preview(&source, 448, 64).unwrap();
        assert_eq!(result.name, "document.md");
        assert_eq!(
            result.sha256,
            hex::encode(Sha256::digest(std::fs::read(&source).unwrap()))
        );
        assert_eq!(result.chunks[0].line_end, 2);
        assert!(preview(&dir.path().join("unavailable.pdf"), 448, 64)
            .unwrap_err()
            .to_string()
            .contains("PDF/DOCX"));
        std::fs::write(&source, [0xff, 0xfe, 0x80]).unwrap();
        assert!(preview(&source, 448, 64).is_err());
    }
}
