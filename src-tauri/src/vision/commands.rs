use super::{attachments::ImageAttachment, OcrResult, VisionRoute, VisionStatus};
use crate::{
    error::{AppError, AppResult},
    AppState,
};
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub fn vision_status(state: State<'_, AppState>) -> VisionStatus {
    let mut status = state.vision.status();
    status.general_vision_available = status.ocr_runtime_available
        && state.inference.available()
        && state.visual_pipeline().model_paths().is_ok();
    status
}

#[tauri::command]
pub fn vision_route(question: String) -> VisionRoute {
    super::route(&question)
}

#[tauri::command]
pub fn list_images(
    conversation_id: String,
    state: State<'_, AppState>,
) -> AppResult<Vec<ImageAttachment>> {
    state.attachments.list(&conversation_id)
}

#[tauri::command]
pub async fn import_image(
    conversation_id: String,
    path: String,
    state: State<'_, AppState>,
) -> AppResult<ImageAttachment> {
    let service = state.attachments.clone();
    tokio::task::spawn_blocking(move || service.import(&conversation_id, &PathBuf::from(path)))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?
}

#[tauri::command]
pub fn remove_image(
    conversation_id: String,
    id: String,
    state: State<'_, AppState>,
) -> AppResult<()> {
    let _guard = state.work_gate.try_lock().map_err(|_| {
        AppError::Validation("Wait for the current AI operation before removing images".into())
    })?;
    state.attachments.remove(&conversation_id, &id)
}

#[tauri::command]
pub async fn extract_image_text(
    conversation_id: String,
    image_id: String,
    state: State<'_, AppState>,
) -> AppResult<OcrResult> {
    let _guard = state
        .work_gate
        .try_lock()
        .map_err(|_| AppError::Validation("Wait for the current AI operation to finish".into()))?;
    let service = state.attachments.clone();
    let path = tokio::task::spawn_blocking(move || service.image_path(&conversation_id, &image_id))
        .await
        .map_err(|e| AppError::Internal(e.to_string()))??;
    state.vision.extract_text(&path).await
}
