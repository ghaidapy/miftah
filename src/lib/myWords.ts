// My words (FR-4.2): the user's own words that are never converted. Outside Tauri (UI work in a
// browser) a small in-memory list stands in.
import { invoke, isTauri } from "@tauri-apps/api/core";

export interface MyWordsView {
  words: string[];
  /** How the file loaded: a recovery is reported once; "unavailable" means changes aren't saved. */
  outcome: "loaded" | "firstRun" | "recovered" | "unavailable";
  maxWordChars: number;
  maxWords: number;
}

let sample: MyWordsView = {
  words: ["API", "Miftah", "مفتاح"],
  outcome: "loaded",
  maxWordChars: 40,
  maxWords: 1000,
};

const same = (a: string, b: string): boolean => a.toLowerCase() === b.toLowerCase();

export async function getMyWords(): Promise<MyWordsView> {
  return isTauri() ? invoke<MyWordsView>("get_my_words") : sample;
}

export async function addMyWord(word: string): Promise<MyWordsView> {
  if (isTauri()) return invoke<MyWordsView>("add_my_word", { word });
  const trimmed = word.trim();
  if (trimmed === "") throw "emptyWord";
  if (/\s/.test(trimmed)) throw "wordHasSpace";
  if (!sample.words.some((listed) => same(listed, trimmed))) {
    sample = { ...sample, words: [...sample.words, trimmed] };
  }
  return sample;
}

export async function removeMyWord(word: string): Promise<MyWordsView> {
  if (isTauri()) return invoke<MyWordsView>("remove_my_word", { word });
  sample = { ...sample, words: sample.words.filter((listed) => !same(listed, word)) };
  return sample;
}
