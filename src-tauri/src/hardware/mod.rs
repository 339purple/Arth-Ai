pub mod benchmark;
pub mod diagnostics;

use crate::error::{AppError, AppResult};
use serde::Serialize;
use std::{path::PathBuf, sync::Arc, time::Duration};
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, RefreshKind, System};

/// Single-flight OS probing. A hung driver/WMI call must never stall the window
/// thread, the async executor, or spawn a new stuck worker on every click.
#[derive(Clone, Default)]
pub struct HardwareService {
    profile: Arc<tokio::sync::OnceCell<Result<HardwareProfile, String>>>,
}

impl HardwareService {
    pub async fn profile(&self, path: PathBuf) -> AppResult<HardwareProfile> {
        self.profile
            .get_or_init(|| async move {
                bounded_probe(move || detect(&path), Duration::from_secs(12)).await
            })
            .await
            .clone()
            .map_err(AppError::Internal)
    }
}

async fn bounded_probe<F, T>(probe: F, limit: Duration) -> Result<T, String>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let (sender, receiver) = tokio::sync::oneshot::channel();
    std::thread::Builder::new()
        .name("arthai-hardware".into())
        .spawn(move || {
            let _ = sender.send(probe());
        })
        .map_err(|_| "Could not start hardware detection".to_string())?;
    tokio::time::timeout(limit, receiver)
        .await
        .map_err(|_| {
            "Hardware detection timed out. The app is still usable; restart it to retry detection."
                .to_string()
        })?
        .map_err(|_| {
            "Hardware detection stopped unexpectedly. Restart the app to retry.".to_string()
        })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub name: String,
    pub vendor: String,
    pub vram_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareProfile {
    pub os: String,
    pub architecture: String,
    pub cpu: String,
    pub logical_cores: usize,
    pub physical_cores: Option<usize>,
    pub total_ram_bytes: u64,
    pub available_ram_bytes: u64,
    pub gpu: Option<GpuInfo>,
    pub available_disk_bytes: u64,
    pub backend: String,
    pub accelerated: bool,
    pub unified_memory: bool,
}

pub fn detect(storage_path: &std::path::Path) -> HardwareProfile {
    let path = storage_path.to_path_buf();
    std::thread::spawn(move || {
        // Do not enumerate every process, network adapter or drive's processes
        // just to obtain CPU/RAM. Those unrelated OS queries can block on Windows.
        let system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        );
        let cpu = system
            .cpus()
            .first()
            .map(|cpu| cpu.brand().trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "Unknown processor".into());
        let gpu = crate::platform::detect_gpu(system.total_memory());
        let (backend, accelerated) =
            crate::platform::recommended_backend(gpu.as_ref().map(|item| item.vendor.as_str()));
        let disks = Disks::new_with_refreshed_list();
        let available_disk_bytes = disks
            .list()
            .iter()
            .filter(|disk| path.starts_with(disk.mount_point()))
            .max_by_key(|disk| disk.mount_point().as_os_str().len())
            .map(|disk| disk.available_space())
            .or_else(|| disks.list().first().map(|disk| disk.available_space()))
            .unwrap_or(0);
        HardwareProfile {
            os: System::name().unwrap_or_else(|| std::env::consts::OS.into()),
            architecture: std::env::consts::ARCH.into(),
            cpu,
            logical_cores: system.cpus().len(),
            physical_cores: System::physical_core_count(),
            total_ram_bytes: system.total_memory(),
            available_ram_bytes: system.available_memory(),
            gpu,
            available_disk_bytes,
            backend,
            accelerated,
            unified_memory: cfg!(all(target_os = "macos", target_arch = "aarch64")),
        }
    })
    .join()
    .unwrap_or_else(|_| HardwareProfile {
        os: std::env::consts::OS.into(),
        architecture: std::env::consts::ARCH.into(),
        cpu: "Unknown processor".into(),
        logical_cores: 1,
        physical_cores: Some(1),
        total_ram_bytes: 0,
        available_ram_bytes: 0,
        gpu: None,
        available_disk_bytes: 0,
        backend: "CPU".into(),
        accelerated: false,
        unified_memory: false,
    })
}

#[cfg(test)]
mod responsiveness_tests {
    use super::*;
    #[tokio::test(flavor = "current_thread")]
    async fn slow_os_probe_yields_and_times_out_without_waiting_for_worker() {
        let started = std::time::Instant::now();
        let probe = bounded_probe(
            || {
                std::thread::sleep(Duration::from_millis(200));
                42
            },
            Duration::from_millis(20),
        );
        let heartbeat = async {
            tokio::time::sleep(Duration::from_millis(2)).await;
            7
        };
        let (result, alive) = tokio::join!(probe, heartbeat);
        assert_eq!(alive, 7);
        assert!(result.unwrap_err().contains("timed out"));
        assert!(started.elapsed() < Duration::from_millis(180));
    }
    #[tokio::test]
    async fn successful_os_probe_returns_data() {
        assert_eq!(
            bounded_probe(|| 42, Duration::from_secs(1)).await.unwrap(),
            42
        );
    }
}
