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
  outcome: "loaded" | "firstRun" | "recovered" | "unavailable";
  resolvedLanguage: Lang;
  version: string;
  keyboardReviewed: boolean;
  keyboardStatus: "ready" | "needTwo" | "missing";
  shortcut: ShortcutView;
  /** Miftah is turned off (FR-6.2): its shortcut does nothing until it's on again. */
  paused: boolean;
  auto: AutoSettings;
  /** Windows starts Miftah at sign-in (S73). */
  startWithWindows: boolean;
  updates: UpdateSettings;
  update: UpdateStatus;
}

/** Updates (FR-12.2, F11): checked automatically unless turned off (S63). */
export interface UpdateSettings {
  automatic: boolean;
}

/**
 * Where updates stand. A newer version is available until Restart to update downloads, verifies
 * and installs it (S70); if that fails, it's offered again (S71).
 */
export type UpdateStatus =
  | { kind: "idle" | "checking" | "upToDate" | "failed" }
  | { kind: "available" | "installing" | "installFailed"; version: string };

/** Auto mode (FR-8.3): fix each word typed in the wrong layout on Space. */
export interface AutoSettings {
  enabled: boolean;
  /** The shortest word, in letters, that's fixed. */
  shortest: number;
  /** Leave words typed with Caps Lock on as they are (S39). */
  capsLockPause: boolean;
  /** Never change what's typed in a password field (S45). */
  passwordPause: boolean;
}

let browserAuto: AutoSettings = {
  enabled: false,
  shortest: 2,
  capsLockPause: true,
  passwordPause: true,
};

/** The conversion shortcut (FR-5.1, FR-6): its keys, whether Windows gave it to Miftah, and the
 * keys Reset brings back. */
export interface ShortcutView {
  keys: string[];
  registered: boolean;
  defaultKeys: string[];
}

const DEFAULT_KEYS = ["Ctrl", "Alt", "Space"];
let browserPaused = false;
let browserStartWithWindows = true;
let browserUpdates: UpdateSettings = { automatic: true };
let browserShortcut: ShortcutView = {
  keys: DEFAULT_KEYS,
  registered: true,
  defaultKeys: DEFAULT_KEYS,
};

/** What the window tells the user after a press of the shortcut (F3). */
export type Notice =
  "selectFirst" | "adminApp" | "terminal" | "chooseKeyboards" | "convertFailed" | "keysHeld";

/** The UI's only copy of the defaults (the app's own live in settings.rs). */
export const DEFAULT_UI: Readonly<UiSettings> = {
  language: "system",
  theme: "system",
  lastTab: "home",
};

function browserSettings(): UiSettings {
  const params = new URLSearchParams(location.search);
  const pick = <T extends string>(value: string | null, allowed: readonly T[], fallback: T): T =>
    allowed.find((option) => option === value) ?? fallback;
  return {
    language: pick(params.get("lang"), ["system", "en", "ar"], DEFAULT_UI.language),
    theme: pick(params.get("theme"), ["system", "light", "dark"], DEFAULT_UI.theme),
    lastTab: params.get("tab") ?? DEFAULT_UI.lastTab,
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
    keyboardReviewed: new URLSearchParams(location.search).has("reviewed"),
    keyboardStatus: "ready",
    shortcut: browserShortcut,
    paused: browserPaused,
    auto: browserAuto,
    startWithWindows: browserStartWithWindows,
    updates: browserUpdates,
    update: { kind: "idle" },
  };
}

/** Saves Auto mode's settings; the keyboard hook follows. Returns them as stored. */
export async function setAutoSettings(auto: AutoSettings): Promise<AutoSettings> {
  if (isTauri()) return invoke<AutoSettings>("set_auto_settings", { auto });
  browserAuto = { ...auto };
  return browserAuto;
}

/** Turns Miftah off or on; returns the shortcut as it is now. */
export async function setPaused(paused: boolean): Promise<ShortcutView> {
  if (isTauri()) return invoke<ShortcutView>("set_paused", { paused });
  browserPaused = paused;
  return browserShortcut;
}

/** Turns Start with Windows on or off (S73); returns whether it's on now. */
export async function setStartWithWindows(on: boolean): Promise<boolean> {
  if (isTauri()) return invoke<boolean>("set_start_with_windows", { on });
  browserStartWithWindows = on;
  return browserStartWithWindows;
}

/** Turns automatic update checks on or off (S63); returns what's stored. */
export async function setUpdateSettings(updates: UpdateSettings): Promise<UpdateSettings> {
  if (isTauri()) return invoke<UpdateSettings>("set_update_settings", { updates });
  browserUpdates = { ...updates };
  return browserUpdates;
}

/** Check now (F11): the check runs in the background; how it goes arrives as state changes. */
export async function checkForUpdates(): Promise<void> {
  if (isTauri()) await invoke("check_for_updates");
}

/** Restart to update (S70): downloads and installs it, and this copy exits; or it says it failed. */
export async function restartToUpdate(): Promise<void> {
  if (isTauri()) await invoke("restart_to_update");
}

/** Calls `onChange` when the app changed state on its own, such as Pause from the tray. */
export async function listenForState(onChange: () => void): Promise<void> {
  if (!isTauri()) return;
  const { listen } = await import("@tauri-apps/api/event");
  await listen("state", onChange);
}

/** Home starts recording a new shortcut: the current one stops working until recording ends. */
export async function startShortcutRecording(): Promise<void> {
  if (isTauri()) await invoke("start_shortcut_recording");
}

/** Recording ended without a new shortcut: the current one works again. */
export async function stopShortcutRecording(): Promise<ShortcutView> {
  return isTauri() ? invoke<ShortcutView>("stop_shortcut_recording") : browserShortcut;
}

/** Makes `keys` (`Ctrl+Shift+K`) the shortcut. Rejects with a code such as "needsModifier". */
export async function setShortcut(keys: string): Promise<ShortcutView> {
  if (isTauri()) return invoke<ShortcutView>("set_shortcut", { keys });
  // Outside the app, only the modifier rule is checked (S32).
  const parts = keys.split("+");
  if (!parts.some((key) => ["Ctrl", "Alt", "Win"].includes(key))) throw "needsModifier";
  browserShortcut = { ...browserShortcut, keys: parts };
  return browserShortcut;
}

/** The notice from the last press of the shortcut, handed over once. */
export async function takeNotice(): Promise<Notice | null> {
  if (!isTauri()) return null;
  return invoke<Notice | null>("take_notice");
}

/** Calls `onNotice` whenever the app has a new notice for an open window. */
export async function listenForNotices(onNotice: () => void): Promise<void> {
  if (!isTauri()) return;
  const { listen } = await import("@tauri-apps/api/event");
  await listen("notice", onNotice);
}

/** Saves interface settings and returns the language they resolve to. */
export async function setUiSettings(ui: UiSettings): Promise<Lang> {
  if (isTauri()) return invoke<Lang>("set_ui_settings", { ui });
  return resolveLanguage(ui.language, navigator.language);
}

/** Remembers the open tab in memory; the app writes it once, when the window closes. */
export async function rememberTab(tab: string): Promise<void> {
  if (isTauri()) await invoke("remember_tab", { tab });
}
