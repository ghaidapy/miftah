<script lang="ts">
  import { convertText } from "../lib/convert";
  import { t } from "../lib/i18n.svelte";

  // Type or paste text typed in the wrong layout and see it converted as you type (FR-3).
  let input = $state("");
  let output = $state("");
  let error = $state("");
  let copied = $state(false);
  let latest = 0;

  function errorText(code: string): string {
    const key = `keyboard.errors.${code}`;
    const text = t(key);
    return text === key ? code : text;
  }

  async function update() {
    const id = ++latest;
    if (input === "") {
      output = "";
      error = "";
      return;
    }
    try {
      const result = await convertText(input);
      if (id !== latest) return;
      output = result.text;
      error = "";
    } catch (failure) {
      if (id !== latest) return;
      // Never leave an older result on screen (or for Copy) next to the error.
      output = "";
      error = errorText(String(failure));
    }
  }

  async function copy() {
    try {
      await navigator.clipboard.writeText(output);
      copied = true;
      setTimeout(() => (copied = false), 1200);
    } catch {
      // The clipboard refused; the result stays selectable.
    }
  }
</script>

<section class="try">
  <label class="label" for="try-input">{t("home.tryIt.label")}</label>
  <div class="panes">
    <textarea
      id="try-input"
      rows="3"
      dir="auto"
      spellcheck="false"
      placeholder={t("home.tryIt.placeholder")}
      bind:value={input}
      oninput={update}></textarea>
    <div class="result">
      <output for="try-input" dir="auto" aria-live="polite" aria-label={t("home.tryIt.result")}>
        {output}
      </output>
      <button type="button" class="button" disabled={output === ""} onclick={copy}>
        {copied ? t("home.tryIt.copied") : t("home.tryIt.copy")}
      </button>
    </div>
  </div>
  {#if error}
    <p class="notice" role="alert">{error}</p>
  {/if}
</section>

<style>
  .try {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-block: 12px;
    padding-inline: 14px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .label {
    font-weight: 600;
  }

  .panes {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  textarea,
  .result {
    flex: 1 1 200px;
    min-inline-size: 0;
  }

  textarea {
    padding-block: 6px;
    padding-inline: 8px;
    font-family: var(--font-latin);
    font-size: 15px;
    resize: block;
    background: var(--bg);
    border: 1px solid var(--control-border);
    border-radius: 4px;
  }

  .result {
    display: flex;
    flex-direction: column;
    gap: 6px;
    align-items: flex-start;
  }

  output {
    inline-size: 100%;
    min-block-size: 3.2em;
    padding-block: 6px;
    padding-inline: 8px;
    font-family: var(--font-latin);
    font-size: 15px;
    overflow-wrap: anywhere;
    white-space: pre-wrap;
    background: var(--bg);
    border: 1px dashed var(--border);
    border-radius: 4px;
  }

  .button:disabled {
    cursor: default;
    opacity: 0.5;
  }
</style>
