//! Tauri commands for the entitlement / offline license system (Phase 7).

use super::{EntitlementInfo, Feature};
use crate::{error::AppResult, AppState};
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureCheckResult {
    pub feature: String,
    pub allowed: bool,
}

#[tauri::command]
pub fn get_entitlements(state: State<'_, AppState>) -> EntitlementInfo {
    state.entitlements.lock().unwrap().license_info()
}

#[tauri::command]
pub fn check_feature(feature_id: String, state: State<'_, AppState>) -> AppResult<FeatureCheckResult> {
    let feature = parse_feature(&feature_id)?;
    let allowed = state.entitlements.lock().unwrap().check(feature);
    Ok(FeatureCheckResult {
        feature: feature_id,
        allowed,
    })
}

#[tauri::command]
pub fn load_license_file(json: String, state: State<'_, AppState>) -> AppResult<EntitlementInfo> {
    let payload = state.entitlements.lock().unwrap().load_license(&json)?;
    tracing::info!("License loaded: plan={:?} id={}", payload.plan, payload.license_id);
    Ok(state.entitlements.lock().unwrap().license_info())
}

fn parse_feature(id: &str) -> AppResult<Feature> {
    match id {
        "multiple_models" => Ok(Feature::MultipleModels),
        "advanced_settings" => Ok(Feature::AdvancedSettings),
        "web_research" => Ok(Feature::WebResearch),
        "expanded_catalog" => Ok(Feature::ExpandedCatalog),
        "pro_model_catalog" => Ok(Feature::ProModelCatalog),
        _ => Err(crate::error::AppError::Validation(format!(
            "Unknown feature: {id}"
        ))),
    }
}
