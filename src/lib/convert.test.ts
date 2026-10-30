import { describe, expect, it } from "vitest";
import { getConvertSettings, setConvertSettings } from "./convert";

describe("Convert tab settings outside the app", () => {
  it("s35 switches the keyboard by default, and the switch can be turned off and on", async () => {
    expect(await getConvertSettings()).toEqual({ switchKeyboard: true, swapNumbers: false });
    const off = { switchKeyboard: false, swapNumbers: false };
    expect(await setConvertSettings(off)).toEqual(off);
    expect(await getConvertSettings()).toEqual(off);
    const on = { switchKeyboard: true, swapNumbers: false };
    expect(await setConvertSettings(on)).toEqual(on);
  });

  it("s17 numbers stay as typed by default; s18 swapping can be turned on", async () => {
    const settings = await getConvertSettings();
    expect(settings.swapNumbers).toBe(false);
    expect((await setConvertSettings({ ...settings, swapNumbers: true })).swapNumbers).toBe(true);
    expect((await setConvertSettings({ ...settings, swapNumbers: false })).swapNumbers).toBe(false);
  });
});
