mod ai;
mod documents;
mod error;
mod hardware;
mod inference;
mod licensing;
mod memory;
mod models;
mod platform;
mod storage;
mod updates;
mod vision;
mod web;

use error::{AppError, AppResult};
use futures_util::StreamExt;
use hardware::HardwareProfile;
use inference::LlamaCppService;
use models::{CatalogView, DownloadEvent, ModelService};
use serde::Serialize;
use std::{io::Read, path::PathBuf, sync::Arc};
use storage::{AppSettings, Conversation, Database, Message, ModelSummary};
use tauri::{Emitter, Manager, State};
use uuid::Uuid;

struct AppState {
    database: Database,
    inference: LlamaCppService,
    embeddings: LlamaCppService,
    models: ModelService,
    data_dir: PathBuf,
    models_dir: PathBuf,
    hardware: hardware::HardwareService,
    memory: memory::MemoryService,
    documents: documents::DocumentService,
    work_gate: Arc<tokio::sync::Mutex<()>>,
    vision: vision::VisionService,
    attachments: vision::attachments::AttachmentService,
    web: web::WebResearchService,
    entitlements: Arc<std::sync::Mutex<licensing::EntitlementService>>,
}

impl AppState {
    async fn runtime_hardware(&self) -> AppResult<HardwareProfile> {
        let mut profile = self.hardware.profile(self.models_dir.clone()).await?;
        let runtime = self.inference.status().await;
        profile.accelerated = runtime.available_backends.iter().any(|name| name != "CPU");
        profile.backend = runtime
            .available_backends
            .first()
            .cloned()
            .unwrap_or_else(|| "CPU".into());
        Ok(profile)
    }
    fn visual_pipeline(&self) -> vision::pipeline::VisualPipeline {
        vision::pipeline::VisualPipeline {
            database: self.database.clone(),
            attachments: self.attachments.clone(),
            processor: self.vision.clone(),
            engine: self.inference.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GenerationEvent {
    request_id: String,
    conversation_id: String,
    message_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reasoning_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[tauri::command]
fn list_conversations(state: State<'_, AppState>) -> AppResult<Vec<Conversation>> {
    state.database.list_conversations()
}

#[tauri::command]
fn create_conversation(temporary: bool, state: State<'_, AppState>) -> AppResult<Conversation> {
    state.database.create_conversation(temporary)
}

#[tauri::command]
fn rename_conversation(id: String, title: String, state: State<'_, AppState>) -> AppResult<()> {
    state.database.rename_conversation(&id, &title)
}

#[tauri::command]
fn delete_conversation(id: String, state: State<'_, AppState>) -> AppResult<()> {
    let _guard = state.work_gate.try_lock().map_err(|_| {
        AppError::Validation("Stop the current AI operation before deleting conversations".into())
    })?;
    state.attachments.delete_conversation(&id)
}

#[tauri::command]
fn list_messages(conversation_id: String, state: State<'_, AppState>) -> AppResult<Vec<Message>> {
    state.database.list_messages(&conversation_id)
}

#[tauri::command]
fn list_installed_models(state: State<'_, AppState>) -> AppResult<Vec<ModelSummary>> {
    state.database.list_models()
}

#[tauri::command]
async fn detect_hardware(state: State<'_, AppState>) -> AppResult<HardwareProfile> {
    state.runtime_hardware().await
}

#[tauri::command]
async fn inference_status(state: State<'_, AppState>) -> AppResult<inference::InferenceStatus> {
    Ok(state.inference.status().await)
}

#[tauri::command]
async fn run_hardware_benchmark(
    state: State<'_, AppState>,
) -> AppResult<hardware::benchmark::BenchmarkResult> {
    let profile = state.runtime_hardware().await?;
    let vram_gb = profile
        .gpu
        .as_ref()
        .and_then(|g| g.vram_bytes)
        .map(|v| v as f32 / (1024.0 * 1024.0 * 1024.0));
    tokio::task::spawn_blocking(move || {
        hardware::benchmark::run(
            &profile.cpu,
            profile.logical_cores,
            profile.accelerated,
            vram_gb,
        )
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))
}

#[tauri::command]
async fn export_diagnostic_bundle(
    state: State<'_, AppState>,
) -> AppResult<hardware::diagnostics::DiagnosticReport> {
    let mut profile = state.runtime_hardware().await?;
    profile.backend = state.inference.status().await.backend;
    let attachments_dir = state.data_dir.join("attachments");
    let db_path = state.data_dir.join("arthai.db");
    let database = state.database.clone();
    let models_dir = state.models_dir.clone();
    tokio::task::spawn_blocking(move || {
        hardware::diagnostics::generate_report(
            &database,
            &models_dir,
            &attachments_dir,
            &db_path,
            profile,
        )
    })
    .await
    .map_err(|error| AppError::Internal(error.to_string()))?
}

#[tauri::command]
async fn list_model_catalog(state: State<'_, AppState>) -> AppResult<Vec<CatalogView>> {
    let profile = state.runtime_hardware().await?;
    state.models.list_catalog(&profile)
}

#[tauri::command]
async fn install_catalog_model(
    model_id: String,
    allow_incompatible: bool,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> AppResult<DownloadEvent> {
    let profile = state.runtime_hardware().await?;
    state
        .models
        .start_download(app, &model_id, &profile, allow_incompatible)
        .await
}

#[tauri::command]
async fn pause_model_download(model_id: String, state: State<'_, AppState>) -> AppResult<()> {
    state.models.pause(&model_id).await
}

#[tauri::command]
async fn remove_model(model_id: String, state: State<'_, AppState>) -> AppResult<()> {
    let _guard = state.work_gate.try_lock().map_err(|_| {
        AppError::Validation("Stop the current AI operation before removing a model".into())
    })?;
    state.inference.unload().await;
    state.embeddings.unload().await;
    state.models.remove(&model_id).await
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    state.database.settings()
}

#[tauri::command]
fn set_active_model(model_id: String, state: State<'_, AppState>) -> AppResult<()> {
    state.database.set_active_model(&model_id)
}

#[tauri::command]
fn save_settings(
    theme: Option<String>,
    temperature: Option<f32>,
    max_tokens: Option<u32>,
    context_size: Option<u32>,
    system_prompt: Option<String>,
    state: State<'_, AppState>,
) -> AppResult<()> {
    if let Some(v) = &theme {
        if !["dark", "light", "system"].contains(&v.as_str()) {
            return Err(AppError::Validation("Invalid theme value".into()));
        }
        state.database.set_settings("theme", v)?;
    }
    if let Some(v) = temperature {
        if !(0.0..=2.0).contains(&v) {
            return Err(AppError::Validation("Temperature must be 0.0–2.0".into()));
        }
        state.database.set_settings("temperature", &v.to_string())?;
    }
    if let Some(v) = max_tokens {
        if !(1..=8192).contains(&v) {
            return Err(AppError::Validation("Max tokens must be 1–8192".into()));
        }
        state.database.set_settings("max_tokens", &v.to_string())?;
    }
    if let Some(v) = context_size {
        if !(512..=131072).contains(&v) {
            return Err(AppError::Validation(
                "Context size must be 512–131072".into(),
            ));
        }
        state
            .database
            .set_settings("context_size", &v.to_string())?;
    }
    if let Some(v) = &system_prompt {
        if v.len() > 4096 {
            return Err(AppError::Validation(
                "System prompt must be ≤4096 characters".into(),
            ));
        }
        state.database.set_settings("system_prompt", v)?;
    }
    Ok(())
}

#[tauri::command]
fn register_local_model(path: String, state: State<'_, AppState>) -> AppResult<ModelSummary> {
    let candidate = PathBuf::from(&path);
    if candidate
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| !value.eq_ignore_ascii_case("gguf"))
        .unwrap_or(true)
    {
        return Err(AppError::Validation(
            "Only GGUF model files are supported".into(),
        ));
    }
    let canonical = candidate.canonicalize()?;
    if !canonical.is_file() {
        return Err(AppError::Validation(
            "The selected model is not a regular file".into(),
        ));
    }
    let metadata = canonical.metadata()?;
    if metadata.len() < 16 {
        return Err(AppError::Validation(
            "This file is too small to be a valid GGUF model".into(),
        ));
    }
    let mut file = std::fs::File::open(&canonical)?;
    let mut magic = [0_u8; 4];
    file.read_exact(&mut magic)?;
    if &magic != b"GGUF" {
        return Err(AppError::Validation(
            "The selected file does not contain a valid GGUF header".into(),
        ));
    }
    state.database.register_model(&canonical, metadata.len())
}

#[tauri::command]
async fn cancel_generation(request_id: String, state: State<'_, AppState>) -> AppResult<()> {
    state.inference.cancel(&request_id).await;
    Ok(())
}

#[tauri::command]
async fn generate_message(
    conversation_id: String,
    content: String,
    image_id: Option<String>,
    use_web: Option<bool>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> AppResult<GenerationEvent> {
    let guard = state
        .work_gate
        .clone()
        .try_lock_owned()
        .map_err(|_| AppError::Validation("An AI operation is already running".into()))?;
    let clean = content.trim();
    if clean.is_empty() {
        return Err(AppError::Validation("Message cannot be empty".into()));
    }
    if clean.chars().count() > 100_000 {
        return Err(AppError::Validation("Message is too large".into()));
    }
    let settings = state.database.settings()?;
    let model_id = settings
        .active_model_id
        .clone()
        .ok_or_else(|| AppError::Validation("Choose a local model before chatting".into()))?;
    let model_path = state.database.model_path(&model_id)?;
    if state
        .documents
        .list(&conversation_id)?
        .iter()
        .any(|d| d.enabled && (d.status != "ready" || d.indexed != d.chunks))
    {
        return Err(AppError::Validation(
            "Index all included documents, or uncheck them, before asking a question".into(),
        ));
    }
    if let Some(id) = &image_id {
        state.attachments.image_path(&conversation_id, id)?;
        if clean.len() > 2048 {
            return Err(AppError::Validation(
                "Shorten the image question to 2048 UTF-8 bytes".into(),
            ));
        }
    }
    // Check web research entitlement when requested.
    let web_enabled = use_web.unwrap_or(false) && {
        let web_settings = state.database.web_settings()?;
        web_settings.enabled
    };
    state.database.add_message_with_image(
        &conversation_id,
        "user",
        clean,
        "complete",
        image_id.as_deref(),
    )?;
    let visual = image_id.map(|id| (state.visual_pipeline(), id));
    let assistant = state
        .database
        .add_message(&conversation_id, "assistant", "", "streaming")?;
    let request_id = Uuid::new_v4().to_string();
    let event = GenerationEvent {
        request_id: request_id.clone(),
        conversation_id: conversation_id.clone(),
        message_id: assistant.id.clone(),
        token: None,
        reasoning_token: None,
        error: None,
    };
    let database = state.database.clone();
    let inference = state.inference.clone();
    let memory = state.memory.clone();
    let documents = state.documents.clone();
    let web = state.web.clone();
    let event_for_task = event.clone();
    inference.reserve(&request_id).await;
    tauri::async_runtime::spawn(async move {
        let _guard = guard;
        let result = stream_generation(
            &app,
            &database,
            &inference,
            &memory,
            &documents,
            &event_for_task,
            &model_path,
            &settings,
            visual,
            if web_enabled { Some(&web) } else { None },
        )
        .await;
        if let Err(error) = result {
            let _ = database.delete_message(&event_for_task.message_id);
            let mut failed = event_for_task.clone();
            failed.error = Some(error.to_string());
            let _ = app.emit("generation://error", failed);
        }
        inference.complete(&event_for_task.request_id).await;
    });
    Ok(event)
}

#[allow(clippy::too_many_arguments)]
async fn stream_generation(
    app: &tauri::AppHandle,
    database: &Database,
    inference: &LlamaCppService,
    memory: &memory::MemoryService,
    documents: &documents::DocumentService,
    event: &GenerationEvent,
    model_path: &str,
    settings: &AppSettings,
    visual: Option<(vision::pipeline::VisualPipeline, String)>,
    web: Option<&web::WebResearchService>,
) -> AppResult<()> {
    let budget = settings
        .context_size
        .saturating_sub(settings.max_tokens + 256) as usize;
    let query = database
        .list_messages(&event.conversation_id)?
        .into_iter()
        .rev()
        .find(|m| m.role == "user")
        .map(|m| m.content)
        .unwrap_or_default();
    let cancellation = inference.reserve(&event.request_id).await;
    let retrieved = tokio::select! {
        result = memory.prepare_context(&event.conversation_id, &query) => result,
        _ = cancellation.cancelled() => return Err(AppError::Inference("Generation stopped".into())),
    };
    let memories = match retrieved {
        Ok(items) => items,
        Err(_) => {
            let mut warning = event.clone();
            warning.error = Some("Memory retrieval is unavailable. This answer uses only this conversation; check Memory settings.".into());
            let _ = app.emit("generation://warning", warning);
            vec![]
        }
    };
    let mut system = ai::context::with_memories(&settings.system_prompt, &memories, budget / 4);
    if let Some((pipeline, image_id)) = visual {
        let result = tokio::select! {
            result = pipeline.analyze(&event.conversation_id, &image_id, &query) => result,
            _ = cancellation.cancelled() => return Err(AppError::Inference("Generation stopped".into())),
        }?;
        system = vision::pipeline::append_evidence(
            &system,
            &result,
            budget.saturating_sub(system.len() + query.len() + 64),
        )?;
    }
    // Web research context injection.
    if let Some(web_service) = web {
        let web_budget = (budget / 3).min(16_384);
        match tokio::select! {
            result = web_service.research(&query, 4) => result,
            _ = cancellation.cancelled() => return Err(AppError::Inference("Generation stopped".into())),
        } {
            Ok((pages, _results)) => {
                let (web_block, web_sources) = web::build_web_context(&pages, web_budget);
                if !web_block.is_empty() {
                    system.push_str("\n\n");
                    system.push_str(&web_block);
                    // Save web sources to DB for citation display.
                    let _ = database.save_web_sources(&event.conversation_id, &pages);
                    tracing::info!(
                        "web research: injected {} sources ({} chars)",
                        web_sources.len(),
                        web_block.len()
                    );
                }
            }
            Err(error) => {
                tracing::warn!("web research failed, continuing without web context: {error}");
                let mut warning = event.clone();
                warning.error = Some(format!("Web research unavailable: {error}"));
                let _ = app.emit("generation://warning", warning);
            }
        }
    }
    let sources = tokio::select! {
        result=documents.retrieve(&event.conversation_id,&query)=>result?,
        _=cancellation.cancelled()=>return Err(AppError::Inference("Generation stopped".into())),
    };
    let selected = documents
        .list(&event.conversation_id)?
        .iter()
        .any(|d| d.enabled);
    let (system, sources) = documents::service::append_context(
        &system,
        sources,
        budget.saturating_sub(system.len() + query.len() + 128),
        selected,
    )?;
    documents::service::save_citations(database, &event.message_id, &sources)?;
    let context = ai::context::build(database, &event.conversation_id, &system, budget)?;
    let (response, cancellation) = inference
        .begin(&event.request_id, model_path, context, settings)
        .await?;
    let mut stream = response.bytes_stream();
    let mut pending = Vec::<u8>::new();
    let mut complete = String::new();
    let mut reasoning = String::new();
    let mut thinking_parser = inference::reasoning::ThinkingParser::default();
    loop {
        tokio::select! {
            _ = cancellation.cancelled() => break,
            chunk = stream.next() => match chunk {
                Some(Ok(bytes)) => {
                    pending.extend_from_slice(&bytes);
                    while let Some(newline) = pending.iter().position(|byte| *byte == b'\n') {
                        let line = String::from_utf8_lossy(&pending[..newline]).trim().to_string();
                        pending.drain(..=newline);
                        let Some(data) = line.strip_prefix("data: ") else { continue; };
                        if data == "[DONE]" { continue; }
                        if let Ok(value) = serde_json::from_str::<serde_json::Value>(data) {
                            if let Some(token) = value.pointer("/choices/0/delta/reasoning_content")
                                .or_else(|| value.pointer("/choices/0/delta/reasoning"))
                                .and_then(|value| value.as_str()) {
                                if !token.is_empty() {
                                    reasoning.push_str(token);
                                    let mut update = event.clone(); update.reasoning_token = Some(token.into());
                                    app.emit("generation://token", update).map_err(|error| AppError::Internal(error.to_string()))?;
                                }
                            }
                            if let Some(token) = value.pointer("/choices/0/delta/content").and_then(|value| value.as_str()) {
                                for piece in thinking_parser.push(token) {
                                    emit_generation_piece(app, event, piece, &mut complete, &mut reasoning)?;
                                }
                            }
                        }
                    }
                }
                Some(Err(error)) => return Err(error.into()),
                None => break,
            }
        }
    }
    for piece in thinking_parser.finish() {
        emit_generation_piece(app, event, piece, &mut complete, &mut reasoning)?;
    }
    database.finish_message(&event.message_id, &complete, &reasoning)?;
    app.emit("generation://done", event.clone())
        .map_err(|error| AppError::Internal(error.to_string()))?;
    Ok(())
}

fn emit_generation_piece(
    app: &tauri::AppHandle,
    event: &GenerationEvent,
    piece: inference::reasoning::Piece,
    answer: &mut String,
    reasoning: &mut String,
) -> AppResult<()> {
    if piece.text.is_empty() { return Ok(()); }
    let mut update = event.clone();
    if piece.reasoning {
        reasoning.push_str(&piece.text);
        update.reasoning_token = Some(piece.text);
    } else {
        answer.push_str(&piece.text);
        update.token = Some(piece.text);
    }
    app.emit("generation://token", update)
        .map_err(|error| AppError::Internal(error.to_string()))
}

pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter("arthai=info,warn")
        .try_init();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(Box::<dyn std::error::Error>::from)?;
            let resource_dir = app
                .path()
                .resource_dir()
                .map_err(Box::<dyn std::error::Error>::from)?;
            let database = Database::open(&data_dir.join("arthai.db"))?;
            let models_dir = data_dir.join("models");
            let models = ModelService::new(database.clone(), models_dir.clone());
            let vision = vision::VisionService::new(resource_dir.clone());
            let attachments = vision::attachments::AttachmentService::new(
                database.clone(),
                data_dir.join("attachments"),
            );
            let inference = LlamaCppService::new(resource_dir.clone());
            // Small CPU embedding runtime stays warm without evicting the GPU chat model.
            let embeddings = LlamaCppService::cpu_only(resource_dir);
            let memory = memory::MemoryService {
                database: database.clone(),
                engine: embeddings.clone(),
            };
            // A crash can interrupt indexing; individual completed vectors remain resumable.
            database.connection()?.execute(
                "UPDATE documents SET status='pending' WHERE status='indexing'",
                [],
            )?;
            let documents = documents::DocumentService {
                database: database.clone(),
                engine: embeddings.clone(),
            };
            let web = web::WebResearchService::new();
            let entitlements =
                Arc::new(std::sync::Mutex::new(licensing::EntitlementService::new()));
            app.manage(AppState {
                hardware: hardware::HardwareService::default(),
                database,
                inference,
                embeddings,
                models,
                data_dir,
                models_dir,
                memory,
                documents,
                vision,
                attachments,
                work_gate: Arc::new(tokio::sync::Mutex::new(())),
                web,
                entitlements,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            documents::preview_text_document,
            documents::commands::list_documents,
            documents::commands::import_document,
            documents::commands::document_source,
            documents::commands::remove_document,
            documents::commands::enable_document,
            documents::commands::index_document,
            documents::commands::pause_document,
            list_conversations,
            vision::commands::vision_status,
            vision::commands::import_image,
            vision::commands::list_images,
            vision::commands::remove_image,
            vision::commands::vision_route,
            vision::commands::extract_image_text,
            create_conversation,
            rename_conversation,
            delete_conversation,
            list_messages,
            list_installed_models,
            detect_hardware,
            inference_status,
            run_hardware_benchmark,
            export_diagnostic_bundle,
            list_model_catalog,
            install_catalog_model,
            pause_model_download,
            remove_model,
            register_local_model,
            set_active_model,
            get_settings,
            save_settings,
            generate_message,
            cancel_generation,
            memory::commands::list_memories,
            memory::commands::memory_status,
            memory::commands::set_memory_settings,
            memory::commands::add_memory,
            memory::commands::update_memory,
            memory::commands::delete_memory,
            memory::commands::clear_memories,
            memory::commands::set_conversation_memory,
            memory::commands::index_memories,
            web::commands::web_search,
            web::commands::web_read_page,
            web::commands::web_research,
            web::commands::get_web_settings,
            web::commands::set_web_settings,
            web::commands::web_status,
            licensing::commands::check_feature,
            licensing::commands::get_entitlements,
            licensing::commands::load_license_file,
            updates::check_app_update,
            updates::install_app_update
        ])
        .run(tauri::generate_context!())
        .expect("failed to run Arthai");
}
