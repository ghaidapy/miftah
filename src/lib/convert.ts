// Converting text to the other keyboard (FR-3). Outside the app (UI work in a plain browser)
// the text comes back unchanged.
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
