import { describe, expect, it } from "vitest";
import { displayText, ISO_KEY, layoutLabel, visibleRows } from "./keyboard";
import { sampleKeyboard } from "./keyboard.sample";
import { SCAN_CODE_BY_CODE } from "./scancodes";

describe("visibleRows", () => {
  it("hides the ISO key when it only repeats Backslash (ANSI keyboards)", () => {
    const rows = visibleRows(sampleKeyboard());
    expect(rows.flat()).not.toContain(ISO_KEY);
    expect(rows.flat()).toHaveLength(47);
  });

  it("shows the ISO key when it types something of its own (for example AZERTY's < >)", () => {
    const view = sampleKeyboard();
    const iso = view.layouts?.[0].keys[ISO_KEY];
    if (iso) iso.normal = "<";
    expect(visibleRows(view).flat()).toContain(ISO_KEY);
  });
});

describe("displayText", () => {
  it("puts a lone Arabic diacritic on a dotted circle and leaves letters alone", () => {
    const fatha = String.fromCodePoint(0x064e);
    expect(displayText(fatha)).toBe(String.fromCodePoint(0x25cc) + fatha);
    expect(displayText("لا")).toBe("لا");
    expect(displayText("Q")).toBe("Q");
  });
});

describe("layoutLabel", () => {
  it("names the language in the interface's language, then the layout", () => {
    const layout = { id: "00000401:0c01", name: "Arabic (101)", locale: "ar-EG" };
    expect(layoutLabel(layout, "en")).toBe("Arabic (Egypt) – Arabic (101)");
    expect(layoutLabel(layout, "ar")).toMatch(/– Arabic \(101\)$/);
  });
});

describe("SCAN_CODE_BY_CODE", () => {
  it("covers every key on the template exactly once", () => {
    const mapped = Object.values(SCAN_CODE_BY_CODE).sort((a, b) => a - b);
    const template = sampleKeyboard()
      .rows.flat()
      .sort((a, b) => a - b);
    expect(mapped).toEqual(template);
  });
});
