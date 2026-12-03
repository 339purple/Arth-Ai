import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { SettingsPanel } from "./SettingsPanel";
import { desktop } from "../../lib/desktop";

afterEach(() => { cleanup(); vi.restoreAllMocks(); });
const props = () => ({ models: [], activeModel: null, onClose: vi.fn(), onAddModel: vi.fn(), onSelectModel: vi.fn(), onModelsChanged: vi.fn() });

it("keeps settings interactive while native hardware/catalog loading is pending", async () => {
  const hardware = vi.spyOn(desktop, "hardware").mockReturnValue(new Promise(() => undefined));
  vi.spyOn(desktop, "modelCatalog").mockReturnValue(new Promise(() => undefined));
  const initial = props();
  const { rerender } = render(<SettingsPanel {...initial}/>);
  expect(screen.getByRole("status")).toHaveTextContent("Loading local model catalog");
  // Parent re-renders must not repeatedly launch hardware probes/listeners.
  rerender(<SettingsPanel {...initial} onModelsChanged={vi.fn()}/>);
  expect(hardware).toHaveBeenCalledTimes(1);
  fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape", code: "Escape" });
  await waitFor(() => expect(initial.onClose).toHaveBeenCalled());
});

it("shows native failures and catches rejected model selection rather than losing the screen", async () => {
  vi.spyOn(desktop, "hardware").mockRejectedValue(new Error("Hardware detection timed out"));
  vi.spyOn(desktop, "modelCatalog").mockResolvedValue([]);
  const select = vi.fn().mockRejectedValue(new Error("Selected model is not installed"));
  render(<SettingsPanel {...props()} models={[{ id: "external", name: "Local test model", path: "test.gguf", sizeBytes: 100, installed: true, managed: false }]} onSelectModel={select}/>);
  expect(await screen.findByRole("alert")).toHaveTextContent("Hardware detection timed out");
  fireEvent.click(screen.getByRole("button", { name: "Use" }));
  await waitFor(() => expect(screen.getByRole("alert")).toHaveTextContent("Selected model is not installed"));
  expect(screen.getByRole("dialog")).toBeInTheDocument();
});
