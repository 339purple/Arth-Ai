use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::process::Command;

#[derive(Clone, Debug)]
pub struct Backend {
    pub name: String,
    pub binary: PathBuf,
    pub device: Option<String>,
}

pub fn command(binary: &Path) -> Command {
    let mut command = Command::new(binary);
    // Keep backend libraries isolated and avoid DLLs from another installation.
    if let Some(parent) = binary.parent() {
        command.current_dir(parent);
    }
    command.stdin(Stdio::null()).kill_on_drop(true);
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("LLAMA_ARG_") || key == "GGML_BACKEND_PATH" {
            command.env_remove(key);
        }
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        command.as_std_mut().creation_flags(0x08000000);
    }
    command
}

pub fn cpu(root: &Path) -> Backend {
    Backend {
        name: "CPU".into(),
        binary: root.join("resources").join(executable()),
        device: None,
    }
}

fn executable() -> &'static str {
    if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    }
}

// Device IDs come from this bundled binary, never from a vendor-name heuristic.
fn device(text: &str, prefix: &str) -> Option<String> {
    text.lines()
        .filter_map(|line| {
            let (id, _) = line.trim().split_once(':')?;
            let suffix = id.strip_prefix(prefix)?;
            if !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_digit()) {
                Some(id.to_owned())
            } else {
                None
            }
        })
        .next()
}

pub async fn discover(root: &Path) -> Vec<Backend> {
    let mut available = Vec::new();
    for (folder, name, prefix) in if cfg!(target_os = "macos") {
        vec![("metal", "Metal", "MTL")]
    } else {
        vec![("cuda", "CUDA", "CUDA"), ("vulkan", "Vulkan", "Vulkan")]
    } {
        let binary = root
            .join("resources/backends")
            .join(folder)
            .join(executable());
        if !binary.is_file() {
            continue;
        }
        let output = tokio::time::timeout(
            Duration::from_secs(8),
            command(&binary).arg("--list-devices").output(),
        )
        .await;
        if let Ok(Ok(output)) = output {
            if !output.status.success() {
                continue;
            }
            let text = format!(
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            if let Some(device) = device(&text, prefix) {
                available.push(Backend {
                    name: name.into(),
                    binary,
                    device: Some(device),
                });
            }
        }
    }
    // Some macOS packages put their Metal-capable binary in the legacy root.
    #[cfg(target_os = "macos")]
    if available.is_empty() {
        let binary = cpu(root).binary;
        if let Ok(Ok(output)) = tokio::time::timeout(
            Duration::from_secs(8),
            command(&binary).arg("--list-devices").output(),
        )
        .await
        {
            let text = format!(
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            if output.status.success() {
                if let Some(device) = device(&text, "MTL") {
                    available.push(Backend {
                        name: "Metal".into(),
                        binary,
                        device: Some(device),
                    });
                }
            }
        }
    }
    available.push(cpu(root));
    available
}

pub fn offloaded_layers(line: &str) -> Option<(u32, u32)> {
    let (_, rest) = line.split_once("offloaded ")?;
    let (counts, _) = rest.split_once(" layers to GPU")?;
    let (loaded, total) = counts.split_once('/')?;
    let (loaded, total) = (loaded.trim().parse().ok()?, total.trim().parse().ok()?);
    if loaded <= total && total > 0 {
        Some((loaded, total))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn devices_require_an_actual_device_listing() {
        assert_eq!(
            device(
                "Available devices:\n  CUDA0: NVIDIA RTX (8192 MiB, 7100 MiB free)",
                "CUDA"
            ),
            Some("CUDA0".into())
        );
        assert_eq!(
            device("Vulkan0: AMD Radeon", "Vulkan"),
            Some("Vulkan0".into())
        );
        assert_eq!(device("MTL0: Apple M3", "MTL"), Some("MTL0".into()));
        assert_eq!(device("CUDA error: driver missing", "CUDA"), None);
        assert_eq!(device("NVIDIA GPU detected", "CUDA"), None);
    }
    #[test]
    fn offload_evidence_requires_layer_counts() {
        assert_eq!(
            offloaded_layers("load_tensors: offloaded 29/29 layers to GPU"),
            Some((29, 29))
        );
        assert_eq!(
            offloaded_layers("load_tensors: offloaded 0/29 layers to GPU"),
            Some((0, 29))
        );
        assert_eq!(offloaded_layers("CUDA device found"), None);
        assert_eq!(offloaded_layers("offloaded 99/29 layers to GPU"), None);
    }
    #[tokio::test]
    async fn absent_bundles_use_cpu() {
        let root = tempfile::tempdir().unwrap();
        let candidates = discover(root.path()).await;
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].name, "CPU");
    }
}
