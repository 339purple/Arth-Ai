use crate::hardware::GpuInfo;

pub fn detect_gpu() -> Option<GpuInfo> {
    for index in 0..16 {
        let root = std::path::PathBuf::from(format!("/sys/class/drm/card{index}/device"));
        let Ok(vendor_code) = std::fs::read_to_string(root.join("vendor")) else {
            continue;
        };
        let vendor = match vendor_code.trim() {
            "0x10de" => "NVIDIA",
            "0x1002" | "0x1022" => "AMD",
            "0x8086" => "Intel",
            _ => "Other",
        };
        let vram_bytes = std::fs::read_to_string(root.join("mem_info_vram_total"))
            .ok()
            .and_then(|value| value.trim().parse().ok());
        return Some(GpuInfo {
            name: format!("{vendor} graphics"),
            vendor: vendor.into(),
            vram_bytes,
        });
    }
    None
}

pub fn recommended_backend(vendor: Option<&str>) -> (String, bool) {
    match vendor {
        Some("NVIDIA") => ("CUDA".into(), true),
        Some("AMD" | "Intel") => ("Vulkan".into(), true),
        _ => ("CPU".into(), false),
    }
}
