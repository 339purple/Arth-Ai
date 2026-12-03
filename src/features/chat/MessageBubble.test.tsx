import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { MessageBubble } from "./MessageBubble";

afterEach(cleanup);

it("preserves a safe image filename badge in historical user messages", () => {
  const { container } = render(<MessageBubble message={{ id: "message", conversationId: "chat", role: "user", content: "What color is the square?", status: "complete", createdAt: "2026-10-03T00:00:00Z", imageId: "image", imageName: "<script>image.png</script>" }}/>);
  expect(screen.getByText("Image: <script>image.png</script>")).toBeInTheDocument();
  expect(container.querySelector("script")).toBeNull();
});

it("only turns persisted citation labels into source controls and never loads remote images", () => {
  const { container } = render(<MessageBubble message={{ id: "answer", conversationId: "chat", role: "assistant", content: "The code is ORCHID-72 [D1]. Unsupported [D99]. ![remote](https://example.com/track)", status: "complete", createdAt: "2026-10-03T00:00:00Z", citations: [{ label: "D1", documentId: "doc", name: "atlas.pdf", locator: "page 2", excerpt: "<script>ORCHID-72</script>", sha256: "abc123", score: 0.8 }] }}/>);
  fireEvent.click(screen.getByRole("button", { name: "D1" }));
  expect(container.querySelector("details")).toHaveAttribute("open");
  expect(screen.queryByRole("button", { name: "D99" })).not.toBeInTheDocument();
  expect(container.querySelector("img")).toBeNull();
  expect(container.querySelector("script")).toBeNull();
  expect(screen.getByText("<script>ORCHID-72</script>")).toBeInTheDocument();
});

it("shows persisted model thinking in a collapsible panel separate from the answer", () => {
  render(<MessageBubble message={{ id: "answer", conversationId: "chat", role: "assistant", content: "The answer is 42.", reasoning: "Calculate the result.", status: "complete", createdAt: "2026-10-03T00:00:00Z" }}/>);
  const panel = screen.getByText("Show thinking").closest("details");
  expect(panel).not.toHaveAttribute("open");
  fireEvent.click(screen.getByText("Show thinking"));
  expect(panel).toHaveAttribute("open");
  expect(screen.getByText("Calculate the result.")).toBeInTheDocument();
  expect(screen.getByText("The answer is 42.")).toBeInTheDocument();
});
