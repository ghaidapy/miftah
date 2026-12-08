<script lang="ts">
  import { onMount } from "svelte";
  import SettingRow from "../components/SettingRow.svelte";
  import { app } from "../lib/app.svelte";
  import { currentLang, t } from "../lib/i18n.svelte";
  import {
    chooseLayout,
    displayText,
    getKeyboard,
    isEdited,
    type KeyboardView,
    keyText,
    klidOf,
    type Layer,
    layoutLabel,
    markKeyboardReviewed,
    openLanguageSettings,
    resetKeyboard,
    setKey,
    visibleRows,
  } from "../lib/keyboard";
  import { SCAN_CODE_BY_CODE } from "../lib/scancodes";

  let view = $state<KeyboardView | null>(null);
  let layer = $state<Layer>("normal");
  let error = $state("");
  let lit = $state<number | null>(null);
  let litTimer: ReturnType<typeof setTimeout> | undefined;

  const rows = $derived(view ? visibleRows(view) : []);
  const slots = [0, 1] as const;
  // Each row starts a little further right, like a real keyboard (it stays left-to-right in
  // Arabic: the template shows physical keys, not text).
  const rowOffsets = [0, 20, 30, 50];

  function errorText(code: string): string {
    const key = `keyboard.errors.${code}`;
    const text = t(key);
    return text === key ? t("notice.saveFailed", { reason: code }) : text;
  }

  let started = 0; // the last action started
  let shown = 0; // the action whose result is on screen

  /**
   * Runs a keyboard action. Each response is a full snapshot, so any response newer than the one
   * on screen is shown and an older one is ignored; a new action clears the old error. If the
   * action fails, `restore` puts the control back to the stored value, so the screen never shows
   * an unsaved edit.
   */
  async function run(action: () => Promise<KeyboardView>, restore?: () => void): Promise<void> {
    const id = ++started;
    error = "";
    try {
      const next = await action();
      if (id < shown) return;
      shown = id;
      view = next;
      app.keyboardStatus = next.status;
    } catch (failure) {
      restore?.();
      if (id === started) error = errorText(String(failure));
    }
  }

  function editKey(input: HTMLInputElement, slot: 0 | 1, key: number) {
    const saved = keyText(view?.layouts?.[slot].keys[key], layer);
    void run(
      () => setKey(slot, key, layer, input.value),
      () => (input.value = saved),
    );
  }

  function choose(select: HTMLSelectElement, slot: 0 | 1) {
    // Same rule as the select's value: a removed layout shows the "Choose a keyboard" placeholder.
    const chosen = view?.chosen?.[slot] ?? "";
    const saved = view?.installed.some((layout) => layout.id === chosen) ? chosen : "";
    void run(
      () => chooseLayout(slot, select.value),
      () => (select.value = saved),
    );
  }

  onMount(() => {
    void run(getKeyboard);
    if (!app.keyboardReviewed) {
      app.keyboardReviewed = true;
      void markKeyboardReviewed().catch(() => {});
    }
  });

  function layoutName(id: string | undefined): string {
    return view?.installed.find((layout) => layout.id === id)?.name ?? "";
  }

  function onTry(event: KeyboardEvent) {
    const key = SCAN_CODE_BY_CODE[event.code];
    if (key === undefined) return;
    lit = key;
    clearTimeout(litTimer);
    litTimer = setTimeout(() => (lit = null), 450);
  }
</script>

{#if error}
  <p class="notice" role="alert">{error}</p>
{/if}

{#if view?.status === "needTwo"}
  <SettingRow label={t("keyboard.needTwo.title")} description={t("keyboard.needTwo.text")}>
    {#snippet control()}
      <span class="actions">
        <button type="button" class="button accent" onclick={() => void openLanguageSettings()}>
          {t("keyboard.needTwo.open")}
        </button>
        <button type="button" class="button" onclick={() => run(getKeyboard)}>
          {t("keyboard.needTwo.retry")}
        </button>
      </span>
    {/snippet}
  </SettingRow>
{:else if view}
  {@const current = view}
  {#if current.status === "missing"}
    <p class="notice" role="status">{t("keyboard.missing")}</p>
  {/if}

  <SettingRow label={t("keyboard.title")} description={t("keyboard.hint")} />

  <div class="toolbar">
    {#each slots as slot (slot)}
      {@const chosen = current.chosen?.[slot] ?? ""}
      <select
        class="layout"
        class:second={slot === 1}
        aria-label={t(slot === 0 ? "keyboard.first" : "keyboard.second")}
        value={current.installed.some((layout) => layout.id === chosen) ? chosen : ""}
        onchange={(event) => choose(event.currentTarget, slot)}
      >
        <option value="" disabled>{t("keyboard.choose")}</option>
        {#each current.installed as layout (layout.id)}
          {@const other = current.chosen?.[1 - slot]}
          <!-- The same keyboard under another language types the same, so it can't pair (S05). -->
          <option
            value={layout.id}
            disabled={other !== undefined && klidOf(layout.id) === klidOf(other)}
          >
            {layoutLabel(layout, currentLang())}
          </option>
        {/each}
      </select>
    {/each}

    <span class="segmented" role="group" aria-label={t("keyboard.layer.label")}>
      {#each ["normal", "shift"] as const as option (option)}
        <button type="button" aria-pressed={layer === option} onclick={() => (layer = option)}>
          {t(`keyboard.layer.${option}`)}
        </button>
      {/each}
    </span>

    <button type="button" class="button" onclick={() => run(resetKeyboard)}>
      {t("keyboard.reset")}
    </button>
  </div>

  {#if current.layouts}
    {@const layouts = current.layouts}
    <div class="keyboard-scroll">
      <div class="keyboard" dir="ltr">
        {#each rows as row, index (index)}
          <div class="row" style:padding-inline-start="{rowOffsets[index] ?? 0}px">
            {#each row as key (key)}
              {@const cap = keyText(layouts[0].keys[key], "normal").toUpperCase()}
              <div class="key" class:lit={lit === key}>
                <span class="cap" aria-hidden="true">{displayText(cap)}</span>
                {#each slots as slot (slot)}
                  {@const output = layouts[slot].keys[key]}
                  <input
                    class="char"
                    class:second={slot === 1}
                    class:edited={isEdited(output, layer)}
                    value={keyText(output, layer)}
                    maxlength="4"
                    dir="auto"
                    autocomplete="off"
                    spellcheck="false"
                    aria-label={t("keyboard.keyLabel", {
                      layout: layoutName(current.chosen?.[slot]),
                      key: cap,
                    })}
                    onchange={(event) => editKey(event.currentTarget, slot, key)}
                  />
                {/each}
              </div>
            {/each}
          </div>
        {/each}
      </div>
    </div>

    <input
      class="try"
      type="text"
      autocomplete="off"
      placeholder={t("keyboard.tryIt")}
      aria-label={t("keyboard.tryIt")}
      onkeydown={onTry}
    />
  {/if}
{/if}

<style>
  .actions,
  .toolbar {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }

  .toolbar {
    padding-block: 4px;
  }

  select.layout {
    flex: 1 1 180px;
    min-inline-size: 0;
    padding-block: 4px;
    padding-inline: 8px;
    background: var(--surface);
    border: 1px solid var(--control-border);
    border-radius: 4px;
  }

  select.layout.second,
  .char.second {
    color: var(--accent-text);
  }

  .keyboard-scroll {
    overflow-inline: auto;
    padding-block: 4px;
  }

  .keyboard {
    display: flex;
    flex-direction: column;
    gap: 4px;
    inline-size: max-content;
    margin-inline: auto;
  }

  .row {
    display: flex;
    gap: 4px;
  }

  .key {
    display: grid;
    grid-template-rows: 12px 1fr 1fr;
    gap: 1px;
    inline-size: 38px;
    padding: 2px;
    background: var(--surface);
    border: 1px solid var(--control-border);
    border-block-end-width: 2px;
    border-radius: 5px;
    transition: background 0.1s;
  }

  .cap {
    font-size: 9px;
    line-height: 12px;
    color: var(--text-muted);
    text-align: center;
  }

  .char {
    inline-size: 100%;
    min-inline-size: 0;
    padding: 0;
    font-family: var(--font-arabic);
    font-size: 14px;
    line-height: 18px;
    text-align: center;
    background: transparent;
    border: 1px solid transparent;
    border-radius: 3px;
  }

  .char:hover {
    border-color: var(--control-border);
  }

  .char.edited {
    border-color: var(--accent-text);
    border-style: dashed;
  }

  .key.lit {
    background: var(--accent);
    border-color: var(--accent-text);
  }

  .key.lit .cap,
  .key.lit .char {
    color: var(--on-accent);
  }

  .key.lit .char.edited {
    border-color: var(--on-accent);
  }

  @media (forced-colors: active) {
    .key.lit {
      forced-color-adjust: none;
    }
  }

  .try {
    padding-block: 6px;
    padding-inline: 10px;
    background: var(--surface);
    border: 1px solid var(--control-border);
    border-radius: 4px;
  }
</style>
