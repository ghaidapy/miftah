import { resolveLanguage, setLang } from "./i18n.svelte";
import {
  DEFAULT_UI,
  getSettings,
  READ_ONLY,
  rememberTab,
  setUiSettings,
  type SettingsView,
  type UiSettings,
} from "./ipc";
import { applyTheme } from "./theme";

/** App-wide state shared by the shell and the tabs. */
export const app = $state({
  ui: { ...DEFAULT_UI } as UiSettings,
  outcome: "loaded" as SettingsView["outcome"],
  version: "",
  /** Settings couldn't be read: changes apply now but are never saved this session. */
  readOnly: false,
  loadError: "",
  saveError: "",
});

export async function loadApp(): Promise<void> {
  try {
    const view = await getSettings();
    app.ui = view.ui;
    app.outcome = view.outcome;
    app.version = view.version;
    app.readOnly = view.outcome === "unavailable";
    setLang(view.resolvedLanguage);
  } catch (error) {
    // Show the interface with defaults, and never save over settings we couldn't read.
    app.loadError = String(error);
    app.readOnly = true;
    setLang(resolveLanguage(app.ui.language, navigator.language));
  }
  applyTheme(app.ui.theme);
}

/** Applies a change instantly, then saves it (no Save buttons). A failed save is rolled back. */
export async function updateUi(patch: Partial<UiSettings>): Promise<void> {
  const previous = app.ui;
  const ui = { ...previous, ...patch };
  app.ui = ui;
  applyTheme(ui.theme);
  if (app.readOnly) {
    setLang(resolveLanguage(ui.language, navigator.language));
    return;
  }
  try {
    setLang(await setUiSettings(ui));
    app.saveError = "";
  } catch (error) {
    app.ui = previous;
    applyTheme(previous.theme);
    app.saveError = String(error) === READ_ONLY ? "" : String(error);
  }
}

/** Switches tabs without touching the disk; the tab is remembered when the window closes. */
export function selectTab(tab: string): void {
  app.ui.lastTab = tab;
  if (!app.readOnly) void rememberTab(tab).catch(() => {});
}
