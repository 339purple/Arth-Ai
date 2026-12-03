import { fireEvent, render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { GeneralPanel } from "./GeneralPanel";

it("renders appearance and parameter settings and export logs button", async () => {
  render(<GeneralPanel />);
  expect(await screen.findByText("Appearance")).toBeInTheDocument();
  expect(screen.getByText("Inference Parameters")).toBeInTheDocument();
  expect(screen.getByText("System Instructions")).toBeInTheDocument();
  expect(screen.getByText(/Diagnostic Logs & Privacy Report/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Export Logs" })).toBeInTheDocument();

  // Test theme switching buttons
  const darkBtn = screen.getByRole("button", { name: "dark" });
  const lightBtn = screen.getByRole("button", { name: "light" });
  expect(darkBtn).toBeInTheDocument();
  expect(lightBtn).toBeInTheDocument();
  fireEvent.click(lightBtn);
  expect(document.documentElement).toHaveClass("light");
});
