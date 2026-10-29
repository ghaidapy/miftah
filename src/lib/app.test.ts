import { beforeEach, describe, expect, it, vi } from "vitest";

const ipc = vi.hoisted(() => ({
  setUiSettings: vi.fn(),
  rememberTab: vi.fn(async () => {}),
}));

vi.mock("./ipc", () => ({
  DEFAULT_UI: { language: "system", theme: "system", lastTab: "home" },
  getSettings: async () => ({
    ui: { language: "system", theme: "light", lastTab: "home" },
    outcome: "loaded",
    resolvedLanguage: "en",
    version: "test",
    keyboardReviewed: true,
    keyboardStatus: "ready",
  }),
  setUiSettings: ipc.setUiSettings,
  rememberTab: ipc.rememberTab,
}));
vi.mock("./i18n.svelte", () => ({ setLang: vi.fn(), resolveLanguage: () => "en" }));
vi.mock("./theme", () => ({ applyTheme: vi.fn() }));

const { app, loadApp, selectTab, updateUi } = await import("./app.svelte");

beforeEach(async () => {
  ipc.setUiSettings.mockReset();
  app.saveError = "";
  await loadApp();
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
});
