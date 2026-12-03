use super::{Memory, MemoryStatus};
use crate::{
    error::{AppError, AppResult},
    AppState,
};
use tauri::State;

#[tauri::command]
pub fn list_memories(state: State<'_, AppState>) -> AppResult<Vec<Memory>> {
    state.database.list_memories()
}
#[tauri::command]
pub fn memory_status(state: State<'_, AppState>) -> AppResult<MemoryStatus> {
    state.memory.status()
}
#[tauri::command]
pub fn set_memory_settings(
    enabled: bool,
    automatic: bool,
    state: State<'_, AppState>,
) -> AppResult<()> {
    state.database.set_memory_settings(enabled, automatic)
}
#[tauri::command]
pub fn add_memory(content: String, state: State<'_, AppState>) -> AppResult<()> {
    state.database.add_memory(&content, 1.0, "manual", None)
}
#[tauri::command]
pub fn update_memory(id: String, content: String, state: State<'_, AppState>) -> AppResult<()> {
    state.database.update_memory(&id, &content)
}
#[tauri::command]
pub fn delete_memory(id: String, state: State<'_, AppState>) -> AppResult<()> {
    state.database.delete_memory(&id)
}
#[tauri::command]
pub fn clear_memories(state: State<'_, AppState>) -> AppResult<()> {
    state.database.clear_memories()
}
#[tauri::command]
pub fn set_conversation_memory(
    id: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> AppResult<()> {
    state.database.set_conversation_memory(&id, enabled)
}
#[tauri::command]
pub async fn index_memories(state: State<'_, AppState>) -> AppResult<usize> {
    let _guard = state
        .work_gate
        .try_lock()
        .map_err(|_| AppError::Validation("Wait for the current AI operation to finish".into()))?;
    let result = state.memory.index().await;
    state.inference.unload().await;
    result
}
