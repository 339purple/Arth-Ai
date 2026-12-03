use crate::hardware::GpuInfo;
use serde::Deserialize;

#[derive(Deserialize, Debug)]
struct VideoController {
    #[serde(rename = "Name")]
    name: Option<String>,
    #[serde(rename = "AdapterRAM")]
    adapter_ram: Option<u64>,
}

pub fn detect_gpu() -> Option<GpuInfo> {
    std::thread::spawn(|| {
        let com = wmi::COMLibrary::new().ok()?;
        let connection = wmi::WMIConnection::new(com).ok()?;
        let controllers: Vec<VideoController> = connection
            .raw_query("SELECT Name, AdapterRAM FROM Win32_VideoController")
            .ok()?;
        controllers
            .into_iter()
            .filter_map(|controller| {
                let name = controller.name?;
                let lower = name.to_lowercase();
                let vendor = if lower.contains("nvidia") {
                    "NVIDIA"
                } else if lower.contains("amd") || lower.contains("radeon") {
                    "AMD"
                } else if lower.contains("intel") {
                    "Intel"
                } else {
                    "Other"
                };
                Some(GpuInfo {
                    name,
                    vendor: vendor.into(),
                    vram_bytes: controller.adapter_ram.filter(|value| *value > 0),
                })
            })
            .max_by_key(|gpu| gpu.vram_bytes.unwrap_or(0))
    })
    .join()
    .unwrap_or(None)
}

pub fn recommended_backend(vendor: Option<&str>) -> (String, bool) {
    match vendor {
        Some("NVIDIA") => ("CUDA".into(), true),
        Some("AMD" | "Intel") => ("Vulkan".into(), true),
        _ => ("CPU".into(), false),
    }
}
