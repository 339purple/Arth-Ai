use crate::hardware::GpuInfo;

pub fn detect_gpu(total_memory: u64) -> Option<GpuInfo> {
    if cfg!(target_arch = "aarch64") {
        Some(GpuInfo {
            name: "Apple Silicon GPU".into(),
            vendor: "Apple".into(),
            vram_bytes: Some(total_memory),
        })
    } else {
        Some(GpuInfo {
            name: "Mac GPU".into(),
            vendor: "Other".into(),
            vram_bytes: None,
        })
    }
}

pub fn recommended_backend(_vendor: Option<&str>) -> (String, bool) {
    if cfg!(target_arch = "aarch64") {
        ("Metal".into(), true)
    } else {
        ("CPU".into(), false)
    }
}
