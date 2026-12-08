<script lang="ts">
  import close from "pixelarticons/svg/close.svg?raw";
  import { onMount, tick } from "svelte";
  import { formatNumber, t } from "../lib/i18n.svelte";
  import { addMyWord, getMyWords, type MyWordsView, removeMyWord } from "../lib/myWords";
  import SettingRow from "./SettingRow.svelte";

  // My words (FR-4.2): words Miftah never converts, shown as chips with an Add box.
  let view = $state<MyWordsView | null>(null);
  let draft = $state("");
  let error = $state("");
  let notice = $state("");
  /** Read out by screen readers after each change: what was added or removed. */
  let announcement = $state("");
  let input = $state<HTMLInputElement>();
  let list = $state<HTMLUListElement>();

  function errorText(code: string): string {
    const key = `myWords.errors.${code}`;
    const text = t(key, {
      max: formatNumber(code === "listFull" ? (view?.maxWords ?? 0) : (view?.maxWordChars ?? 0)),
    });
    return text === key ? t("myWords.errors.saveFailed", { reason: code }) : text;
  }

  let started = 0; // the last action started
  let shown = 0; // the action whose result is on screen

  /**
   * Each response is the whole list, so an older response never replaces a newer one. Returns the
   * new list, or null when the action failed or a newer one already answered.
   */
  async function run(action: () => Promise<MyWordsView>): Promise<MyWordsView | null> {
    const id = ++started;
    error = "";
    try {
      const next = await action();
      if (id < shown) return null;
      shown = id;
      view = next;
      // A recovery is reported once by the app; keep showing it until the tab is left.
      if (next.outcome === "recovered" || next.outcome === "unavailable") {
        notice = t(`myWords.notice.${next.outcome}`);
      }
      return next;
    } catch (failure) {
      if (id === started) error = errorText(String(failure));
      return null;
    }
  }

  onMount(() => void run(getMyWords));

  const listed = (words: string[] | undefined, word: string): boolean =>
    words?.some((other) => other.toLowerCase() === word.toLowerCase()) ?? false;

  /** Says what changed. Cleared first, so saying the same thing twice is still heard. */
  async function announce(text: string) {
    announcement = "";
    await tick();
    announcement = text;
  }

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const word = draft.trim();
    const already = listed(view?.words, word);
    const next = await run(() => addMyWord(word));
    if (!next) return;
    draft = "";
    await announce(t(already ? "myWords.already" : "myWords.added", { word }));
  }

  /** Removes a word and keeps focus in the list: on the next word's button, or the Add box. */
  async function remove(word: string, index: number) {
    const next = await run(() => removeMyWord(word));
    if (!next) return;
    await announce(t("myWords.removed", { word }));
    const buttons = list?.querySelectorAll<HTMLButtonElement>("button.remove") ?? [];
    const target = buttons[Math.min(index, buttons.length - 1)] ?? input;
    target?.focus();
  }
</script>

<SettingRow label={t("myWords.title")} description={t("myWords.hint")} labelId="my-words">
  {#snippet control()}
    <form class="add" onsubmit={add}>
      <input
        id="my-word"
        type="text"
        dir="auto"
        autocomplete="off"
        spellcheck="false"
        aria-label={t("myWords.label")}
        aria-describedby="my-words-description"
        placeholder={t("myWords.placeholder")}
        bind:value={draft}
        bind:this={input}
      />
      <button type="submit" class="button">{t("myWords.add")}</button>
    </form>
  {/snippet}
</SettingRow>

{#if notice}
  <p class="notice" role="status">{notice}</p>
{/if}
{#if error}
  <p class="notice" role="alert">{error}</p>
{/if}
<p class="announce" role="status">{announcement}</p>

<ul class="chips" aria-labelledby="my-words" bind:this={list}>
  {#each view?.words ?? [] as word, index (word)}
    <li class="chip">
      <bdi>{word}</bdi>
      <button
        type="button"
        class="remove"
        aria-label={t("myWords.remove", { word })}
        onclick={() => void remove(word, index)}
      >
        <!-- eslint-disable-next-line svelte/no-at-html-tags -- static SVG bundled from pixelarticons -->
        <span class="icon" aria-hidden="true">{@html close}</span>
      </button>
    </li>
  {:else}
    <li class="empty">{t("myWords.empty")}</li>
  {/each}
</ul>

<style>
  .add {
    display: flex;
    gap: 6px;
  }

  input {
    inline-size: 170px;
    padding-block: 4px;
    padding-inline: 8px;
    background: var(--bg);
    border: 1px solid var(--control-border);
    border-radius: 4px;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
    padding-block: 10px;
    padding-inline: 14px;
    list-style: none;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .chip {
    display: inline-flex;
    gap: 2px;
    align-items: center;
    padding-block: 0;
    padding-inline: 10px 0;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 999px;
  }

  .remove {
    display: grid;
    place-items: center;
    inline-size: 24px;
    block-size: 24px;
    padding: 0;
    color: var(--text-muted);
    cursor: pointer;
    background: transparent;
    border: 0;
    border-radius: 50%;
  }

  .remove:hover {
    color: var(--text);
    background: var(--surface-hover);
  }

  /* Pixel icons stay crisp only at their native 24 px: their pixels sit on odd offsets. */
  .icon :global(svg) {
    display: block;
    inline-size: 24px;
    block-size: 24px;
    shape-rendering: crispedges;
  }

  .empty {
    color: var(--text-muted);
  }

  /* Heard, not seen: the list itself shows the change. */
  .announce {
    position: absolute;
    inline-size: 1px;
    block-size: 1px;
    margin: -1px;
    padding: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
    border: 0;
  }
</style>
