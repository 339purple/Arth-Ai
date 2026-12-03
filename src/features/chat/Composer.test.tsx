import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { Composer } from "./Composer";

afterEach(cleanup);

it("restores the question when document preflight refuses generation", async () => {
  const send = vi.fn().mockRejectedValue(new Error("Index the included document first"));
  render(<Composer generating={false} onSend={send} onStop={() => undefined} onAttach={() => undefined}/>);
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "What is the launch code?" } });
  fireEvent.click(screen.getByRole("button", { name: "Send message" }));
  await waitFor(() => expect(screen.getByRole("textbox")).toHaveValue("What is the launch code?"));
  expect(send).toHaveBeenCalledWith("What is the launch code?");
});
