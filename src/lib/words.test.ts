import { describe, expect, it } from "vitest";
import { getPacks, setPackEnabled } from "./words";

describe("word packs outside the app", () => {
  it("lists the shipped packs and turns one off and on", async () => {
    expect((await getPacks()).map((pack) => pack.id)).toEqual(["ar", "en"]);
    const off = await setPackEnabled("en", false);
    expect(off.find((pack) => pack.id === "en")?.enabled).toBe(false);
    expect(off.find((pack) => pack.id === "ar")?.enabled).toBe(true);
    const on = await setPackEnabled("en", true);
    expect(on.every((pack) => pack.enabled)).toBe(true);
  });
});
