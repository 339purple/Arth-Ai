import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { HardwarePanel } from "./HardwarePanel";
import { desktop } from "../../lib/desktop";
import type { HardwareProfile } from "../../types";
vi.mock("../../lib/desktop", () => ({ desktop: { inferenceStatus: vi.fn() } }));
afterEach(() => { cleanup(); vi.clearAllMocks(); });
const hardware: HardwareProfile = { os: "Windows", architecture: "x64", cpu: "CPU", logicalCores: 8, physicalCores: 4, totalRamBytes: 16e9, availableRamBytes: 8e9, gpu: { name: "GPU", vendor: "NVIDIA", vramBytes: 8e9 }, availableDiskBytes: 100e9, backend: "CUDA", accelerated: true, unifiedMemory: false };
it("does not present detected hardware as actual GPU offload", async () => {
  vi.mocked(desktop.inferenceStatus).mockResolvedValue({ backend: "Not loaded", loaded: false, gpuLayers: 0, totalLayers: 0, availableBackends: ["CUDA", "CPU"], fallback: false });
  render(<HardwarePanel hardware={hardware}/>);
  expect(await screen.findByText("Inference: Not loaded")).toBeInTheDocument();
  expect(screen.queryByText(/Arthai will use graphics acceleration/)).not.toBeInTheDocument();
});
it("shows measured layer offload and fallback", async () => {
  vi.mocked(desktop.inferenceStatus).mockResolvedValue({ backend: "Vulkan", loaded: true, gpuLayers: 12, totalLayers: 29, availableBackends: ["CUDA", "Vulkan", "CPU"], fallback: true });
  render(<HardwarePanel hardware={hardware}/>);
  expect(await screen.findByText(/12\/29 model layers on GPU · CPU\/GPU split/)).toBeInTheDocument();
  expect(screen.getByText(/A preferred backend failed/)).toBeInTheDocument();
});
