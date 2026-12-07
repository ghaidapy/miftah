// The Keyboard tab's data (FR-2): the two layouts Miftah converts between and what every key
// types in them. Outside Tauri (UI work in a browser) a US + Arabic 101 sample stands in.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { isolate } from "./bidi";

export type Layer = "normal" | "shift";

export interface InstalledLayout {
  id: string;
  name: string;
  locale: string;
}

export interface KeyView {
  normal: string;
  shift: string;
  editedNormal: boolean;
  editedShift: boolean;
}

export interface LayoutView {
  id: string;
  keys: Record<string, KeyView>;
}

export interface KeyboardView {
  status: "ready" | "needTwo" | "missing";
  installed: InstalledLayout[];
  chosen: [string, string] | null;
  layouts: [LayoutView, LayoutView] | null;
  rows: number[][];
  reviewed: boolean;
}

/** The keyboard part of a layout id (its KLID): US is the same keyboard under any language. */
export const klidOf = (id: string): string => id.split(":")[0] ?? id;

/** The extra key next to left Shift that only ISO keyboards have. */
export const ISO_KEY = 0x56;
const BACKSLASH_KEY = 0x2b;

async function sample(): Promise<KeyboardView> {
  return (await import("./keyboard.sample")).sampleKeyboard();
}

export async function getKeyboard(): Promise<KeyboardView> {
  return isTauri() ? invoke<KeyboardView>("get_keyboard") : sample();
}

export async function chooseLayout(slot: number, id: string): Promise<KeyboardView> {
  return isTauri() ? invoke<KeyboardView>("choose_layout", { slot, id }) : sample();
}

export async function setKey(
  slot: number,
  key: number,
  layer: Layer,
  text: string,
): Promise<KeyboardView> {
  return isTauri() ? invoke<KeyboardView>("set_key", { slot, key, layer, text }) : sample();
}

export async function resetKeyboard(): Promise<KeyboardView> {
  return isTauri() ? invoke<KeyboardView>("reset_keyboard") : sample();
}

export async function markKeyboardReviewed(): Promise<void> {
  if (isTauri()) await invoke("mark_keyboard_reviewed");
}

export async function openLanguageSettings(): Promise<void> {
  if (isTauri()) await invoke("open_language_settings");
}

export const keyText = (key: KeyView | undefined, layer: Layer): string =>
  (layer === "normal" ? key?.normal : key?.shift) ?? "";

export const isEdited = (key: KeyView | undefined, layer: Layer): boolean =>
  (layer === "normal" ? key?.editedNormal : key?.editedShift) ?? false;

const DOTTED_CIRCLE = String.fromCodePoint(0x25cc);

/** A lone combining mark (such as an Arabic diacritic) is drawn on a dotted circle, so it's
 * visible on a key cap. */
export const displayText = (text: string): string =>
  /^\p{Mn}$/u.test(text) ? DOTTED_CIRCLE + text : text;

/**
 * The rows to draw. ANSI keyboards have no ISO key, and Windows then makes it type the same as
 * Backslash; showing it would look like a duplicate, so it's hidden unless it differs.
 */
export function visibleRows(view: KeyboardView): number[][] {
  const layouts = view.layouts;
  const isoIsDuplicate =
    layouts !== null &&
    layouts.every((layout) => {
      const iso = layout.keys[ISO_KEY];
      const backslash = layout.keys[BACKSLASH_KEY];
      return iso?.normal === backslash?.normal && iso?.shift === backslash?.shift;
    });
  return view.rows.map((row) => row.filter((key) => !(key === ISO_KEY && isoIsDuplicate)));
}

/**
 * "Arabic (Egypt) – Arabic (101)", with the language named in the interface's language. Windows'
 * name keeps its own direction (S50): in Arabic, an English name keeps its closing bracket. The
 * language part is already in the interface's language, so the label starts with a letter, which
 * a select's type-ahead goes by.
 */
export function layoutLabel(layout: InstalledLayout, uiLang: string): string {
  let language = layout.locale;
  try {
    language = new Intl.DisplayNames([uiLang], { type: "language" }).of(layout.locale) ?? language;
  } catch {
    // Unknown tag: keep it as written.
  }
  return `${language} – ${isolate(layout.name)}`;
}
