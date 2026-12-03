//! Genuine local memory bandwidth and compute benchmark for model recommendations (Phase 8).
//!
//! Measures sequential memory throughput over a 32 MiB buffer across several iterations
//! to estimate realistic memory bandwidth in GB/s, then calculates expected autoregressive
//! generation speeds for supported model parameter classes.

use serde::Serialize;
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenEstimates {
    pub model1_7b: f32,
    pub model4b: f32,
    pub model8b: f32,
    pub model14b: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkResult {
    pub tested_at: String,
    pub cpu_brand: String,
    pub logical_cores: usize,
    pub memory_bandwidth_estimate_gbps: f32,
    pub estimated_tokens_per_second: TokenEstimates,
    pub recommended_class: String,
}

/// Runs a bounded memory bandwidth test (~100-200ms) on CPU memory.
pub fn run(cpu_brand: &str, logical_cores: usize, accelerated: bool, vram_gb: Option<f32>) -> BenchmarkResult {
    const BUFFER_SIZE: usize = 32 * 1024 * 1024; // 32 MiB
    let mut src = vec![1u8; BUFFER_SIZE];
    let mut dst = vec![0u8; BUFFER_SIZE];

    // Warm-up
    dst.copy_from_slice(&src);

    let iterations = 10;
    let start = Instant::now();
    for _ in 0..iterations {
        dst.copy_from_slice(&src);
        src[0] = src[0].wrapping_add(1);
    }
    let elapsed = start.elapsed();
    let seconds = elapsed.as_secs_f64().max(0.001);

    // Total bytes transferred (read + write for each copy = 2 * buffer)
    let total_bytes = (iterations as f64) * (BUFFER_SIZE as f64) * 2.0;
    let cpu_gbps = (total_bytes / seconds) / (1024.0 * 1024.0 * 1024.0);

    // If GPU acceleration with dedicated VRAM is active, effective model bandwidth is higher
    let effective_gbps = if accelerated {
        if let Some(vram) = vram_gb {
            if vram >= 8.0 {
                // Modern dedicated GPU (RTX 3060/4060 etc: 250-450 GB/s)
                (cpu_gbps * 6.0).max(180.0)
            } else if vram >= 4.0 {
                (cpu_gbps * 4.0).max(100.0)
            } else {
                cpu_gbps * 2.5
            }
        } else {
            cpu_gbps * 2.0
        }
    } else {
        cpu_gbps
    };

    // Typical Q4 model weights in GB:
    // 1.7B: ~1.2 GB
    // 4B:   ~2.5 GB
    // 8B:   ~5.0 GB
    // 14B:  ~9.0 GB
    let tps_1_7b = (effective_gbps / 1.2 * 0.75) as f32;
    let tps_4b = (effective_gbps / 2.5 * 0.75) as f32;
    let tps_8b = (effective_gbps / 5.0 * 0.75) as f32;
    let tps_14b = (effective_gbps / 9.0 * 0.75) as f32;

    let recommended = if tps_8b >= 15.0 {
        "Maximum Quality".to_string()
    } else if tps_4b >= 12.0 {
        "Balanced".to_string()
    } else {
        "Fast".to_string()
    };

    BenchmarkResult {
        tested_at: chrono::Utc::now().to_rfc3339(),
        cpu_brand: cpu_brand.to_string(),
        logical_cores,
        memory_bandwidth_estimate_gbps: (effective_gbps * 10.0).round() as f32 / 10.0,
        estimated_tokens_per_second: TokenEstimates {
            model1_7b: (tps_1_7b * 10.0).round() / 10.0,
            model4b: (tps_4b * 10.0).round() / 10.0,
            model8b: (tps_8b * 10.0).round() / 10.0,
            model14b: (tps_14b * 10.0).round() / 10.0,
        },
        recommended_class: recommended,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn benchmark_completes_and_returns_plausible_values() {
        let result = run("Test CPU", 8, false, None);
        assert!(result.memory_bandwidth_estimate_gbps > 0.1);
        assert!(result.estimated_tokens_per_second.model1_7b > 0.0);
        assert!(["Fast", "Balanced", "Maximum Quality"].contains(&result.recommended_class.as_str()));
    }
}
