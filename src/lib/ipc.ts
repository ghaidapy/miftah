// Typed calls into the Rust side. Outside Tauri (a plain browser during UI work) they fall back
// to defaults, which can be overridden with ?lang=ar&theme=dark&tab=general for visual checks.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { type Lang, type LanguageSetting, resolveLanguage } from "./i18n.svelte";

export type ThemeSetting = "system" | "light" | "dark";

export interface UiSettings {
  language: LanguageSetting;
  theme: ThemeSetting;
  lastTab: string;
}

export interface SettingsView {
  ui: UiSettings;
  outcome: "loaded" | "firstRun" | "recovered";
  resolvedLanguage: Lang;
  version: string;
}

function browserSettings(): UiSettings {
  const params = new URLSearchParams(location.search);
  const pick = <T extends string>(value: string | null, allowed: readonly T[], fallback: T): T =>
    allowed.find((option) => option === value) ?? fallback;
  return {
    language: pick(params.get("lang"), ["system", "en", "ar"], "system"),
    theme: pick(params.get("theme"), ["system", "light", "dark"], "system"),
    lastTab: params.get("tab") ?? "home",
  };
}

export async function getSettings(): Promise<SettingsView> {
  if (isTauri()) return invoke<SettingsView>("get_settings");
  const ui = browserSettings();
  return {
    ui,
    outcome: "loaded",
    resolvedLanguage: resolveLanguage(ui.language, navigator.language),
    version: "dev",
  };
}

/** Saves interface settings and returns the language they resolve to. */
export async function setUiSettings(ui: UiSettings): Promise<Lang> {
  if (isTauri()) return invoke<Lang>("set_ui_settings", { ui });
  return resolveLanguage(ui.language, navigator.language);
}
