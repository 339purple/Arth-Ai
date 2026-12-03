import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { AppErrorBoundary } from "./AppErrorBoundary";
afterEach(() => { cleanup(); vi.restoreAllMocks(); });
it("renders recovery controls instead of a white screen on a component failure", () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  function Broken(): never { throw new Error("Synthetic render failure"); }
  const expectedError = (event: ErrorEvent) => { if (event.message === "Synthetic render failure") event.preventDefault(); };
  window.addEventListener("error", expectedError);
  try {
    render(<AppErrorBoundary><Broken/></AppErrorBoundary>);
    expect(screen.getByRole("alert")).toHaveTextContent("saved chats and models have not been deleted");
    expect(screen.getByRole("button", { name: "Reload Arthai" })).toBeInTheDocument();
  } finally { window.removeEventListener("error", expectedError); }
});
