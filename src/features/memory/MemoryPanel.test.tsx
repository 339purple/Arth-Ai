import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { MemoryPanel } from "./MemoryPanel";

beforeEach(() => localStorage.clear());
it("adds and edits a saved fact with explicit preview labeling", async () => {
  render(<MemoryPanel/>);
  expect(screen.getByText(/Browser preview/)).toBeInTheDocument();
  await waitFor(() => expect(screen.getByRole("checkbox", { name: /Use memory/ })).not.toBeDisabled());
  fireEvent.change(screen.getByLabelText("Add a fact"), { target: { value: "Atlas project" } });
  fireEvent.click(screen.getByRole("button", { name: "Save fact" }));
  expect(await screen.findByText("Atlas project")).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Edit" }));
  fireEvent.change(screen.getByLabelText("Edit saved fact"), { target: { value: "Orion project" } });
  fireEvent.click(screen.getByRole("button", { name: "Save fact" }));
  expect(await screen.findByText("Orion project")).toBeInTheDocument();
});
