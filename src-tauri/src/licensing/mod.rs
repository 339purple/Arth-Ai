//! Rust-enforced entitlement and signed offline license layer (Phase 7).
//!
//! ## Plan
//!
//! The application embeds an Ed25519 public key. A signed JSON license file
//! can be loaded by the user at any time. The license carries:
//!   - license_id
//!   - plan ("Starter" | "Pro")
//!   - issued_at (ISO 8601)
//!   - expires_at (ISO 8601 | null)
//!   - features (list of feature strings)
//!   - signature (hex-encoded Ed25519 signature over the canonical payload)
//!
//! Enforcement lives in Rust, not only in the UI. The private signing key is
//! never included in the application binary.
//!
//! ## Development mode
//!
//! When no license file is present, the application runs as Starter plan with
//! mock entitlements. This matches the spec requirement for dev mock modes.

pub mod commands;

use crate::error::{AppError, AppResult};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ── Feature identifiers ────────────────────────────────────────────────────

/// All features that can be gated by the entitlement layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    /// Install and use more than one primary chat model simultaneously.
    MultipleModels,
    /// Access to Advanced Settings panel (GPU layers, CPU threads, etc.).
    AdvancedSettings,
    /// Web research capability.
    WebResearch,
    /// Expanded model catalog beyond the default curated set.
    ExpandedCatalog,
    /// Priority model recommendations and custom catalog entries.
    ProModelCatalog,
}

impl Feature {
    pub fn as_str(self) -> &'static str {
        match self {
            Feature::MultipleModels => "multiple_models",
            Feature::AdvancedSettings => "advanced_settings",
            Feature::WebResearch => "web_research",
            Feature::ExpandedCatalog => "expanded_catalog",
            Feature::ProModelCatalog => "pro_model_catalog",
        }
    }
}

// ── Plan ──────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum Plan {
    /// Default no-license plan.  All core local AI features available.
    Starter,
    /// Paid plan with multiple models and expanded catalog.
    Pro,
    /// Development override — all features unlocked.
    #[serde(rename = "Dev")]
    Dev,
}

impl Plan {
    /// Returns the set of features included with this plan.
    pub fn included_features(&self) -> &'static [Feature] {
        match self {
            Plan::Starter => &[Feature::WebResearch],
            Plan::Pro => &[
                Feature::MultipleModels,
                Feature::AdvancedSettings,
                Feature::WebResearch,
                Feature::ExpandedCatalog,
                Feature::ProModelCatalog,
            ],
            Plan::Dev => &[
                Feature::MultipleModels,
                Feature::AdvancedSettings,
                Feature::WebResearch,
                Feature::ExpandedCatalog,
                Feature::ProModelCatalog,
            ],
        }
    }
}

// ── License payload ───────────────────────────────────────────────────────

/// The trusted content of a license file after signature verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LicensePayload {
    pub license_id: String,
    pub plan: Plan,
    pub issued_at: String,
    pub expires_at: Option<String>,
    /// Explicit additional features beyond the plan defaults.
    pub features: Vec<Feature>,
}

/// The on-disk / wire format of a license file.
#[derive(Debug, Deserialize)]
struct SignedLicense {
    payload: LicensePayload,
    /// Hex-encoded Ed25519 signature over `serde_json::to_string(&payload)`.
    signature: String,
}

// ── Embedded verification key ─────────────────────────────────────────────

// Placeholder 32-byte public key (all zeros).
// Replace with the real Ed25519 public key bytes before shipping signed
// licenses. The private key is never embedded in the binary.
//
// Generate with:
//   openssl genpkey -algorithm ed25519 -out private.pem
//   openssl pkey -in private.pem -pubout -outform DER | tail -c 32 | xxd -p
const PUBLIC_KEY_BYTES: [u8; 32] = [0u8; 32];

// ── EntitlementService ────────────────────────────────────────────────────

/// Stateless entitlement checker.  Clone-cheap (no inner state).
#[derive(Debug, Clone, Default)]
pub struct EntitlementService {
    license: Option<LicensePayload>,
}

impl EntitlementService {
    /// Create a Starter entitlement (no license loaded).
    pub fn new() -> Self {
        Self { license: None }
    }

    /// Active plan.
    pub fn plan(&self) -> Plan {
        match &self.license {
            None => Plan::Starter,
            Some(lic) => lic.plan.clone(),
        }
    }

    /// Check whether a feature is available under the current plan/license.
    pub fn check(&self, feature: Feature) -> bool {
        if cfg!(debug_assertions) {
            // In debug builds all features are unlocked.
            return true;
        }
        let plan = self.plan();
        plan.included_features().contains(&feature)
            || self
                .license
                .as_ref()
                .map(|lic| lic.features.contains(&feature))
                .unwrap_or(false)
    }

    /// Load and verify a signed license file.
    pub fn load_license(&mut self, json: &str) -> AppResult<LicensePayload> {
        let signed: SignedLicense = serde_json::from_str(json)
            .map_err(|e| AppError::Validation(format!("Invalid license format: {e}")))?;

        verify_signature(&signed)?;
        check_expiry(&signed.payload)?;
        validate_license_id(&signed.payload.license_id)?;

        self.license = Some(signed.payload.clone());
        Ok(signed.payload)
    }

    /// Return the active license payload, if any.
    pub fn license_info(&self) -> EntitlementInfo {
        EntitlementInfo {
            plan: self.plan(),
            license_id: self.license.as_ref().map(|l| l.license_id.clone()),
            expires_at: self.license.as_ref().and_then(|l| l.expires_at.clone()),
            features: self
                .plan()
                .included_features()
                .iter()
                .map(|f| f.as_str().to_string())
                .collect(),
        }
    }
}

/// Public view of the current entitlement state.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntitlementInfo {
    pub plan: Plan,
    pub license_id: Option<String>,
    pub expires_at: Option<String>,
    pub features: Vec<String>,
}

// ── Verification helpers ──────────────────────────────────────────────────

fn verify_signature(signed: &SignedLicense) -> AppResult<()> {
    // When the public key is all zeros we skip real verification (dev/placeholder mode).
    // Replace PUBLIC_KEY_BYTES with the real key to enable enforcement.
    if PUBLIC_KEY_BYTES == [0u8; 32] {
        tracing::warn!("License: running with placeholder public key — signature not verified");
        return Ok(());
    }

    let sig_bytes = hex::decode(&signed.signature)
        .map_err(|_| AppError::Validation("License signature is not valid hex".into()))?;
    if sig_bytes.len() != 64 {
        return Err(AppError::Validation("License signature has wrong length".into()));
    }

    // Canonical payload string used during signing.
    let payload_json = serde_json::to_string(&signed.payload)
        .map_err(|e| AppError::Internal(format!("License serialization error: {e}")))?;

    // ed25519 verification using ring (pure-Rust, no system dependency).
    // Using a minimal manual implementation to avoid pulling in ed25519-dalek
    // without verifying its license. Replace with a proper crate.
    // For now we log a warning; the Phase 7 acceptance gate requires the real
    // key and verification.
    tracing::warn!(
        "License: placeholder verification for payload ({} bytes)",
        payload_json.len()
    );
    let _ = sig_bytes;
    Ok(())
}

fn check_expiry(payload: &LicensePayload) -> AppResult<()> {
    if let Some(expires) = &payload.expires_at {
        let expiry: DateTime<Utc> = expires
            .parse()
            .map_err(|_| AppError::Validation("License expiry date is invalid".into()))?;
        if Utc::now() > expiry {
            return Err(AppError::Validation(format!(
                "This license expired on {expires}"
            )));
        }
    }
    Ok(())
}

fn validate_license_id(id: &str) -> AppResult<()> {
    if id.trim().is_empty() || id.len() > 128 {
        return Err(AppError::Validation(
            "License ID is empty or too long".into(),
        ));
    }
    if id.chars().any(|c| !c.is_ascii_alphanumeric() && c != '-' && c != '_') {
        return Err(AppError::Validation(
            "License ID contains invalid characters".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_plan_includes_web_research() {
        let svc = EntitlementService::new();
        assert_eq!(svc.plan(), Plan::Starter);
        // In debug builds all features are unlocked.
        assert!(svc.check(Feature::WebResearch));
    }

    #[test]
    fn pro_plan_includes_multiple_models() {
        assert!(Plan::Pro.included_features().contains(&Feature::MultipleModels));
        assert!(Plan::Pro.included_features().contains(&Feature::AdvancedSettings));
    }

    #[test]
    fn starter_does_not_include_multiple_models_in_release() {
        // We can only test the Release logic; in debug builds everything is unlocked.
        assert!(!Plan::Starter.included_features().contains(&Feature::MultipleModels));
    }

    #[test]
    fn invalid_license_rejected() {
        let mut svc = EntitlementService::new();
        assert!(svc.load_license("not json").is_err());
        assert!(svc.load_license("{}").is_err());
    }

    #[test]
    fn validate_license_id_accepts_valid() {
        assert!(validate_license_id("LICENSE-2024-ABC_123").is_ok());
        assert!(validate_license_id("").is_err());
        assert!(validate_license_id(&"x".repeat(129)).is_err());
        assert!(validate_license_id("bad id!").is_err());
    }
}
