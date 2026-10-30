<script lang="ts">
  import close from "pixelarticons/svg/close.svg?raw";
  import { onMount } from "svelte";
  import { formatNumber, t } from "../lib/i18n.svelte";
  import { addMyWord, getMyWords, type MyWordsView, removeMyWord } from "../lib/myWords";
  import SettingRow from "./SettingRow.svelte";

  // My words (FR-4.2): words Miftah never converts, shown as chips with an Add box.
  let view = $state<MyWordsView | null>(null);
  let draft = $state("");
  let error = $state("");
  let notice = $state("");

  function errorText(code: string): string {
    const key = `myWords.errors.${code}`;
    const text = t(key, {
      max: formatNumber(code === "listFull" ? (view?.maxWords ?? 0) : (view?.maxWordChars ?? 0)),
    });
    return text === key ? t("notice.saveFailed", { reason: code }) : text;
  }

  let started = 0; // the last action started
  let shown = 0; // the action whose result is on screen

  /** Each response is the whole list, so an older response never replaces a newer one. */
  async function run(action: () => Promise<MyWordsView>): Promise<boolean> {
    const id = ++started;
    error = "";
    try {
      const next = await action();
      if (id < shown) return true;
      shown = id;
      view = next;
      // A recovery is reported once by the app; keep showing it until the tab is left.
      if (next.outcome === "recovered" || next.outcome === "unavailable") {
        notice = t(`myWords.notice.${next.outcome}`);
      }
      return true;
    } catch (failure) {
      if (id === started) error = errorText(String(failure));
      return false;
    }
  }

  onMount(() => void run(getMyWords));

  async function add(event: SubmitEvent) {
    event.preventDefault();
    const word = draft;
    if (await run(() => addMyWord(word))) draft = "";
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
        maxlength={view?.maxWordChars}
        bind:value={draft}
      />
      <button type="submit" class="button">{t("myWords.add")}</button>
    </form>
  {/snippet}
</SettingRow>

{#if notice}
  <p class="notice">{notice}</p>
{/if}
{#if error}
  <p class="notice" role="alert">{error}</p>
{/if}

<ul class="chips" aria-labelledby="my-words">
  {#each view?.words ?? [] as word (word)}
    <li class="chip">
      <bdi>{word}</bdi>
      <button
        type="button"
        class="remove"
        aria-label={t("myWords.remove", { word })}
        onclick={() => void run(() => removeMyWord(word))}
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
    border: 1px solid var(--border);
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
</style>
