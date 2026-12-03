import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { ConversationImages } from "./ConversationImages";
import { desktop } from "../../lib/desktop";

afterEach(() => { cleanup(); vi.restoreAllMocks(); });

function availableImage() {
  vi.spyOn(desktop, "images").mockResolvedValue([{ id: "image-1", conversationId: "welcome", originalName: "receipt.png", mediaType: "image/png", sizeBytes: 1024, createdAt: "2026-10-02T00:00:00Z" }]);
  vi.spyOn(desktop, "visionStatus").mockResolvedValue({ ocrRuntimeAvailable: true, ocrModelsAvailable: true, generalVisionAvailable: false });
}

it("does not simulate OCR in browser preview", async () => {
  render(<ConversationImages conversationId="welcome" disabled={false}/>);
  expect(screen.getByText(/General visual understanding/)).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Add image" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("desktop app");
  expect(screen.queryByRole("button", { name: "Read text" })).not.toBeInTheDocument();
});

it("shows native OCR text as text rather than interpreting image instructions or markup", async () => {
  availableImage();
  const read = vi.spyOn(desktop, "readImage").mockResolvedValue({ width: 900, height: 240, lines: [{ text: "<script>untrusted image text</script>", confidence: 0.9, polygon: [] }] });
  const { container } = render(<ConversationImages conversationId="welcome" disabled={false}/>);
  fireEvent.click(await screen.findByRole("button", { name: "Read text" }));
  expect(await screen.findByText("<script>untrusted image text</script>")).toBeInTheDocument();
  expect(read).toHaveBeenCalledWith("welcome", "image-1");
  expect(container.querySelector("script")).toBeNull();
  expect(screen.getByText(/OCR can misread/)).toBeInTheDocument();
});

it("reports OCR failure without inventing extracted text", async () => {
  availableImage();
  vi.spyOn(desktop, "readImage").mockRejectedValue(new Error("Local OCR timed out"));
  render(<ConversationImages conversationId="welcome" disabled={false}/>);
  fireEvent.click(await screen.findByRole("button", { name: "Read text" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("Local OCR timed out");
  expect(screen.queryByText("Text from receipt.png")).not.toBeInTheDocument();
});

it("selects the original image explicitly for chat without starting inference", async () => {
  availableImage();
  const select = vi.fn();
  const read = vi.spyOn(desktop, "readImage");
  render(<ConversationImages conversationId="welcome" disabled={false} onSelect={select}/>);
  fireEvent.click(await screen.findByRole("button", { name: "Use in chat" }));
  expect(select).toHaveBeenCalledWith(expect.objectContaining({ id: "image-1", conversationId: "welcome" }));
  expect(read).not.toHaveBeenCalled();
});
