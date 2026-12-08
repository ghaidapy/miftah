import { beforeEach, describe, expect, it, vi } from "vitest";

const ipc = vi.hoisted(() => {
  const loaded = () => ({
    ui: { language: "system", theme: "light", lastTab: "home" },
    outcome: "loaded",
    resolvedLanguage: "en",
    version: "test",
    keyboardReviewed: true,
    keyboardStatus: "ready",
    shortcut: {
      keys: ["Ctrl", "Alt", "Space"],
      registered: true,
      defaultKeys: ["Ctrl", "Alt", "Space"],
    },
    paused: false,
    auto: { enabled: false, shortest: 2, capsLockPause: true, passwordPause: true },
    startWithWindows: true,
    updates: { automatic: true },
    update: { kind: "idle" } as { kind: string; version?: string },
  });
  return {
    loaded,
    getSettings: vi.fn(async () => loaded()),
    setUiSettings: vi.fn(),
    rememberTab: vi.fn(async () => {}),
    takeNotice: vi.fn(async (): Promise<string | null> => null),
    listenForNotices: vi.fn(async () => {}),
    listenForState: vi.fn<(onChange: () => void) => Promise<void>>(async () => {}),
    setPaused: vi.fn(async () => loaded().shortcut),
    setStartWithWindows: vi.fn(async (on: boolean) => on),
    setUpdateSettings: vi.fn(async (updates: { automatic: boolean }) => updates),
    checkForUpdates: vi.fn(async () => {}),
    restartToUpdate: vi.fn(async () => {}),
    setAutoSettings: vi.fn(
      async (auto: {
        enabled: boolean;
        shortest: number;
        capsLockPause: boolean;
        passwordPause: boolean;
      }) => auto,
    ),
  };
});

vi.mock("./ipc", () => ({
  DEFAULT_UI: { language: "system", theme: "system", lastTab: "home" },
  getSettings: ipc.getSettings,
  setUiSettings: ipc.setUiSettings,
  rememberTab: ipc.rememberTab,
  takeNotice: ipc.takeNotice,
  listenForNotices: ipc.listenForNotices,
  listenForState: ipc.listenForState,
  setPaused: ipc.setPaused,
  setStartWithWindows: ipc.setStartWithWindows,
  setUpdateSettings: ipc.setUpdateSettings,
  checkForUpdates: ipc.checkForUpdates,
  restartToUpdate: ipc.restartToUpdate,
  setAutoSettings: ipc.setAutoSettings,
}));
vi.mock("./i18n.svelte", () => ({
  setLang: vi.fn(),
  resolveLanguage: () => "en",
  t: (key: string) => key,
}));
vi.mock("./theme", () => ({ applyTheme: vi.fn() }));

const {
  app,
  checkNow,
  chooseAuto,
  loadApp,
  restartNow,
  selectTab,
  setAuto,
  setAutoUpdates,
  setOn,
  setStartup,
  updateUi,
} = await import("./app.svelte");

beforeEach(async () => {
  ipc.setUiSettings.mockReset();
  ipc.getSettings.mockImplementation(async () => ipc.loaded());
  app.saveError = "";
  await loadApp();
});

describe("loadApp", () => {
  it("s02_opens_on_home_while_the_check_your_keys_prompt_is_pending", async () => {
    ipc.getSettings.mockImplementation(async () => ({
      ...ipc.loaded(),
      ui: { language: "system", theme: "light", lastTab: "keyboard" },
      keyboardReviewed: false,
    }));
    await loadApp();
    expect(app.ui.lastTab).toBe("home");
  });

  it("opens on the last tab once the keys have been checked", async () => {
    ipc.getSettings.mockImplementation(async () => ({
      ...ipc.loaded(),
      ui: { language: "system", theme: "light", lastTab: "keyboard" },
    }));
    await loadApp();
    expect(app.ui.lastTab).toBe("keyboard");
  });

  it("s20_shows_a_notice_the_shortcut_left_for_the_window", async () => {
    app.notice = null;
    ipc.takeNotice.mockResolvedValueOnce("selectFirst");
    await loadApp();
    expect(app.notice).toBe("selectFirst");
    expect(app.shortcut.keys).toEqual(["Ctrl", "Alt", "Space"]);
  });
});

describe("updateUi", () => {
  it("undoes only the setting whose save failed", async () => {
    ipc.setUiSettings.mockRejectedValueOnce(new Error("file locked"));
    await updateUi({ theme: "dark" });
    expect(app.ui.theme).toBe("light");
    expect(app.ui.language).toBe("system");
    expect(app.saveError).toContain("file locked");
  });

  it("keeps the screen in line with what was saved when overlapping saves partly fail", async () => {
    ipc.setUiSettings.mockRejectedValueOnce(new Error("file locked")).mockResolvedValueOnce("en");
    await Promise.all([updateUi({ language: "ar" }), updateUi({ theme: "dark" })]);
    expect(app.ui.language).toBe("system");
    expect(app.ui.theme).toBe("dark");
    expect(app.saveError, "the failure stays visible after the later save").toContain(
      "file locked",
    );
    expect(ipc.setUiSettings).toHaveBeenLastCalledWith(
      expect.objectContaining({ language: "system", theme: "dark" }),
    );
  });

  it("never moves the user to another tab when rolling back", async () => {
    ipc.setUiSettings.mockRejectedValueOnce(new Error("file locked"));
    const pending = updateUi({ language: "ar" });
    selectTab("words");
    await pending;
    expect(app.ui.lastTab).toBe("words");
  });

  it("s37_turning_miftah_off_and_on_follows_the_app", async () => {
    await setOn(false);
    expect(ipc.setPaused).toHaveBeenLastCalledWith(true);
    expect(app.paused).toBe(true);
    await setOn(true);
    expect(ipc.setPaused).toHaveBeenLastCalledWith(false);
    expect(app.paused).toBe(false);
  });

  it("s38_the_window_follows_pause_from_the_tray", async () => {
    await loadApp();
    const onChange = ipc.listenForState.mock.calls.at(-1)?.[0];
    expect(onChange).toBeTypeOf("function");
    ipc.getSettings.mockResolvedValueOnce({ ...ipc.loaded(), paused: true });
    onChange?.();
    await vi.waitFor(() => expect(app.paused).toBe(true));
  });

  it("s40_auto_mode_is_off_by_default_and_turns_on", async () => {
    await loadApp();
    expect(app.auto.enabled).toBe(false);
    await setAuto({ enabled: true });
    expect(ipc.setAutoSettings).toHaveBeenLastCalledWith({
      enabled: true,
      shortest: 2,
      capsLockPause: true,
      passwordPause: true,
    });
    expect(app.auto.enabled).toBe(true);
    await setAuto({ enabled: false });
    expect(app.auto.enabled).toBe(false);
  });

  it("s39_the_caps_lock_pause_is_on_by_default_and_turns_off", async () => {
    await loadApp();
    expect(app.auto.capsLockPause).toBe(true);
    await setAuto({ capsLockPause: false });
    expect(ipc.setAutoSettings).toHaveBeenLastCalledWith({
      enabled: false,
      shortest: 2,
      capsLockPause: false,
      passwordPause: true,
    });
    expect(app.auto.capsLockPause).toBe(false);
  });

  it("s45_the_password_pause_is_on_by_default_and_turns_off", async () => {
    await loadApp();
    expect(app.auto.passwordPause).toBe(true);
    await setAuto({ passwordPause: false });
    expect(ipc.setAutoSettings).toHaveBeenLastCalledWith({
      enabled: false,
      shortest: 2,
      capsLockPause: true,
      passwordPause: false,
    });
    expect(app.auto.passwordPause).toBe(false);
  });

  it("a refused Auto mode choice shows the stored one again and says so", async () => {
    await loadApp();
    ipc.setAutoSettings.mockRejectedValueOnce(new Error("disk full"));
    const select = { value: "auto" };
    await chooseAuto(select, { enabled: true }, (auto) => (auto.enabled ? "auto" : "manual"));
    expect(select.value).toBe("manual");
    expect(app.auto.enabled).toBe(false);
    expect(app.saveError).toContain("disk full");

    await chooseAuto(select, { shortest: 3 }, (auto) => String(auto.shortest));
    expect(select.value).toBe("3");
  });

  it("quick Auto mode changes build on each other", async () => {
    await loadApp();
    ipc.setAutoSettings.mockClear();
    let release = () => {};
    ipc.setAutoSettings.mockImplementationOnce(
      (auto) =>
        new Promise((resolve) => {
          release = () => resolve(auto);
        }),
    );
    const first = setAuto({ enabled: true });
    const second = setAuto({ capsLockPause: false });
    await vi.waitFor(() => expect(ipc.setAutoSettings).toHaveBeenCalledTimes(1));
    release();
    await Promise.all([first, second]);
    const both = { enabled: true, shortest: 2, capsLockPause: false, passwordPause: true };
    expect(ipc.setAutoSettings).toHaveBeenLastCalledWith(both);
    expect(app.auto).toEqual(both);
  });

  it("a failed switch keeps the state and says so", async () => {
    ipc.setPaused.mockRejectedValueOnce(new Error("disk full"));
    await setOn(false);
    expect(app.paused).toBe(false);
    expect(app.saveError).toContain("disk full");
  });
});

describe("start with Windows (S73)", () => {
  it("s73_start_with_windows_shows_what_windows_has_and_turns_off", async () => {
    expect(app.startWithWindows).toBe(true);
    await setStartup(false);
    expect(ipc.setStartWithWindows).toHaveBeenLastCalledWith(false);
    expect(app.startWithWindows).toBe(false);
    // Windows refused: the switch shows what it still is, and says so in the interface's words.
    ipc.setStartWithWindows.mockRejectedValueOnce(new Error("refused"));
    await setStartup(true);
    expect(app.startWithWindows).toBe(false);
    expect(app.saveError).toBe("general.startWithWindows.refused");
  });
});

describe("updates (F11)", () => {
  it("s63_automatic_update_checks_are_on_and_turn_off", async () => {
    expect(app.updates.automatic).toBe(true);
    await setAutoUpdates(false);
    expect(ipc.setUpdateSettings).toHaveBeenLastCalledWith({ automatic: false });
    expect(app.updates.automatic).toBe(false);
  });

  it("s70_check_now_shows_the_check_then_the_newer_version_and_restart", async () => {
    ipc.getSettings.mockResolvedValueOnce({ ...ipc.loaded(), update: { kind: "checking" } });
    await checkNow();
    expect(ipc.checkForUpdates).toHaveBeenCalled();
    expect(app.update.kind).toBe("checking");
    // The app finds a newer version and says so.
    await loadApp();
    const onChange = ipc.listenForState.mock.calls.at(-1)?.[0];
    const available = { kind: "available", version: "0.1.1" };
    ipc.getSettings.mockResolvedValueOnce({ ...ipc.loaded(), update: available });
    onChange?.();
    await vi.waitFor(() => expect(app.update).toEqual(available));
    // Restart to update: it downloads, then this copy exits.
    const installing = { kind: "installing", version: "0.1.1" };
    ipc.getSettings.mockResolvedValueOnce({ ...ipc.loaded(), update: installing });
    await restartNow();
    expect(ipc.restartToUpdate).toHaveBeenCalled();
    expect(app.update).toEqual(installing);
  });

  it("s80_a_state_change_as_the_window_loads_keeps_the_settings_notice", async () => {
    ipc.getSettings.mockClear();
    ipc.getSettings.mockResolvedValueOnce({ ...ipc.loaded(), outcome: "recovered" });
    // A state change (an update check ending) arrives the moment the window listens.
    ipc.listenForState.mockImplementationOnce(async (onChange) => onChange());
    await loadApp();
    await vi.waitFor(() => expect(ipc.getSettings).toHaveBeenCalledTimes(3));
    expect(app.outcome).toBe("recovered");
  });

  it("s71_after_restart_the_window_shows_the_failed_install_the_app_reports", async () => {
    const failed = { kind: "installFailed", version: "0.1.1" };
    ipc.getSettings.mockResolvedValueOnce({ ...ipc.loaded(), update: failed });
    await restartNow();
    expect(app.update).toEqual(failed);
  });

  it("s70_a_check_that_ends_while_the_window_loads_is_still_seen", async () => {
    const available = { kind: "available", version: "0.1.1" };
    // The window reads "checking" and a recovered settings file; the check ends before it listens.
    ipc.getSettings
      .mockResolvedValueOnce({
        ...ipc.loaded(),
        outcome: "recovered",
        update: { kind: "checking" },
      })
      .mockResolvedValueOnce({ ...ipc.loaded(), update: available });
    await loadApp();
    expect(app.update).toEqual(available);
    // Only the first read reports the recovery, and the second doesn't hide it (S80).
    expect(app.outcome).toBe("recovered");
    const listened = ipc.listenForState.mock.invocationCallOrder.at(-1) ?? Infinity;
    const reread = ipc.getSettings.mock.invocationCallOrder.at(-1) ?? -Infinity;
    expect(listened).toBeLessThan(reread);
  });

  it("f11_a_check_that_cant_start_says_it_failed", async () => {
    ipc.checkForUpdates.mockRejectedValueOnce(new Error("offline"));
    await checkNow();
    expect(app.update.kind).toBe("failed");
  });
});
