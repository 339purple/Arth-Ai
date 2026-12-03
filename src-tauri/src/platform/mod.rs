#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

use crate::hardware::GpuInfo;

pub fn detect_gpu(_total_memory: u64) -> Option<GpuInfo> {
    #[cfg(target_os = "windows")]
    {
        return windows::detect_gpu();
    }
    #[cfg(target_os = "macos")]
    {
        return macos::detect_gpu(_total_memory);
    }
    #[cfg(target_os = "linux")]
    {
        return linux::detect_gpu();
    }
    #[allow(unreachable_code)]
    None
}

pub fn recommended_backend(vendor: Option<&str>) -> (String, bool) {
    #[cfg(target_os = "windows")]
    {
        return windows::recommended_backend(vendor);
    }
    #[cfg(target_os = "macos")]
    {
        return macos::recommended_backend(vendor);
    }
    #[cfg(target_os = "linux")]
    {
        return linux::recommended_backend(vendor);
    }
    #[allow(unreachable_code)]
    ("CPU".into(), false)
}
