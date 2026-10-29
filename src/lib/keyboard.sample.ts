// A realistic US + Arabic 101 Keyboard tab for UI work in a plain browser. Loaded on demand, so
// it's a separate chunk the app itself never downloads.
import type { KeyboardView, KeyView } from "./keyboard";

// Scan code → [US normal, US shift, Arabic normal, Arabic shift], as Windows reports them.
const KEYS: [number, string, string, string, string][] = [
  [0x29, "`", "~", "ذ", "ّ"],
  [0x02, "1", "!", "1", "!"],
  [0x03, "2", "@", "2", "@"],
  [0x04, "3", "#", "3", "#"],
  [0x05, "4", "$", "4", "$"],
  [0x06, "5", "%", "5", "%"],
  [0x07, "6", "^", "6", "^"],
  [0x08, "7", "&", "7", "&"],
  [0x09, "8", "*", "8", "*"],
  [0x0a, "9", "(", "9", ")"],
  [0x0b, "0", ")", "0", "("],
  [0x0c, "-", "_", "-", "_"],
  [0x0d, "=", "+", "=", "+"],
  [0x10, "q", "Q", "ض", "َ"],
  [0x11, "w", "W", "ص", "ً"],
  [0x12, "e", "E", "ث", "ُ"],
  [0x13, "r", "R", "ق", "ٌ"],
  [0x14, "t", "T", "ف", "لإ"],
  [0x15, "y", "Y", "غ", "إ"],
  [0x16, "u", "U", "ع", "‘"],
  [0x17, "i", "I", "ه", "÷"],
  [0x18, "o", "O", "خ", "×"],
  [0x19, "p", "P", "ح", "؛"],
  [0x1a, "[", "{", "ج", "<"],
  [0x1b, "]", "}", "د", ">"],
  [0x2b, "\\", "|", "\\", "|"],
  [0x1e, "a", "A", "ش", "ِ"],
  [0x1f, "s", "S", "س", "ٍ"],
  [0x20, "d", "D", "ي", "]"],
  [0x21, "f", "F", "ب", "["],
  [0x22, "g", "G", "ل", "لأ"],
  [0x23, "h", "H", "ا", "أ"],
  [0x24, "j", "J", "ت", "ـ"],
  [0x25, "k", "K", "ن", "،"],
  [0x26, "l", "L", "م", "/"],
  [0x27, ";", ":", "ك", ":"],
  [0x28, "'", '"', "ط", '"'],
  [0x56, "\\", "|", "\\", "|"],
  [0x2c, "z", "Z", "ئ", "~"],
  [0x2d, "x", "X", "ء", "ْ"],
  [0x2e, "c", "C", "ؤ", "}"],
  [0x2f, "v", "V", "ر", "{"],
  [0x30, "b", "B", "لا", "لآ"],
  [0x31, "n", "N", "ى", "آ"],
  [0x32, "m", "M", "ة", "’"],
  [0x33, ",", "<", "و", ","],
  [0x34, ".", ">", "ز", "."],
  [0x35, "/", "?", "ظ", "؟"],
];

const key = (normal: string, shift: string): KeyView => ({
  normal,
  shift,
  editedNormal: false,
  editedShift: false,
});

export function sampleKeyboard(): KeyboardView {
  return {
    status: "ready",
    installed: [
      { id: "00000409:0409", name: "US", locale: "en-US" },
      { id: "00000401:0c01", name: "Arabic (101)", locale: "ar-EG" },
    ],
    chosen: ["00000409:0409", "00000401:0c01"],
    layouts: [
      {
        id: "00000409:0409",
        keys: Object.fromEntries(KEYS.map(([code, n, s]) => [code, key(n, s)])),
      },
      {
        id: "00000401:0c01",
        keys: Object.fromEntries(KEYS.map(([code, , , n, s]) => [code, key(n, s)])),
      },
    ],
    rows: [
      [0x29, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d],
      [0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x2b],
      [0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28],
      [0x56, 0x2c, 0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35],
    ],
    reviewed: false,
  };
}
