// The Words tab's data (FR-4): the word packs installed with Miftah and whether each is on.
// Outside Tauri (UI work in a browser) the two shipped packs stand in.
import { invoke, isTauri } from "@tauri-apps/api/core";

export interface PackSource {
  name: string;
  author: string;
  url: string;
  license: string;
}

export interface PackView {
  id: string;
  language: string;
  /** The pack's name in each interface language. */
  name: Record<string, string>;
  source: PackSource;
  enabled: boolean;
  /** How many words it knows, when its word file loaded. */
  words: number | null;
  problem: "missing" | "damaged" | null;
}

const source: PackSource = {
  name: "FrequencyWords (OpenSubtitles 2018)",
  author: "Hermit Dave",
  url: "https://github.com/hermitdave/FrequencyWords",
  license: "CC BY-SA 4.0",
};

let sample: PackView[] = [
  {
    id: "ar",
    language: "ar",
    name: { en: "Arabic", ar: "العربية" },
    source,
    enabled: true,
    words: 150000,
    problem: null,
  },
  {
    id: "en",
    language: "en",
    name: { en: "English", ar: "الإنجليزية" },
    source,
    enabled: true,
    words: 46839,
    problem: null,
  },
];

export async function getPacks(): Promise<PackView[]> {
  return isTauri() ? invoke<PackView[]>("get_packs") : sample;
}

export async function setPackEnabled(id: string, enabled: boolean): Promise<PackView[]> {
  if (isTauri()) return invoke<PackView[]>("set_pack_enabled", { id, enabled });
  sample = sample.map((pack) => (pack.id === id ? { ...pack, enabled } : pack));
  return sample;
}
