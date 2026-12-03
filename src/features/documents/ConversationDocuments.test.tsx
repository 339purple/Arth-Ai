import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ConversationDocuments } from "./ConversationDocuments";
import { desktop } from "../../lib/desktop";

afterEach(() => { cleanup(); vi.restoreAllMocks(); });

it("does not invent document retrieval in browser preview", async () => {
  render(<ConversationDocuments conversationId="chat" disabled={false}/>);
  fireEvent.click(screen.getByRole("button", { name: "Add document" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("desktop app");
  expect(screen.queryByRole("button", { name: "Index locally" })).not.toBeInTheDocument();
});

it("requires explicit embedding download and validates configurable chunks", async () => {
  const download = vi.spyOn(desktop, "installModel").mockResolvedValue({ modelId: "bge-small-en-v1.5-q8", state: "downloading", downloadedBytes: 0, totalBytes: 36806944 });
  render(<ConversationDocuments conversationId="chat" disabled={false}/>);
  expect(download).not.toHaveBeenCalled();
  fireEvent.change(screen.getByRole("spinbutton", { name: "Chunk bytes" }), { target: { value: "32" } });
  expect(screen.getByRole("button", { name: "Add document" })).toBeDisabled();
  fireEvent.click(screen.getByRole("button", { name: /Download embedding/ }));
  await waitFor(() => expect(download).toHaveBeenCalledWith("bge-small-en-v1.5-q8"));
});

it("uses conversation scoped commands and safely displays extracted source text", async () => {
  vi.spyOn(desktop, "documents").mockResolvedValue([{ id: "doc", name: "atlas.pdf", status: "pending", enabled: true, sizeBytes: 100, chunks: 2, indexed: 1, chunkBytes: 448, overlapBytes: 64 }]);
  vi.spyOn(desktop, "memoryStatus").mockResolvedValue({ enabled: false, automatic: false, modelInstalled: true, indexed: 0, total: 0 });
  const source = vi.spyOn(desktop, "documentSource").mockResolvedValue([{ locator: "page 2", content: "<script>untrusted text</script>" }]);
  const index = vi.spyOn(desktop, "indexDocument").mockResolvedValue();
  const { container } = render(<ConversationDocuments conversationId="chat" disabled={false}/>);
  fireEvent.click(await screen.findByRole("button", { name: "Resume indexing" }));
  await waitFor(() => expect(index).toHaveBeenCalledWith("chat", "doc"));
  await waitFor(() => expect(screen.getByRole("button", { name: "View extracted text" })).not.toBeDisabled());
  fireEvent.click(screen.getByRole("button", { name: "View extracted text" }));
  expect(await screen.findByText("<script>untrusted text</script>")).toBeInTheDocument();
  expect(source).toHaveBeenCalledWith("chat", "doc");
  expect(container.querySelector("script")).toBeNull();
});

it("leaves Pause available while native indexing is running", async () => {
  vi.spyOn(desktop, "documents").mockResolvedValue([{ id: "doc", name: "atlas.pdf", status: "indexing", enabled: true, sizeBytes: 100, chunks: 2, indexed: 1, chunkBytes: 448, overlapBytes: 64 }]);
  const pause = vi.spyOn(desktop, "pauseDocument").mockResolvedValue();
  render(<ConversationDocuments conversationId="chat" disabled={false}/>);
  fireEvent.click(await screen.findByRole("button", { name: "Pause" }));
  expect(pause).toHaveBeenCalledWith("chat", "doc");
  expect(screen.getByRole("button", { name: "Remove" })).toBeDisabled();
});

it("routes an explicit native file drop through the same scoped import", async () => {
  let handler: (paths: string[]) => void = () => undefined;
  vi.spyOn(desktop, "onDocumentDrop").mockImplementation(async callback => { handler = callback; return () => undefined; });
  const imported = vi.spyOn(desktop, "importDocument").mockRejectedValue(new Error("Synthetic import failure"));
  render(<ConversationDocuments conversationId="chat" disabled={false}/>);
  handler(["C:\\fixtures\\atlas.pdf"]);
  await waitFor(() => expect(imported).toHaveBeenCalledWith("chat", "C:\\fixtures\\atlas.pdf", 448, 64));
  expect(await screen.findByRole("alert")).toHaveTextContent("Synthetic import failure");
});
