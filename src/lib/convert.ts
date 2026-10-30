// Converting text to the other keyboard (FR-3), and the Convert tab's settings (FR-5.2). Outside
// the app (UI work in a plain browser) the text comes back unchanged and settings stay in memory.
import { invoke, isTauri } from "@tauri-apps/api/core";

export interface ConvertView {
  text: string;
  changed: boolean;
  /** The keyboard (layout id) the text was converted into. */
  target: string | null;
}

export async function convertText(text: string): Promise<ConvertView> {
  if (!isTauri()) return { text, changed: false, target: null };
  return invoke<ConvertView>("convert_text", { text });
}

export interface ConvertSettings {
  /** After the shortcut converts text, the app's keyboard switches to the result's language. */
  switchKeyboard: boolean;
  /** Numbers follow the converted text: 2026 ⇄ ٢٠٢٦ (FR-7). Off by default. */
  swapNumbers: boolean;
}

let sample: ConvertSettings = { switchKeyboard: true, swapNumbers: false };

export async function getConvertSettings(): Promise<ConvertSettings> {
  return isTauri() ? invoke<ConvertSettings>("get_convert_settings") : sample;
}

/** Saves the settings and returns them as stored. */
export async function setConvertSettings(convert: ConvertSettings): Promise<ConvertSettings> {
  if (isTauri()) return invoke<ConvertSettings>("set_convert_settings", { convert });
  sample = { ...convert };
  return sample;
}
