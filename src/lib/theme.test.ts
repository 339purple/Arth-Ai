import { afterEach, expect, it, vi } from "vitest";
import { applyTheme, watchSystemTheme } from "./theme";

afterEach(() => {
  document.documentElement.classList.remove("light", "dark");
  vi.unstubAllGlobals();
});

it("applies light and dark palettes and follows system changes only in system mode", () => {
  let dark = false;
  let change: (() => void) | undefined;
  vi.stubGlobal("matchMedia", vi.fn(() => ({
    get matches() { return dark; },
    addEventListener: (_event: string, listener: () => void) => { change = listener; },
    removeEventListener: vi.fn(),
  })));
  const unwatch = watchSystemTheme();
  applyTheme("light");
  expect(document.documentElement).toHaveClass("light");
  applyTheme("system");
  dark = true;
  change?.();
  expect(document.documentElement).toHaveClass("dark");
  applyTheme("light");
  change?.();
  expect(document.documentElement).toHaveClass("light");
  unwatch();
});
