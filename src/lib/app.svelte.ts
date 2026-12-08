import { type Lang, resolveLanguage, setLang, t } from "./i18n.svelte";
import {
  DEFAULT_UI,
  getSettings,
  listenForNotices,
  listenForState,
  type AutoSettings,
  type UpdateSettings,
  type UpdateStatus,
  type Notice,
  rememberTab,
  setAutoSettings,
  setPaused,
  setStartWithWindows,
  setUpdateSettings,
  checkForUpdates,
  restartToUpdate,
  setUiSettings,
  type SettingsView,
  takeNotice,
  type UiSettings,
} from "./ipc";
import { applyTheme } from "./theme";

/** App-wide state shared by the shell and the tabs. */
export const app = $state({
  ui: { ...DEFAULT_UI } as UiSettings,
  outcome: "loaded" as SettingsView["outcome"],
  version: "",
  /** Home asks the user to check their keys until they've opened the Keyboard tab (S02). */
  keyboardReviewed: true,
  /** Home also flags keyboards that need attention: one missing or removed (S03, S81). */
  keyboardStatus: "ready" as SettingsView["keyboardStatus"],
  /** The settings file couldn't be read: changes last for this session but aren't saved. */
  readOnly: false,
  loadError: "",
  saveError: "",
  shortcut: {
    keys: ["Ctrl", "Alt", "Space"],
    registered: true,
    defaultKeys: ["Ctrl", "Alt", "Space"],
  } as SettingsView["shortcut"],
  /** Miftah is turned off (FR-6.2), from Home or the tray. */
  paused: false,
  /** Auto mode (FR-8.3). */
  auto: { enabled: false, shortest: 2, capsLockPause: true, passwordPause: true } as AutoSettings,
  /** Windows starts Miftah at sign-in (S73); on once the installer has run. */
  startWithWindows: false,
  /** Updates (FR-12.2): the setting, and where they stand. */
  updates: { automatic: true } as UpdateSettings,
  update: { kind: "idle" } as UpdateStatus,
  /** What the last press of the shortcut needs to tell the user, until dismissed. */
  notice: null as Notice | null,
});

/** Shows the app's waiting notice, if any: on load, and whenever the app signals a new one. */
async function showNotice(): Promise<void> {
  const notice = await takeNotice().catch(() => null);
  if (notice) app.notice = notice;
}

// The last settings the app confirmed, and their language: what a failed save falls back to.
let confirmed: UiSettings = { ...DEFAULT_UI };
let confirmedLang: Lang = "en";
// Saves run one after another, so a slow or failed save can't race a newer one.
let queue: Promise<void> = Promise.resolve();

export async function loadApp(): Promise<void> {
  try {
    const view = await getSettings();
    app.ui = view.ui;
    app.outcome = view.outcome;
    app.version = view.version;
    app.keyboardReviewed = view.keyboardReviewed;
    app.keyboardStatus = view.keyboardStatus;
    app.shortcut = view.shortcut;
    app.paused = view.paused;
    app.auto = view.auto;
    app.startWithWindows = view.startWithWindows;
    app.updates = view.updates;
    app.update = view.update;
    // While Home has a keyboard prompt, open on Home so it's seen, instead of the last tab
    // (which may be Keyboard itself, silently counting as checked). The saved tab is unchanged.
    if (!view.keyboardReviewed || view.keyboardStatus !== "ready") app.ui.lastTab = "home";
    app.readOnly = view.outcome === "unavailable";
    confirmed = { ...view.ui };
    confirmedLang = view.resolvedLanguage;
  } catch (error) {
    // The app can't be reached: show defaults and keep changes in this window only.
    app.loadError = String(error);
    app.readOnly = true;
    confirmedLang = resolveLanguage(app.ui.language, navigator.language);
  }
  setLang(confirmedLang);
  applyTheme(app.ui.theme);
  // Pause from the tray, and update checks, change what the window shows. Read once more after
  // listening: a change in between (an update check starts as the window opens, F11) is still
  // seen. Only the first read reports how settings loaded (a recovery is reported once).
  await listenForState(() => void refreshState()).catch(() => {});
  if (!app.loadError) await refreshState();
  // Listen first, then take: a notice sent in between is still picked up.
  await listenForNotices(() => void showNotice()).catch(() => {});
  await showNotice();
}

/** Reads what the app changed on its own: Miftah turned off or on from the tray. */
async function refreshState(): Promise<void> {
  const view = await getSettings().catch(() => null);
  if (!view) return;
  app.paused = view.paused;
  app.shortcut = view.shortcut;
  app.auto = view.auto;
  app.update = view.update;
}

/**
 * Changes Auto mode's settings; a failed save leaves them as they were and says so. It waits its
 * turn with the other saves, so a quick second change builds on what the first one stored.
 */
export function setAuto(patch: Partial<AutoSettings>): Promise<void> {
  queue = queue.then(async () => {
    try {
      app.auto = await setAutoSettings({ ...app.auto, ...patch });
      app.saveError = "";
    } catch (error) {
      app.saveError = String(error);
    }
  });
  return queue;
}

/**
 * Saves an Auto mode choice made in a `<select>`, then shows the stored value in it again: Svelte
 * redraws a select only when its value changes, and a refused choice changes nothing.
 */
export async function chooseAuto(
  select: { value: string },
  patch: Partial<AutoSettings>,
  shown: (auto: AutoSettings) => string,
): Promise<void> {
  await setAuto(patch);
  select.value = shown(app.auto);
}

/** Turns Miftah on or off (FR-6.2, S37). A failed save leaves it as it was and says so. */
export async function setOn(on: boolean): Promise<void> {
  try {
    app.shortcut = await setPaused(!on);
    app.paused = !on;
    app.saveError = "";
  } catch (error) {
    app.saveError = String(error);
  }
}

/** Turns Start with Windows on or off (S73). If Windows refuses, the switch shows what it is. */
export async function setStartup(on: boolean): Promise<void> {
  try {
    app.startWithWindows = await setStartWithWindows(on);
    app.saveError = "";
  } catch {
    app.saveError = t("general.startWithWindows.refused");
  }
}

/** Turns automatic update checks on or off (S63). A failed save leaves it as it was and says so. */
export async function setAutoUpdates(automatic: boolean): Promise<void> {
  try {
    app.updates = await setUpdateSettings({ ...app.updates, automatic });
    app.saveError = "";
  } catch (error) {
    app.saveError = String(error);
  }
}

/** Check now (F11): shows the check as the app has it; later changes come as state changes. */
export async function checkNow(): Promise<void> {
  try {
    await checkForUpdates();
    await refreshState();
  } catch {
    app.update = { kind: "failed" };
  }
}

/** Restart to update (S70): Miftah downloads it, closes and the new version starts (or says why not). */
export async function restartNow(): Promise<void> {
  await restartToUpdate().catch(() => {});
  await refreshState();
}

/** Applies a change instantly, then saves it (no Save buttons). A failed save undoes only it. */
export function updateUi(patch: Partial<UiSettings>): Promise<void> {
  // A new change clears an old error; a later successful save must not hide a fresh failure.
  app.saveError = "";
  app.ui = { ...app.ui, ...patch };
  applyTheme(app.ui.theme);
  if (app.loadError) {
    setLang(resolveLanguage(app.ui.language, navigator.language));
    return Promise.resolve();
  }
  queue = queue.then(() => persist(patch));
  return queue;
}

async function persist(patch: Partial<UiSettings>): Promise<void> {
  const ui = { ...app.ui };
  try {
    confirmedLang = await setUiSettings(ui);
    confirmed = ui;
  } catch (error) {
    // Revert only the settings this change touched, and only if nothing newer replaced them.
    const reverted = { ...app.ui };
    for (const key of Object.keys(patch) as (keyof UiSettings)[]) {
      if (app.ui[key] === patch[key]) Object.assign(reverted, { [key]: confirmed[key] });
    }
    app.ui = reverted;
    applyTheme(reverted.theme);
    app.saveError = String(error);
  }
  setLang(confirmedLang);
}

/** Switches tabs without touching the disk; the tab is remembered when the window closes. */
export function selectTab(tab: string): void {
  app.ui.lastTab = tab;
  if (!app.loadError) void rememberTab(tab).catch(() => {});
}
