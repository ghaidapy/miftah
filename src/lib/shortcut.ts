// How the conversion shortcut is written in the interface (FR-5.1).
import { t } from "./i18n.svelte";

/** A key's name in the current language (Space is مسافة in Arabic; Ctrl stays Ctrl). */
export const keyName = (key: string): string => {
  const name = t(`shortcut.keys.${key}`);
  return name === `shortcut.keys.${key}` ? key : name;
};

// Unicode left-to-right isolate and its end: keeps "Ctrl+Alt+مسافة" in key order inside an
// Arabic sentence, like <bdi> does in markup.
const ISOLATE_LTR = String.fromCodePoint(0x2066);
const END_ISOLATE = String.fromCodePoint(0x2069);

/** The whole shortcut as text, for sentences: Ctrl+Alt+Space. */
export const shortcutText = (keys: string[]): string =>
  ISOLATE_LTR + keys.map(keyName).join("+") + END_ISOLATE;
