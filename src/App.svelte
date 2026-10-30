<script lang="ts">
  import { onMount } from "svelte";
  import { app, loadApp, selectTab } from "./lib/app.svelte";
  import { currentLang, t } from "./lib/i18n.svelte";
  import { shortcutText } from "./lib/shortcut";
  import { nextTabIndex } from "./lib/tabs";
  import { tabs } from "./tabs/registry";

  let ready = $state(false);
  const tabButtons: HTMLButtonElement[] = $state([]);
  const activeIndex = $derived(
    Math.max(
      0,
      tabs.findIndex((tab) => tab.id === app.ui.lastTab),
    ),
  );
  const active = $derived(tabs[activeIndex]);

  onMount(async () => {
    await loadApp();
    ready = true;
  });

  $effect(() => {
    document.title = t("app.name");
  });

  function select(index: number, focus = false) {
    const tab = tabs[index];
    if (!ready || !tab) return;
    selectTab(tab.id);
    if (focus) tabButtons[index]?.focus();
  }

  function onTabKeydown(event: KeyboardEvent, index: number) {
    const next = nextTabIndex(index, event.key, tabs.length, currentLang() === "ar");
    if (next === null) return;
    event.preventDefault();
    select(next, true);
  }

  // Ctrl+Tab / Ctrl+Shift+Tab move between tabs from anywhere in the window (S55). Ignored until
  // settings have loaded, so an early key press can't act on the defaults.
  function onWindowKeydown(event: KeyboardEvent) {
    if (!ready || !event.ctrlKey || event.key !== "Tab") return;
    event.preventDefault();
    const step = event.shiftKey ? -1 : 1;
    select((activeIndex + step + tabs.length) % tabs.length, true);
  }
</script>

<svelte:window onkeydown={onWindowKeydown} />

{#if ready}
  <div class="shell">
    <div class="tabs" role="tablist" aria-label={t("tabs.label")}>
      {#each tabs as tab, index (tab.id)}
        <button
          bind:this={tabButtons[index]}
          type="button"
          role="tab"
          id="tab-{tab.id}"
          class="tab"
          aria-selected={index === activeIndex}
          aria-controls="panel-{tab.id}"
          tabindex={index === activeIndex ? 0 : -1}
          onclick={() => select(index)}
          onkeydown={(event) => onTabKeydown(event, index)}
        >
          <!-- eslint-disable-next-line svelte/no-at-html-tags -- static SVG bundled from pixelarticons -->
          <span class="icon" aria-hidden="true">{@html tab.icon}</span>
          <span>{t(tab.labelKey)}</span>
        </button>
      {/each}
    </div>

    {#if active}
      {@const Panel = active.component}
      <main>
        <div
          class="panel"
          id="panel-{active.id}"
          role="tabpanel"
          aria-labelledby="tab-{active.id}"
          tabindex="-1"
        >
          <!-- Always present, so screen readers announce a notice when it appears in it. -->
          <div class="notice-slot" role="status">
            {#if app.notice}
              <div class="notice with-action">
                <span>
                  {t(`manual.notice.${app.notice}`, { shortcut: shortcutText(app.shortcut.keys) })}
                </span>
                <button type="button" class="button" onclick={() => (app.notice = null)}>
                  {t("manual.dismiss")}
                </button>
              </div>
            {/if}
          </div>
          {#if app.loadError}
            <p class="notice" role="alert">{t("notice.loadFailed", { reason: app.loadError })}</p>
          {:else if app.readOnly}
            <p class="notice" role="status">{t("notice.unavailable")}</p>
          {/if}
          {#if app.outcome === "recovered"}
            <p class="notice" role="status">{t("notice.recovered")}</p>
          {/if}
          {#if app.saveError}
            <p class="notice" role="alert">{t("notice.saveFailed", { reason: app.saveError })}</p>
          {/if}
          <Panel />
        </div>
      </main>
    {/if}
  </div>
{/if}

<style>
  .shell {
    display: grid;
    grid-template-rows: auto 1fr;
    block-size: 100%;
  }

  .tabs {
    display: flex;
    gap: 2px;
    padding-block-start: 6px;
    padding-inline: 8px;
    overflow-inline: auto;
    border-block-end: 1px solid var(--border);
  }

  .tab {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 3px;
    align-items: center;
    min-inline-size: 76px;
    padding-block: 7px 9px;
    padding-inline: 10px;
    font-size: 0.86em;
    color: var(--text-muted);
    cursor: pointer;
    background: transparent;
    border: 0;
    border-start-start-radius: var(--radius);
    border-start-end-radius: var(--radius);
  }

  .tab:hover {
    color: var(--text);
    background: var(--surface-hover);
  }

  .tab[aria-selected="true"] {
    color: var(--text);
    background: var(--surface);
  }

  .tab[aria-selected="true"]::after {
    position: absolute;
    inset-block-end: 0;
    inset-inline: calc(50% - 10px);
    block-size: 3px;
    content: "";
    background: var(--accent-text);
    border-radius: 2px;
  }

  /* Pixel icons stay crisp at their native 24 px. */
  .icon :global(svg) {
    display: block;
    inline-size: 24px;
    block-size: 24px;
    shape-rendering: crispedges;
  }

  main {
    min-block-size: 0;
    overflow-block: auto;
  }

  .panel {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 16px;
  }

  .panel:focus {
    outline: none;
  }

  /* Empty, it takes no room: the negative margin cancels the panel's gap after it. */
  .notice-slot:empty {
    margin-block-end: -6px;
  }

  .with-action {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 12px;
    align-items: center;
    justify-content: space-between;
  }

  @media (forced-colors: active) {
    .tab[aria-selected="true"] {
      color: HighlightText;
      background: Highlight;
      forced-color-adjust: none;
    }

    .tab[aria-selected="true"]::after {
      background: HighlightText;
    }
  }
</style>
