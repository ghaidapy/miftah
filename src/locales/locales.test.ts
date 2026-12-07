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

  it("s57_no_component_writes_interface_text_itself", () => {
    // Every word the window shows comes from the locale files: text between tags and the
    // attributes people see or hear are expressions, never written out.
    const components = import.meta.glob("../**/*.svelte", {
      query: "?raw",
      import: "default",
      eager: true,
    });
    expect(Object.keys(components).length).toBeGreaterThan(5);
    for (const [file, source] of Object.entries(components) as [string, string][]) {
      const markup = source
        .replace(/<script[\s\S]*?<\/script>/g, "")
        .replace(/<style[\s\S]*?<\/style>/g, "")
        .replace(/<!--[\s\S]*?-->/g, "");
      // An attribute shown or read aloud, written out in either quotes (not `subtitle=` and the
      // like, nor `aria-labelledby`, which names an element).
      const shown = markup.match(
        /(?<![\w-])(?:aria-label|aria-description|title|placeholder|alt|label)=(?:"[^"{]*\p{L}[^"]*"|'[^'{]*\p{L}[^']*')/gu,
      );
      expect(shown, file).toBeNull();
      // Expressions nest (`{t(`notice.${kind}`)}`): take the innermost out until none are left.
      let outside = markup;
      while (/\{[^{}]*\}/.test(outside)) outside = outside.replace(/\{[^{}]*\}/g, "");
      const text = outside
        .replace(/<[^>]*>/g, "")
        .replace(/&#?\w+;/g, "") // entities, such as &nbsp;
        .match(/\p{L}+/gu);
      expect(text, file).toBeNull();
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
