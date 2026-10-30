<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import { app } from "../lib/app.svelte";
  import { t } from "../lib/i18n.svelte";
  import { setShortcut, startShortcutRecording, stopShortcutRecording } from "../lib/ipc";
  import { keyName, recordKey, shortcutText } from "../lib/shortcut";
  import SettingRow from "./SettingRow.svelte";

  // The conversion shortcut on Home, and recording a new one (FR-6, F6). While recording, the
  // current shortcut is let go so its keys reach this window. Esc, Cancel, leaving the window or
  // this tab ends recording with the current shortcut back.
  let recording = $state(false);
  let busy = $state(false); // a shortcut is being checked: keys and buttons wait
  let changeButton = $state<HTMLButtonElement>();
  let cancelButton = $state<HTMLButtonElement>();
  let pressed = $state<string[]>([]);
  let error = $state("");
  let status = $state("");

  const isDefault = $derived(app.shortcut.keys.join("+") === app.shortcut.defaultKeys.join("+"));
  const shown = $derived(recording ? pressed : app.shortcut.keys);
  const description = $derived(
    recording
      ? t("shortcut.recording")
      : app.paused
        ? t("shortcut.paused")
        : t(app.shortcut.registered ? "shortcut.hint" : "shortcut.taken"),
  );

  function errorText(code: string): string {
    const key = `shortcut.errors.${code}`;
    const text = t(key);
    return text === key ? t("notice.saveFailed", { reason: code }) : text;
  }

  function listen(): void {
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("keyup", onKeyUp, true);
    window.addEventListener("blur", onBlur);
  }

  function unlisten(): void {
    window.removeEventListener("keydown", onKeyDown, true);
    window.removeEventListener("keyup", onKeyUp, true);
    window.removeEventListener("blur", onBlur);
  }

  /** Recording ended: Change gets the focus back, for keyboard and screen-reader users. */
  async function end(): Promise<void> {
    unlisten();
    recording = false;
    pressed = [];
    await tick();
    changeButton?.focus();
  }

  async function start(): Promise<void> {
    error = "";
    status = "";
    pressed = [];
    recording = true;
    listen();
    await tick();
    cancelButton?.focus();
    await startShortcutRecording();
  }

  async function cancel(): Promise<void> {
    if (!recording) return;
    error = "";
    await end();
    app.shortcut = await stopShortcutRecording();
  }

  async function apply(keys: string[]): Promise<void> {
    if (busy) return;
    busy = true;
    let changed = false;
    try {
      app.shortcut = await setShortcut(keys.join("+"));
      changed = true;
    } catch (failure) {
      error = errorText(String(failure));
    } finally {
      busy = false;
    }
    if (!changed) return;
    // After `busy` clears, so Change can take the focus back.
    error = "";
    await end();
    status = t("shortcut.changed", { shortcut: shortcutText(app.shortcut.keys) });
  }

  function onKeyDown(event: KeyboardEvent): void {
    event.preventDefault();
    event.stopPropagation();
    if (event.repeat || busy) return;
    const result = recordKey(event);
    if (result.kind === "cancel") {
      void cancel();
      return;
    }
    pressed = result.keys;
    if (result.kind === "complete") void apply(result.keys);
  }

  function onKeyUp(event: KeyboardEvent): void {
    event.preventDefault();
    event.stopPropagation();
    const result = recordKey(event);
    if (!busy && result.kind === "partial") pressed = result.keys;
  }

  function onBlur(): void {
    void cancel();
  }

  // A window reloaded while recording, or left on another tab, gets the shortcut back.
  onMount(() => {
    void stopShortcutRecording().then((view) => (app.shortcut = view));
  });

  onDestroy(() => {
    unlisten();
    if (recording) void stopShortcutRecording().then((view) => (app.shortcut = view));
  });
</script>

<SettingRow label={t("shortcut.label")} {description} labelId="shortcut-label">
  {#snippet control()}
    <div class="control">
      <!-- Keys keep their left-to-right order in Arabic too, like the keyboard template. -->
      <span class="keys" class:recording dir="ltr" role="group" aria-labelledby="shortcut-label">
        {#each shown as key, index (index)}
          {#if index > 0}<span class="plus" aria-hidden="true">+</span>{/if}
          <kbd>{keyName(key)}</kbd>
        {:else}
          <span class="waiting">{t("shortcut.pressKeys")}</span>
        {/each}
      </span>
      {#if recording}
        <button
          type="button"
          class="button"
          bind:this={cancelButton}
          aria-describedby="shortcut-label-description"
          onclick={() => void cancel()}
        >
          {t("shortcut.cancel")}
        </button>
      {:else}
        <button
          type="button"
          class="button"
          bind:this={changeButton}
          disabled={busy}
          onclick={() => void start()}
        >
          {t("shortcut.change")}
        </button>
        {#if !isDefault}
          <!-- Not disabled while busy: it may have the focus, and apply() waits anyway. -->
          <button type="button" class="button" onclick={() => void apply(app.shortcut.defaultKeys)}>
            {t("shortcut.reset")}
          </button>
        {/if}
      {/if}
    </div>
  {/snippet}
</SettingRow>
{#if error}
  <p class="notice" role="alert">{error}</p>
{/if}
<!-- Always present, so screen readers announce what it says; the keycaps show it already. -->
<p class="status" role="status">{status}</p>

<style>
  .control {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
  }

  .keys {
    display: inline-flex;
    gap: 4px;
    align-items: center;
    min-block-size: 30px;
    padding-inline: 4px;
    border-radius: 6px;
  }

  .keys.recording {
    outline: 2px dashed var(--accent-text);
    outline-offset: 2px;
  }

  kbd {
    min-inline-size: 28px;
    padding-block: 2px;
    padding-inline: 8px;
    font-family: var(--font-latin);
    font-size: 0.9em;
    text-align: center;
    background: var(--bg);
    border: 1px solid var(--border);
    border-block-end-width: 2px;
    border-radius: 5px;
  }

  .plus,
  .waiting {
    color: var(--text-muted);
  }

  .status {
    position: absolute;
    inline-size: 1px;
    block-size: 1px;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
