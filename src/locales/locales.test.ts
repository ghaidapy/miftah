import { describe, expect, it } from "vitest";
import ar from "./ar.json";
import en from "./en.json";

type Tree = { [key: string]: string | Tree };

function entries(tree: Tree, prefix = ""): [string, string][] {
  return Object.entries(tree).flatMap(([key, value]) =>
    typeof value === "string" ? [[prefix + key, value]] : entries(value, `${prefix}${key}.`),
  );
}

const keys = (tree: Tree) =>
  entries(tree)
    .map(([key]) => key)
    .sort();

describe("locales (S57)", () => {
  it("ar.json has exactly the keys of en.json", () => {
    expect(keys(ar)).toEqual(keys(en));
  });

  it("has no empty strings", () => {
    for (const [key, value] of [...entries(en), ...entries(ar)]) {
      expect(value.trim(), key).not.toBe("");
    }
  });

  it("names a numbering system the browser knows (S50)", () => {
    for (const [lang, table] of [
      ["en", en],
      ["ar", ar],
    ] as const) {
      const digits = table.format.numberingSystem;
      const resolved = new Intl.NumberFormat(`${lang}-u-nu-${digits}`).resolvedOptions();
      expect(resolved.numberingSystem, lang).toBe(digits);
    }
  });
});
