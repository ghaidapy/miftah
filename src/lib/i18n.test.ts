import { describe, expect, it } from "vitest";
import { formatNumber, resolveLanguage, t } from "./i18n.svelte";

describe("resolveLanguage", () => {
  it("uses an explicit choice regardless of the system", () => {
    expect(resolveLanguage("en", "ar-SA")).toBe("en");
    expect(resolveLanguage("ar", "en-US")).toBe("ar");
  });

  it("s52_system_follows_the_display_language", () => {
    expect(resolveLanguage("system", "ar-EG")).toBe("ar");
    expect(resolveLanguage("system", "AR")).toBe("ar");
    expect(resolveLanguage("system", "en-GB")).toBe("en");
    expect(resolveLanguage("system", "fr-FR")).toBe("en");
    expect(resolveLanguage("system", undefined)).toBe("en");
  });
});

describe("t", () => {
  it("looks up dotted keys", () => {
    expect(t("tabs.general")).toBe("General");
  });

  it("fills placeholders and leaves unknown ones visible", () => {
    expect(t("general.about.version", { version: "0.1.0" })).toBe("Version 0.1.0");
    expect(t("general.about.version")).toBe("Version {version}");
  });

  it("falls back to the key for missing strings", () => {
    expect(t("no.such.key")).toBe("no.such.key");
  });
});

describe("formatNumber", () => {
  it("s50_arabic_shows_arabic_indic_digits", () => {
    expect(formatNumber(150000, "ar")).toBe("١٥٠٬٠٠٠");
    expect(formatNumber(150000, "en")).toBe("150,000");
  });
});
