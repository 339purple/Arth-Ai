use super::{extraction::Section, service::Document};
use crate::{
    error::{AppError, AppResult},
    AppState,
};
use tauri::State;

#[tauri::command]
pub fn list_documents(
    conversation_id: String,
    state: State<'_, AppState>,
) -> AppResult<Vec<Document>> {
    state.documents.list(&conversation_id)
}

#[tauri::command]
pub async fn import_document(
    conversation_id: String,
    path: String,
    chunk_bytes: usize,
    overlap_bytes: usize,
    state: State<'_, AppState>,
) -> AppResult<Document> {
    let guard = state.work_gate.clone().try_lock_owned().map_err(|_| {
        AppError::Validation("Wait for the current AI operation before importing".into())
    })?;
    let service = state.documents.clone();
    tokio::task::spawn_blocking(move || {
        let _guard = guard;
        service.import(
            &conversation_id,
            std::path::Path::new(&path),
            chunk_bytes,
            overlap_bytes,
        )
    })
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub fn document_source(
    conversation_id: String,
    id: String,
    state: State<'_, AppState>,
) -> AppResult<Vec<Section>> {
    state.documents.sections(&conversation_id, &id)
}

#[tauri::command]
pub fn remove_document(
    conversation_id: String,
    id: String,
    state: State<'_, AppState>,
) -> AppResult<()> {
    let _guard = state.work_gate.try_lock().map_err(|_| {
        AppError::Validation("Stop the current operation before removing documents".into())
    })?;
    state.documents.remove(&conversation_id, &id)
}

#[tauri::command]
pub fn enable_document(
    conversation_id: String,
    id: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> AppResult<()> {
    let _guard = state.work_gate.try_lock().map_err(|_| {
        AppError::Validation("Stop the current operation before changing document selection".into())
    })?;
    state.documents.enable(&conversation_id, &id, enabled)
}

#[tauri::command]
pub async fn index_document(
    conversation_id: String,
    id: String,
    state: State<'_, AppState>,
) -> AppResult<()> {
    let _guard = state
        .work_gate
        .try_lock()
        .map_err(|_| AppError::Validation("Another AI operation is running".into()))?;
    let request = format!("document:{id}");
    let cancel = state.inference.reserve(&request).await;
    let result = state.documents.index(&conversation_id, &id, cancel).await;
    state.inference.complete(&request).await;
    result
}

#[tauri::command]
pub async fn pause_document(
    conversation_id: String,
    id: String,
    state: State<'_, AppState>,
) -> AppResult<()> {
    state.documents.require(&conversation_id, &id)?;
    state.inference.cancel(&format!("document:{id}")).await;
    Ok(())
}
