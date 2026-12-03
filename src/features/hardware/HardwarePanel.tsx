import { Cpu, Gauge, HardDrive, MemoryStick, Monitor, Play, Zap } from "lucide-react";
import { useEffect, useState } from "react";
import { Button } from "../../components/ui/Button";
import { desktop } from "../../lib/desktop";
import type { BenchmarkResult, HardwareProfile, InferenceStatus } from "../../types";

const gib = (bytes: number | null | undefined) =>
  bytes ? `${(bytes / 1024 ** 3).toFixed(bytes >= 10 * 1024 ** 3 ? 0 : 1)} GB` : "Not reported";

export function HardwarePanel({ hardware }: { hardware: HardwareProfile | null }) {
  const [benchmark, setBenchmark] = useState<BenchmarkResult | null>(null);
  const [runningBenchmark, setRunningBenchmark] = useState(false);
  const [benchError, setBenchError] = useState<string | null>(null);
  const [runtime, setRuntime] = useState<InferenceStatus | null>(null);
  const [runtimeError, setRuntimeError] = useState(false);
  useEffect(() => {
    let stopped = false;
    let pending = false;
    const refresh = async () => {
      if (pending) return;
      pending = true;
      try { const status = await desktop.inferenceStatus(); if (!stopped) { setRuntime(status); setRuntimeError(false); } }
      catch { if (!stopped) setRuntimeError(true); }
      finally { pending = false; }
    };
    void refresh();
    const timer = window.setInterval(() => void refresh(), 2000);
    return () => { stopped = true; window.clearInterval(timer); };
  }, []);

  if (!hardware)
    return <div className="mt-8 animate-pulse rounded-2xl bg-panel p-8 text-sm text-muted">Checking your computer…</div>;

  const items = [
    [Cpu, "Processor", hardware.cpu, `${hardware.logicalCores} logical cores`],
    [MemoryStick, "Memory", gib(hardware.totalRamBytes), `${gib(hardware.availableRamBytes)} currently available`],
    [Monitor, "Graphics", hardware.gpu?.name ?? "Processor graphics", "Hardware identity; actual offload shown above"],
    [HardDrive, "Free storage", gib(hardware.availableDiskBytes), "Available for models"],
  ] as const;

  const runBenchmark = async () => {
    setRunningBenchmark(true);
    setBenchError(null);
    try {
      const res = await desktop.hardwareBenchmark();
      setBenchmark(res);
    } catch (e) {
      setBenchError(String(e));
    } finally {
      setRunningBenchmark(false);
    }
  };

  return (
    <div className="mt-8 space-y-5">
      <div className="rounded-2xl border border-accent/20 bg-accent/[.06] p-5">
        <div className="flex items-center gap-3">
          <span className="grid h-10 w-10 place-items-center rounded-xl bg-accent/15 text-accent">
            <Gauge size={20} />
          </span>
          <div>
            <h3 className="font-semibold text-ink">Inference: {runtimeError ? "Status unavailable" : runtime?.backend ?? "Checking runtime…"}</h3>
            <p className="mt-0.5 text-sm text-muted">
              {runtime?.loaded ? runtime.gpuLayers > 0
                ? `${runtime.gpuLayers}/${runtime.totalLayers} model layers on GPU${runtime.gpuLayers < runtime.totalLayers ? " · CPU/GPU split" : ""}.`
                : "GPU layer offload has not been confirmed."
                : "Automatic GPU selection happens when a model loads; CPU fallback is available."}
            </p>
            {runtime && <p className="mt-1 text-xs text-muted">Runtime devices available: {runtime.availableBackends.join(", ") || "None verified"}. {runtime.fallback ? "A preferred backend failed; a fallback was used." : ""}</p>}
          </div>
        </div>
      </div>

      <div className="grid gap-3 sm:grid-cols-2">
        {items.map(([Icon, label, value, detail]) => (
          <div key={label} className="rounded-2xl border border-line bg-panel p-4">
            <Icon size={17} className="text-accent" />
            <p className="mt-3 text-xs font-medium uppercase tracking-wider text-muted">{label}</p>
            <p className="mt-1 truncate font-medium text-ink" title={value}>{value}</p>
            <p className="mt-1 text-xs text-muted">{detail}</p>
          </div>
        ))}
      </div>

      {/* Hardware Benchmark Section (Requirement 19) */}
      <div className="rounded-2xl border border-line bg-panel p-5 space-y-4">
        <div className="flex items-center justify-between">
          <div className="space-y-0.5">
            <h4 className="text-sm font-semibold text-ink flex items-center gap-2">
              <Zap size={16} className="text-accent" />
              Hardware Benchmark & Speed Estimation
            </h4>
            <p className="text-xs text-muted">
              Benchmark local memory bandwidth to estimate tokens-per-second for each model size.
            </p>
          </div>
          <Button size="sm" onClick={() => void runBenchmark()} disabled={runningBenchmark}>
            <Play size={12} className="mr-1.5" />
            {runningBenchmark ? "Testing…" : "Run Benchmark"}
          </Button>
        </div>

        {benchError && <div className="text-xs text-red-500">{benchError}</div>}

        {benchmark && (
          <div className="mt-3 space-y-3 pt-3 border-t border-line/60">
            <div className="flex items-center justify-between text-xs">
              <span className="text-muted">Effective Memory Bandwidth:</span>
              <span className="font-mono font-semibold text-ink">{benchmark.memoryBandwidthEstimateGbps} GB/s</span>
            </div>
            <div className="flex items-center justify-between text-xs">
              <span className="text-muted">Recommended AI Tier:</span>
              <span className="font-semibold text-accent">{benchmark.recommendedClass}</span>
            </div>

            <div className="grid grid-cols-4 gap-2 pt-2 text-center">
              <div className="rounded-xl border border-line/70 bg-canvas/60 p-2.5">
                <p className="text-[10px] text-muted font-medium">1.7B Model</p>
                <p className="text-sm font-bold text-ink mt-0.5">{benchmark.estimatedTokensPerSecond.model1_7B} <span className="text-[10px] font-normal text-muted">tok/s</span></p>
                <span className="text-[9px] text-accent font-semibold">Fast</span>
              </div>
              <div className="rounded-xl border border-line/70 bg-canvas/60 p-2.5">
                <p className="text-[10px] text-muted font-medium">4B Model</p>
                <p className="text-sm font-bold text-ink mt-0.5">{benchmark.estimatedTokensPerSecond.model4B} <span className="text-[10px] font-normal text-muted">tok/s</span></p>
                <span className="text-[9px] text-emerald-500 font-semibold">Balanced</span>
              </div>
              <div className="rounded-xl border border-line/70 bg-canvas/60 p-2.5">
                <p className="text-[10px] text-muted font-medium">8B Model</p>
                <p className="text-sm font-bold text-ink mt-0.5">{benchmark.estimatedTokensPerSecond.model8B} <span className="text-[10px] font-normal text-muted">tok/s</span></p>
                <span className="text-[9px] text-muted font-semibold">Quality</span>
              </div>
              <div className="rounded-xl border border-line/70 bg-canvas/60 p-2.5">
                <p className="text-[10px] text-muted font-medium">14B Model</p>
                <p className="text-sm font-bold text-ink mt-0.5">{benchmark.estimatedTokensPerSecond.model14B} <span className="text-[10px] font-normal text-muted">tok/s</span></p>
                <span className="text-[9px] text-muted font-semibold">Heavy</span>
              </div>
            </div>
          </div>
        )}
      </div>

      <details className="rounded-2xl border border-line bg-panel p-4 text-sm">
        <summary className="cursor-pointer font-medium text-ink">Technical details</summary>
        <dl className="mt-4 grid grid-cols-2 gap-y-3 text-xs">
          <dt className="text-muted">System</dt>
          <dd className="text-ink">{hardware.os} · {hardware.architecture}</dd>
          <dt className="text-muted">Active inference backend</dt>
          <dd className="text-ink">{runtime?.backend ?? "Not verified"}</dd>
          <dt className="text-muted">GPU vendor</dt>
          <dd className="text-ink">{hardware.gpu?.vendor ?? "None detected"}</dd>
          <dt className="text-muted">Unified memory</dt>
          <dd className="text-ink">{hardware.unifiedMemory ? "Yes" : "No"}</dd>
        </dl>
      </details>
    </div>
  );
}
