import { describe, expect, it } from "vitest";
import { nextTabIndex } from "./tabs";

describe("nextTabIndex (S55)", () => {
  it("moves with the arrows in reading direction and wraps around", () => {
    expect(nextTabIndex(0, "ArrowRight", 5, false)).toBe(1);
    expect(nextTabIndex(4, "ArrowRight", 5, false)).toBe(0);
    expect(nextTabIndex(0, "ArrowLeft", 5, false)).toBe(4);
  });

  it("reverses the arrows in Arabic, where the tab strip runs right to left", () => {
    expect(nextTabIndex(0, "ArrowLeft", 5, true)).toBe(1);
    expect(nextTabIndex(0, "ArrowRight", 5, true)).toBe(4);
  });

  it("jumps with Home and End and ignores other keys", () => {
    expect(nextTabIndex(3, "Home", 5, false)).toBe(0);
    expect(nextTabIndex(1, "End", 5, true)).toBe(4);
    expect(nextTabIndex(2, "Enter", 5, false)).toBeNull();
  });
});
