import { describe, expect, it } from "vitest";
import { keyFromCode, recordKey } from "./shortcut";

const press = (
  code: string,
  held: { ctrl?: boolean; alt?: boolean; shift?: boolean; win?: boolean } = {},
) =>
  recordKey({
    code,
    ctrlKey: held.ctrl ?? false,
    altKey: held.alt ?? false,
    shiftKey: held.shift ?? false,
    metaKey: held.win ?? false,
  });

describe("recording a shortcut", () => {
  it("s30 a key with modifiers completes the shortcut, by physical key", () => {
    expect(press("KeyK", { ctrl: true, shift: true })).toEqual({
      kind: "complete",
      keys: ["Ctrl", "Shift", "K"],
    });
    expect(press("Space", { ctrl: true, alt: true })).toEqual({
      kind: "complete",
      keys: ["Ctrl", "Alt", "Space"],
    });
    expect(press("Digit1", { win: true })).toEqual({ kind: "complete", keys: ["Win", "1"] });
  });

  it("s32 a key alone is still sent, for the app to refuse with its reason", () => {
    expect(press("KeyK")).toEqual({ kind: "complete", keys: ["K"] });
  });

  it("modifiers alone are only shown so far", () => {
    expect(press("ControlLeft", { ctrl: true })).toEqual({ kind: "partial", keys: ["Ctrl"] });
    expect(press("AltRight", { ctrl: true, alt: true })).toEqual({
      kind: "partial",
      keys: ["Ctrl", "Alt"],
    });
  });

  it("s33 Esc alone cancels; with a modifier it's part of a shortcut", () => {
    expect(press("Escape")).toEqual({ kind: "cancel" });
    expect(press("Escape", { ctrl: true })).toEqual({ kind: "complete", keys: ["Ctrl", "Escape"] });
  });

  it("names keys as the app does", () => {
    expect(keyFromCode("KeyA")).toBe("A");
    expect(keyFromCode("Digit0")).toBe("0");
    expect(keyFromCode("F5")).toBe("F5");
    expect(keyFromCode("ArrowUp")).toBe("ArrowUp");
    expect(keyFromCode("Keyboard")).toBe("Keyboard");
  });
});
