export type Theme = "light" | "dark";
export type Mode = "simple" | "advanced";

const THEME_KEY = "diskviz.theme";
const HIDE_AI_HINT_KEY = "diskviz.hideAiHint";

export function loadStoredTheme(): Theme | null {
  const stored = localStorage.getItem(THEME_KEY);
  return stored === "light" || stored === "dark" ? stored : null;
}

export function systemTheme(): Theme {
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

export function storeTheme(theme: Theme): void {
  localStorage.setItem(THEME_KEY, theme);
}

export function applyTheme(theme: Theme): void {
  document.documentElement.setAttribute("data-theme", theme);
}

export function loadShowAiHint(): boolean {
  return localStorage.getItem(HIDE_AI_HINT_KEY) === null;
}

export function storeHideAiHint(): void {
  localStorage.setItem(HIDE_AI_HINT_KEY, "yes");
}
