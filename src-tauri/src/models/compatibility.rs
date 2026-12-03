use super::CatalogModel;
use crate::hardware::HardwareProfile;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Compatibility {
    pub level: String,
    pub compatible: bool,
    pub reason: String,
}

pub fn assess(model: &CatalogModel, hardware: &HardwareProfile) -> Compatibility {
    const GIB: f32 = 1_073_741_824.0;
    let ram = hardware.total_ram_bytes as f32 / GIB;
    let disk_needed = model.download_size_bytes.saturating_add(536_870_912);
    if hardware.available_disk_bytes > 0 && hardware.available_disk_bytes < disk_needed {
        return Compatibility {
            level: "Not recommended".into(),
            compatible: false,
            reason: "Not enough free disk space".into(),
        };
    }
    if ram + 0.1 < model.minimum_ram_gb {
        return Compatibility {
            level: "Not recommended".into(),
            compatible: false,
            reason: format!("Needs at least {:.0} GB RAM", model.minimum_ram_gb),
        };
    }
    let vram = hardware
        .gpu
        .as_ref()
        .and_then(|gpu| gpu.vram_bytes)
        .map(|bytes| bytes as f32 / GIB);
    if hardware.accelerated
        && (hardware.unified_memory || vram.is_some_and(|value| value >= model.recommended_vram_gb))
    {
        return Compatibility {
            level: "Excellent".into(),
            compatible: true,
            reason: format!(
                "{} device available; offload depends on free GPU memory",
                hardware.backend
            ),
        };
    }
    if ram >= model.minimum_ram_gb * 1.5 {
        Compatibility {
            level: "Recommended".into(),
            compatible: true,
            reason: if hardware.accelerated {
                format!(
                    "{} device available; checked when loading",
                    hardware.backend
                )
            } else {
                "Runs locally on the processor".into()
            },
        }
    } else {
        Compatibility {
            level: "Usable".into(),
            compatible: true,
            reason: "Fits, but other apps may affect speed".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::{GpuInfo, HardwareProfile};
    fn hardware(ram_gb: u64, disk_gb: u64, vram_gb: Option<u64>) -> HardwareProfile {
        HardwareProfile {
            os: "test".into(),
            architecture: "x86_64".into(),
            cpu: "test".into(),
            logical_cores: 8,
            physical_cores: Some(4),
            total_ram_bytes: ram_gb * 1_073_741_824,
            available_ram_bytes: ram_gb * 800_000_000,
            gpu: vram_gb.map(|value| GpuInfo {
                name: "GPU".into(),
                vendor: "NVIDIA".into(),
                vram_bytes: Some(value * 1_073_741_824),
            }),
            available_disk_bytes: disk_gb * 1_073_741_824,
            backend: if vram_gb.is_some() {
                "CUDA".into()
            } else {
                "CPU".into()
            },
            accelerated: vram_gb.is_some(),
            unified_memory: false,
        }
    }
    #[test]
    fn rejects_insufficient_ram() {
        let model = super::super::catalog()
            .into_iter()
            .find(|m| m.id == "qwen3-8b-q4")
            .unwrap();
        assert!(!assess(&model, &hardware(8, 100, None)).compatible);
    }
    #[test]
    fn marks_gpu_fit_excellent() {
        let model = super::super::catalog()
            .into_iter()
            .find(|m| m.id == "qwen3-4b-q4")
            .unwrap();
        assert_eq!(
            assess(&model, &hardware(16, 100, Some(8))).level,
            "Excellent"
        );
    }
    #[test]
    fn rejects_insufficient_disk() {
        let model = super::super::catalog()
            .into_iter()
            .find(|m| m.id == "qwen3-8b-q4")
            .unwrap();
        assert_eq!(
            assess(&model, &hardware(32, 2, Some(8))).reason,
            "Not enough free disk space"
        );
    }
}
