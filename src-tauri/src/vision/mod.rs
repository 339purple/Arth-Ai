pub mod attachments;
pub mod commands;
pub mod pipeline;
mod router;
pub use router::{route, VisionRoute};
pub const MODEL_ID: &str = "qwen3-vl-2b-q8";
pub const PROJECTOR_ID: &str = "qwen3-vl-2b-projector-q8";

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Clone)]
pub struct VisionService {
    resource_dir: PathBuf,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisionStatus {
    pub ocr_runtime_available: bool,
    pub ocr_models_available: bool,
    pub general_vision_available: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrResult {
    pub width: u32,
    pub height: u32,
    pub lines: Vec<OcrLine>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct OcrLine {
    pub text: String,
    pub confidence: f32,
    pub polygon: Vec<[f32; 2]>,
}

impl VisionService {
    pub fn new(resource_dir: PathBuf) -> Self {
        Self { resource_dir }
    }
    fn worker(&self) -> PathBuf {
        self.resource_dir
            .join("resources/vision")
            .join(if cfg!(windows) {
                "arthai-vision-worker.exe"
            } else {
                "arthai-vision-worker"
            })
    }
    pub fn status(&self) -> VisionStatus {
        let root = self.resource_dir.join("resources/vision/models");
        VisionStatus {
            ocr_runtime_available: self.worker().is_file(),
            ocr_models_available: ["det", "rec"].iter().all(|folder| {
                ["inference.yml", "inference.json", "inference.pdiparams"]
                    .iter()
                    .all(|file| root.join(folder).join(file).is_file())
            }),
            general_vision_available: false,
        }
    }
    /// Fixed bundled executable, local model directories, no shell or user code.
    pub async fn extract_text(&self, image: &Path) -> AppResult<OcrResult> {
        let status = self.status();
        if !status.ocr_runtime_available || !status.ocr_models_available {
            return Err(AppError::Validation("The bundled OpenCV/PaddleOCR runtime and OCR models are not installed in this build.".into()));
        }
        let bytes = self.request(image, "ocr").await?;
        let parsed: OcrResult = serde_json::from_slice(&bytes)
            .map_err(|_| AppError::Inference("Invalid response from the OCR engine".into()))?;
        if parsed.width == 0
            || parsed.height == 0
            || parsed.width > 8192
            || parsed.height > 8192
            || u64::from(parsed.width) * u64::from(parsed.height) > 25_000_000
            || parsed.lines.len() > 2000
            || parsed.lines.iter().any(|line| {
                line.text.len() > 4096
                    || !line.confidence.is_finite()
                    || !(0.0..=1.0).contains(&line.confidence)
                    || line.polygon.len() > 16
                    || line.polygon.iter().flatten().any(|n| !n.is_finite())
            })
        {
            return Err(AppError::Inference("Invalid OCR result values".into()));
        }
        Ok(parsed)
    }

    pub async fn prepare_image(&self, image: &Path) -> AppResult<String> {
        let bytes = self.request(image, "prepare").await?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)
            .map_err(|_| AppError::Inference("Invalid image preprocessing response".into()))?;
        value
            .get("dataUrl")
            .and_then(|v| v.as_str())
            .filter(|v| v.starts_with("data:image/jpeg;base64,") && v.len() <= 2 * 1024 * 1024)
            .map(str::to_owned)
            .ok_or_else(|| AppError::Inference("Invalid prepared image".into()))
    }

    async fn request(&self, image: &Path, operation: &str) -> AppResult<Vec<u8>> {
        if !self.worker().is_file() {
            return Err(AppError::Validation(
                "The bundled image-processing runtime is missing".into(),
            ));
        }
        validate_image(image)?;
        let mut command = tokio::process::Command::new(self.worker());
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.as_std_mut().creation_flags(0x08000000);
        }
        let mut child = command.spawn()?;
        let request = serde_json::json!({"version":1,"operation":operation,"imagePath":image,"modelRoot":self.resource_dir.join("resources/vision/models")});
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| AppError::Internal("OCR input unavailable".into()))?;
        stdin.write_all(request.to_string().as_bytes()).await?;
        drop(stdin);
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| AppError::Internal("OCR output unavailable".into()))?;
        let mut limited = stdout.take(2 * 1024 * 1024 + 1);
        let mut bytes = Vec::new();
        let result = tokio::time::timeout(Duration::from_secs(120), async {
            limited.read_to_end(&mut bytes).await?;
            if bytes.len() > 2 * 1024 * 1024 {
                return Err(AppError::Inference(
                    "OCR result exceeded the size limit".into(),
                ));
            }
            if !child.wait().await?.success() {
                return Err(AppError::Inference(
                    "Local OCR could not read this image. Check the bundled OCR components.".into(),
                ));
            }
            Ok(bytes)
        })
        .await;
        match result {
            Ok(result) => result,
            Err(_) => {
                let _ = child.kill().await;
                Err(AppError::Inference(
                    "Local OCR timed out; try a smaller image".into(),
                ))
            }
        }
    }
}

pub fn validate_image(path: &Path) -> AppResult<()> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > 20 * 1024 * 1024 || metadata.len() < 12 {
        return Err(AppError::Validation(
            "Choose a PNG or JPEG image under 20 MB".into(),
        ));
    }
    let mut header = [0_u8; 12];
    file.read_exact(&mut header)?;
    if !header.starts_with(b"\x89PNG\r\n\x1a\n") && !header.starts_with(&[0xff, 0xd8, 0xff]) {
        return Err(AppError::Validation(
            "Only PNG and JPEG image contents are accepted".into(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires a packaged OCR runtime/models and the synthetic ATLAS image"]
    async fn bundled_ocr_reads_synthetic_image_through_native_adapter() {
        let root = std::env::var("ARTHAI_TEST_RESOURCE_ROOT").expect("runtime root");
        let image = std::env::var("ARTHAI_TEST_OCR_IMAGE").expect("synthetic image fixture");
        let service = VisionService::new(root.into());
        assert!(service.status().ocr_runtime_available);
        assert!(service.status().ocr_models_available);
        assert!(!service.status().general_vision_available);
        let result = service.extract_text(Path::new(&image)).await.unwrap();
        assert_eq!((result.width, result.height), (900, 240));
        let text = result
            .lines
            .iter()
            .map(|line| line.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
            .to_uppercase();
        assert!(text.contains("ATLAS") && text.contains("2048"));
        let prepared = service.prepare_image(Path::new(&image)).await.unwrap();
        assert!(prepared.starts_with("data:image/jpeg;base64,"));
        assert!(prepared.len() < 2 * 1024 * 1024);
    }
    #[test]
    fn rejects_renamed_non_image_and_oversized_files() {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), b"not an image at all").unwrap();
        assert!(validate_image(file.path()).is_err());
        file.as_file().set_len(21 * 1024 * 1024).unwrap();
        assert!(validate_image(file.path()).is_err());
    }
    #[tokio::test]
    async fn missing_runtime_is_explicit_not_fabricated_analysis() {
        let dir = tempfile::tempdir().unwrap();
        let service = VisionService::new(dir.path().into());
        assert!(!service.status().ocr_runtime_available);
        assert!(service
            .extract_text(&dir.path().join("image.png"))
            .await
            .unwrap_err()
            .to_string()
            .contains("not installed"));
    }
}
