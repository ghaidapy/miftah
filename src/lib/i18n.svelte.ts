import ar from "../locales/ar.json";
import en from "../locales/en.json";
import { isolate } from "./bidi";

export type Lang = "en" | "ar";
export type LanguageSetting = "system" | Lang;

type Tree = { [key: string]: string | Tree };
const tables: Record<Lang, Tree> = { en, ar };

let current = $state<Lang>("en");

/** "System" follows the display language: Arabic for any `ar` locale, otherwise English. */
export function resolveLanguage(setting: LanguageSetting, systemLocale: string | undefined): Lang {
  if (setting !== "system") return setting;
  return systemLocale?.toLowerCase().startsWith("ar") ? "ar" : "en";
}

function lookup(lang: Lang, key: string): string | undefined {
  let node: string | Tree | undefined = tables[lang];
  for (const part of key.split(".")) {
    if (typeof node !== "object") return undefined;
    node = node[part];
  }
  return typeof node === "string" ? node : undefined;
}

/**
 * Text for a dotted key in the current language, falling back to English, with `{name}` filled.
 * Each value keeps its own direction (`isolate`).
 */
export function t(key: string, vars: Record<string, string> = {}): string {
  const text = lookup(current, key) ?? lookup("en", key) ?? key;
  return text.replace(/\{(\w+)\}/g, (placeholder, name: string) => {
    const value = vars[name];
    return value === undefined ? placeholder : isolate(value);
  });
}

export const currentLang = (): Lang => current;

/**
 * A number in the digits the language's locale file names (`format.numberingSystem`): ١٥٠٬٠٠٠ in
 * Arabic. Text a key types is never formatted, so the Keyboard tab shows exactly what it types.
 */
export function formatNumber(value: number, lang: Lang = current): string {
  const digits = lookup(lang, "format.numberingSystem") ?? "latn";
  return new Intl.NumberFormat(`${lang}-u-nu-${digits}`).format(value);
}

/** Switches the interface language; Arabic mirrors the whole layout (F10). */
export function setLang(next: Lang): void {
  current = next;
  document.documentElement.lang = next;
  document.documentElement.dir = next === "ar" ? "rtl" : "ltr";
}
