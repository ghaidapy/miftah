import type { ThemeSetting } from "./ipc";

/** "system" leaves the choice to the prefers-color-scheme rules in theme.css (F10). */
export function applyTheme(theme: ThemeSetting): void {
  if (theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
}
