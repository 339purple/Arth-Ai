import type { AppSettings } from "../types";

let selectedTheme: AppSettings["theme"] = "dark";

export function applyTheme(theme: AppSettings["theme"]) {
  selectedTheme = theme;
  const light = theme === "light" || (theme === "system" && !window.matchMedia("(prefers-color-scheme: dark)").matches);
  document.documentElement.classList.toggle("light", light);
  document.documentElement.classList.toggle("dark", !light);
}

export function watchSystemTheme() {
  const media = window.matchMedia("(prefers-color-scheme: dark)");
  const update = () => { if (selectedTheme === "system") applyTheme("system"); };
  media.addEventListener("change", update);
  return () => media.removeEventListener("change", update);
}
