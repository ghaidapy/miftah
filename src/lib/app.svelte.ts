import { setLang } from "./i18n.svelte";
import { getSettings, setUiSettings, type SettingsView, type UiSettings } from "./ipc";
import { applyTheme } from "./theme";

/** App-wide state shared by the shell and the tabs. */
export const app = $state({
  ui: { language: "system", theme: "system", lastTab: "home" } as UiSettings,
  outcome: "loaded" as SettingsView["outcome"],
  version: "",
  saveError: "",
});

export async function loadApp(): Promise<void> {
  const view = await getSettings();
  app.ui = view.ui;
  app.outcome = view.outcome;
  app.version = view.version;
  setLang(view.resolvedLanguage);
  applyTheme(view.ui.theme);
}

/** Applies a change instantly, then saves it (F2: no Save buttons). */
export async function updateUi(patch: Partial<UiSettings>): Promise<void> {
  const ui = { ...app.ui, ...patch };
  app.ui = ui;
  applyTheme(ui.theme);
  try {
    setLang(await setUiSettings(ui));
    app.saveError = "";
  } catch (error) {
    app.saveError = String(error);
  }
}
