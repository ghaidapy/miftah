import { describe, expect, it } from "vitest";
import { getConvertSettings, setConvertSettings } from "./convert";

describe("Convert tab settings outside the app", () => {
  it("s35 switches the keyboard by default, and the switch can be turned off and on", async () => {
    expect(await getConvertSettings()).toEqual({ switchKeyboard: true });
    expect(await setConvertSettings({ switchKeyboard: false })).toEqual({ switchKeyboard: false });
    expect(await getConvertSettings()).toEqual({ switchKeyboard: false });
    expect(await setConvertSettings({ switchKeyboard: true })).toEqual({ switchKeyboard: true });
  });
});
