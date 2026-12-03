import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { LicensePanel } from "./LicensePanel";

it("renders current plan and feature checklist", async () => {
  render(<LicensePanel />);
  expect(await screen.findByText(/Current Plan:/)).toBeInTheDocument();
  expect(screen.getAllByText("Starter").length).toBeGreaterThanOrEqual(1);
  expect(screen.getByText(/Feature Entitlements/)).toBeInTheDocument();
  expect(screen.getByText("Restricted local web research (DuckDuckGo + page reader)")).toBeInTheDocument();

  // Test toggling license input area
  fireEvent.click(screen.getByRole("button", { name: /Enter License/ }));
  expect(screen.getByPlaceholderText(/Paste signed license JSON/)).toBeInTheDocument();
});
