use super::{assess, catalog, CatalogModel, Compatibility};
use crate::{
    error::{AppError, AppResult},
    hardware::HardwareProfile,
    storage::Database,
};
use futures_util::StreamExt;
use reqwest::{header::RANGE, StatusCode};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
use tauri::{AppHandle, Emitter};
use tokio::{io::AsyncWriteExt, sync::Mutex};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogView {
    #[serde(flatten)]
    pub model: CatalogModel,
    pub compatibility: Compatibility,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadEvent {
    pub model_id: String,
    pub state: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct ModelService {
    database: Database,
    models_dir: PathBuf,
    client: reqwest::Client,
    downloads: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

impl ModelService {
    pub fn new(database: Database, models_dir: PathBuf) -> Self {
        Self {
            database,
            models_dir,
            client: reqwest::Client::builder()
                .user_agent("Arthai/0.1")
                .build()
                .expect("HTTP client"),
            downloads: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn list_catalog(&self, hardware: &HardwareProfile) -> AppResult<Vec<CatalogView>> {
        let installed = self
            .database
            .list_models()?
            .into_iter()
            .filter(|item| item.installed)
            .map(|item| item.id)
            .collect::<std::collections::HashSet<_>>();
        Ok(catalog()
            .into_iter()
            .map(|model| CatalogView {
                compatibility: assess(&model, hardware),
                installed: installed.contains(&model.id),
                model,
            })
            .collect())
    }

    pub async fn start_download(
        &self,
        app: AppHandle,
        model_id: &str,
        hardware: &HardwareProfile,
        allow_incompatible: bool,
    ) -> AppResult<DownloadEvent> {
        let model = catalog()
            .into_iter()
            .find(|item| item.id == model_id)
            .ok_or_else(|| AppError::Validation("Unknown catalog model".into()))?;
        let compatibility = assess(&model, hardware);
        if !compatibility.compatible && !allow_incompatible {
            return Err(AppError::Validation(format!(
                "{}; enable the compatibility override to continue",
                compatibility.reason
            )));
        }
        let mut downloads = self.downloads.lock().await;
        if downloads.contains_key(model_id) {
            return Err(AppError::Validation(
                "This model is already downloading".into(),
            ));
        }
        let cancellation = CancellationToken::new();
        downloads.insert(model.id.clone(), cancellation.clone());
        drop(downloads);

        let initial = DownloadEvent {
            model_id: model.id.clone(),
            state: "downloading".into(),
            downloaded_bytes: 0,
            total_bytes: model.download_size_bytes,
            error: None,
        };
        let service = self.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(error) = service.download(&app, &model, cancellation).await {
                let failed = DownloadEvent {
                    model_id: model.id.clone(),
                    state: "error".into(),
                    downloaded_bytes: service.partial_size(&model).await,
                    total_bytes: model.download_size_bytes,
                    error: Some(error.to_string()),
                };
                let _ = app.emit("model://progress", failed);
            }
            service.downloads.lock().await.remove(&model.id);
        });
        Ok(initial)
    }

    pub async fn pause(&self, model_id: &str) -> AppResult<()> {
        let downloads = self.downloads.lock().await;
        let token = downloads.get(model_id).ok_or_else(|| {
            AppError::Validation("This model is not currently downloading".into())
        })?;
        token.cancel();
        Ok(())
    }

    pub async fn remove(&self, model_id: &str) -> AppResult<()> {
        if let Some(token) = self.downloads.lock().await.get(model_id) {
            token.cancel();
        }
        let (path, managed) = self.database.remove_model(model_id)?;
        if managed {
            let candidate = PathBuf::from(path);
            if candidate.parent() == Some(self.models_dir.as_path()) && candidate.is_file() {
                tokio::fs::remove_file(candidate).await?;
            }
        }
        Ok(())
    }

    async fn partial_size(&self, model: &CatalogModel) -> u64 {
        tokio::fs::metadata(self.partial_path(model))
            .await
            .map(|metadata| metadata.len())
            .unwrap_or(0)
    }

    fn partial_path(&self, model: &CatalogModel) -> PathBuf {
        self.models_dir.join(format!("{}.part", model.filename))
    }
    fn final_path(&self, model: &CatalogModel) -> PathBuf {
        self.models_dir.join(&model.filename)
    }

    async fn download(
        &self,
        app: &AppHandle,
        model: &CatalogModel,
        cancellation: CancellationToken,
    ) -> AppResult<()> {
        tokio::fs::create_dir_all(&self.models_dir).await?;
        let partial = self.partial_path(model);
        let final_path = self.final_path(model);
        let mut downloaded = self
            .partial_size(model)
            .await
            .min(model.download_size_bytes);
        let remaining = model.download_size_bytes.saturating_sub(downloaded);
        let free = fs2::available_space(&self.models_dir)?;
        if free < remaining.saturating_add(536_870_912) {
            return Err(AppError::Validation(
                "Not enough disk space to finish this download".into(),
            ));
        }

        if downloaded < model.download_size_bytes {
            let mut request = self.client.get(&model.download_url);
            if downloaded > 0 {
                request = request.header(RANGE, format!("bytes={downloaded}-"));
            }
            let response = request.send().await?;
            if !response.status().is_success() {
                return Err(AppError::Inference(format!(
                    "Model download failed with status {}",
                    response.status()
                )));
            }
            let append = downloaded > 0 && response.status() == StatusCode::PARTIAL_CONTENT;
            if !append {
                downloaded = 0;
            }
            let mut options = tokio::fs::OpenOptions::new();
            options.create(true).write(true);
            if append {
                options.append(true);
            } else {
                options.truncate(true);
            }
            let mut file = options.open(&partial).await?;
            let mut stream = response.bytes_stream();
            let mut last_report = downloaded;
            loop {
                tokio::select! {
                    _ = cancellation.cancelled() => {
                        file.flush().await?;
                        app.emit("model://progress", DownloadEvent { model_id:model.id.clone(),state:"paused".into(),downloaded_bytes:downloaded,total_bytes:model.download_size_bytes,error:None }).map_err(|error| AppError::Internal(error.to_string()))?;
                        return Ok(());
                    }
                    chunk = stream.next() => match chunk {
                        Some(Ok(bytes)) => {
                            downloaded = downloaded.saturating_add(bytes.len() as u64);
                            if downloaded > model.download_size_bytes { return Err(AppError::Validation("Remote file exceeded its declared size".into())); }
                            file.write_all(&bytes).await?;
                            if downloaded.saturating_sub(last_report) >= 2 * 1024 * 1024 {
                                last_report = downloaded;
                                let _ = app.emit("model://progress", DownloadEvent { model_id:model.id.clone(),state:"downloading".into(),downloaded_bytes:downloaded,total_bytes:model.download_size_bytes,error:None });
                            }
                        }
                        Some(Err(error)) => return Err(error.into()),
                        None => break,
                    }
                }
            }
            file.flush().await?;
        }
        if downloaded != model.download_size_bytes {
            return Err(AppError::Inference(format!(
                "Download stopped at {downloaded} of {} bytes; it can be resumed",
                model.download_size_bytes
            )));
        }
        app.emit(
            "model://progress",
            DownloadEvent {
                model_id: model.id.clone(),
                state: "verifying".into(),
                downloaded_bytes: downloaded,
                total_bytes: model.download_size_bytes,
                error: None,
            },
        )
        .map_err(|error| AppError::Internal(error.to_string()))?;
        let verify_path = partial.clone();
        let actual_hash = tokio::task::spawn_blocking(move || hash_file(&verify_path))
            .await
            .map_err(|error| AppError::Internal(error.to_string()))??;
        if actual_hash != model.sha256 {
            let _ = tokio::fs::remove_file(&partial).await;
            return Err(AppError::Validation(
                "The model checksum did not match. The corrupted download was removed.".into(),
            ));
        }
        if final_path.exists() {
            tokio::fs::remove_file(&final_path).await?;
        }
        tokio::fs::rename(&partial, &final_path).await?;
        self.database.register_catalog_model(
            &model.id,
            &model.name,
            &final_path,
            &model.family,
            &model.parameters,
            &model.quantization,
            model.download_size_bytes,
            &model.sha256,
            &model.capabilities,
            model.context_window,
            &model.license,
            &model.source_url,
        )?;
        if model.capabilities.iter().any(|cap| cap == "chat")
            && self.database.active_model_id()?.is_none()
        {
            self.database.set_active_model(&model.id)?;
        }
        app.emit(
            "model://progress",
            DownloadEvent {
                model_id: model.id.clone(),
                state: "installed".into(),
                downloaded_bytes: downloaded,
                total_bytes: model.download_size_bytes,
                error: None,
            },
        )
        .map_err(|error| AppError::Internal(error.to_string()))?;
        Ok(())
    }
}

fn hash_file(path: &Path) -> AppResult<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hash_matches_known_value() {
        let temp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(temp.path(), b"arthai").unwrap();
        assert_eq!(
            hash_file(temp.path()).unwrap(),
            "0425f45f1fdc2661ce3bbe265835f1b93890041053b18475371b4f7a5920fcdf"
        );
    }
}
