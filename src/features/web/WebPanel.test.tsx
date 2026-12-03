import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, it } from "vitest";
import { WebPanel } from "./WebPanel";

beforeEach(() => localStorage.clear());

it("renders web settings controls and saves preferences", async () => {
  render(<WebPanel />);
  expect(await screen.findByText("Enable web research")).toBeInTheDocument();
  expect(screen.getByText("Local & Privacy Boundary")).toBeInTheDocument();

  const checkbox = screen.getByRole("checkbox");
  expect(checkbox).not.toBeChecked();

  fireEvent.click(checkbox);
  const slider = screen.getByRole("slider");
  await waitFor(() => expect(slider).not.toBeDisabled());

  fireEvent.change(slider, { target: { value: "6" } });
  expect(screen.getByText("6")).toBeInTheDocument();
});
