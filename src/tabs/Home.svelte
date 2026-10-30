<script lang="ts">
  import SettingRow from "../components/SettingRow.svelte";
  import TryIt from "../components/TryIt.svelte";
  import { app, selectTab } from "../lib/app.svelte";
  import { t } from "../lib/i18n.svelte";
  import { keyName } from "../lib/shortcut";
</script>

<section class="intro">
  <h1>{t("app.name")}</h1>
  <p>{t("app.tagline")}</p>
</section>

{#if app.keyboardStatus !== "ready"}
  {@const missing = app.keyboardStatus === "missing"}
  <SettingRow
    label={t(missing ? "home.keyboardRemoved" : "keyboard.needTwo.title")}
    description={t(missing ? "keyboard.missing" : "keyboard.needTwo.text")}
  >
    {#snippet control()}
      <button type="button" class="button accent" onclick={() => selectTab("keyboard")}>
        {t("home.openKeyboard")}
      </button>
    {/snippet}
  </SettingRow>
{:else if !app.keyboardReviewed}
  <SettingRow label={t("home.checkKeys.title")} description={t("home.checkKeys.text")}>
    {#snippet control()}
      <button type="button" class="button accent" onclick={() => selectTab("keyboard")}>
        {t("home.checkKeys.action")}
      </button>
    {/snippet}
  </SettingRow>
{/if}

<SettingRow
  label={t("shortcut.label")}
  description={t(app.shortcut.registered ? "shortcut.hint" : "shortcut.taken")}
  labelId="shortcut-label"
>
  {#snippet control()}
    <!-- Keys keep their left-to-right order in Arabic too, like the keyboard template. -->
    <span class="keys" dir="ltr" role="group" aria-labelledby="shortcut-label">
      {#each app.shortcut.keys as key, index (key)}
        {#if index > 0}<span class="plus" aria-hidden="true">+</span>{/if}
        <kbd>{keyName(key)}</kbd>
      {/each}
    </span>
  {/snippet}
</SettingRow>

<TryIt />

<SettingRow label={t("home.running")} description={t("home.closeHint")} />

<style>
  .intro {
    padding-block: 8px 12px;
  }

  h1 {
    margin: 0;
    font-size: 1.45rem;
    font-weight: 600;
  }

  p {
    margin: 0;
    color: var(--text-muted);
  }

  .keys {
    display: inline-flex;
    gap: 4px;
    align-items: center;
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

  .plus {
    color: var(--text-muted);
  }
</style>
