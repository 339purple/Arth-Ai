import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ModelCatalog } from "./ModelCatalog";
import type { CatalogModel } from "../../types";

afterEach(cleanup);

it("requires explicit support-model downloads and never offers them as chat models", () => {
  const model: CatalogModel = { id: "vision", name: "Vision engine", family: "Qwen3-VL", parameters: "2B", quantization: "Q8_0", downloadSizeBytes: 1000, minimumRamGb: 6, recommendedVramGb: 4, capabilities: ["vision"], contextWindow: 4096, downloadUrl: "https://example.invalid/model", filename: "vision.gguf", sha256: "a".repeat(64), license: "Apache-2.0", sourceUrl: "https://example.invalid", profile: "Vision · install both components", compatibility: { compatible: true, level: "Usable", reason: "CPU" }, installed: false };
  const install = vi.fn();
  const select = vi.fn();
  const props = { catalog: [model], installed: [], activeModel: null, downloads: {}, onInstall: install, onSelect: select, onPause: vi.fn(), onRemove: vi.fn(), onAddLocal: vi.fn() };
  const { rerender } = render(<ModelCatalog {...props}/>);
  expect(install).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Install" }));
  expect(install).toHaveBeenCalledWith("vision", false);
  rerender(<ModelCatalog {...props} catalog={[{ ...model, installed: true }]} installed={[{ id: "vision", name: "Vision engine", path: "local", sizeBytes: 1000, installed: true, managed: true }]}/>);
  expect(screen.getByText("Support installed")).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Use" })).not.toBeInTheDocument();
  expect(select).not.toHaveBeenCalled();
});
