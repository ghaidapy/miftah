import { describe, expect, it } from "vitest";
import { addMyWord, getMyWords, removeMyWord } from "./myWords";

describe("My words outside the app", () => {
  it("adds once in any case and removes in any case", async () => {
    const start = (await getMyWords()).words.length;
    expect((await addMyWord("  Ghost ")).words.at(-1)).toBe("Ghost");
    expect((await addMyWord("ghost")).words.length).toBe(start + 1);
    expect((await removeMyWord("GHOST")).words.length).toBe(start);
  });

  it("rejects what the app rejects", async () => {
    await expect(addMyWord("   ")).rejects.toBe("emptyWord");
    await expect(addMyWord("two words")).rejects.toBe("wordHasSpace");
  });
});
