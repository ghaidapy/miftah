// How the conversion shortcut is written in the interface (FR-5.1).
import { t } from "./i18n.svelte";

/** A key's name in the current language (Space is مسافة in Arabic; Ctrl stays Ctrl). */
export const keyName = (key: string): string => {
  const name = t(`shortcut.keys.${key}`);
  return name === `shortcut.keys.${key}` ? key : name;
};

/** The whole shortcut as text, for sentences: Ctrl+Alt+Space. */
export const shortcutText = (keys: string[]): string => keys.map(keyName).join("+");
