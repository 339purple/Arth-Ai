//! Application update subsystem (Phase 8).
//!
//! SPEC REQUIREMENT:
//! "Application updates and model updates must be separate concepts.
//!  Application update: v1.0 -> v1.1 (bug fixes, UI, native engines)
//!  Model update: old model -> new model (large files controlled by user)
//!  Never silently download multi-gigabyte models."

use crate::error::AppResult;
use serde::Serialize;
use tauri_plugin_updater::UpdaterExt;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateInfo {
    pub current_version: String,
    pub available: bool,
    pub version: Option<String>,
    pub date: Option<String>,
    pub body: Option<String>,
}

#[tauri::command]
pub async fn check_app_update(app: tauri::AppHandle) -> AppResult<AppUpdateInfo> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    match app.updater() {
        Ok(updater) => match updater.check().await {
            Ok(Some(update)) => Ok(AppUpdateInfo {
                current_version,
                available: true,
                version: Some(update.version),
                date: update.date.map(|d| d.to_string()),
                body: update.body,
            }),
            Ok(None) => Ok(AppUpdateInfo {
                current_version,
                available: false,
                version: None,
                date: None,
                body: None,
            }),
            Err(error) => {
                tracing::warn!("Updater check skipped/failed: {error}");
                Ok(AppUpdateInfo {
                    current_version,
                    available: false,
                    version: None,
                    date: None,
                    body: None,
                })
            }
        },
        Err(e) => {
            tracing::warn!("Updater plugin unavailable: {e}");
            Ok(AppUpdateInfo {
                current_version,
                available: false,
                version: None,
                date: None,
                body: None,
            })
        }
    }
}

#[tauri::command]
pub async fn install_app_update(app: tauri::AppHandle) -> AppResult<bool> {
    let updater = app.updater().map_err(|e| crate::error::AppError::Internal(e.to_string()))?;
    if let Some(update) = updater.check().await.map_err(|e| crate::error::AppError::Internal(e.to_string()))? {
        update.download_and_install(|_chunk, _total| {}, || {}).await
            .map_err(|e| crate::error::AppError::Internal(format!("Failed to install update: {e}")))?;
        Ok(true)
    } else {
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn current_version_is_valid_semver() {
        let version = env!("CARGO_PKG_VERSION");
        assert!(!version.is_empty());
        assert!(version.contains('.'));
    }
}
