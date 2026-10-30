// How the conversion shortcut is written in the interface (FR-5.1), and how Home records a new
// one from key presses (FR-6, F6).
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

/** What a key press means while recording: Esc alone cancels, modifiers alone are only shown so
 * far, and any other key completes the shortcut. */
export type Recorded =
  { kind: "cancel" } | { kind: "partial"; keys: string[] } | { kind: "complete"; keys: string[] };

const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "AltLeft",
  "AltRight",
  "ShiftLeft",
  "ShiftRight",
  "MetaLeft",
  "MetaRight",
  "OSLeft",
  "OSRight",
]);

/** A key as Home writes it: K for KeyK and 1 for Digit1; other keys keep the browser's name
 * (Space, F5, ArrowUp), which is also the app's. The physical key counts, not its letter, so a
 * shortcut is the same in every keyboard layout. */
export function keyFromCode(code: string): string {
  return /^(?:Key|Digit)(.)$/.exec(code)?.[1] ?? code;
}

type KeyState = Pick<KeyboardEvent, "code" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">;

export function recordKey(event: KeyState): Recorded {
  const modifiers: string[] = [];
  if (event.ctrlKey) modifiers.push("Ctrl");
  if (event.altKey) modifiers.push("Alt");
  if (event.shiftKey) modifiers.push("Shift");
  if (event.metaKey) modifiers.push("Win");
  if (event.code === "Escape" && modifiers.length === 0) return { kind: "cancel" };
  if (event.code === "" || MODIFIER_CODES.has(event.code)) {
    return { kind: "partial", keys: modifiers };
  }
  return { kind: "complete", keys: [...modifiers, keyFromCode(event.code)] };
}
