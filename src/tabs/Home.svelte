<script lang="ts">
  import SettingRow from "../components/SettingRow.svelte";
  import ShortcutRow from "../components/ShortcutRow.svelte";
  import Switch from "../components/Switch.svelte";
  import TryIt from "../components/TryIt.svelte";
  import { app, selectTab, setOn } from "../lib/app.svelte";
  import { t } from "../lib/i18n.svelte";
</script>

<section class="intro">
  <h1>{t("app.name")}</h1>
  <p>{t("app.tagline")}</p>
</section>

<!-- Miftah's on/off switch (FR-6.2): the same as Pause and Resume in the tray. -->
<SettingRow
  label={t("home.power.label")}
  description={t(app.paused ? "home.power.off" : "home.power.on")}
  labelId="power"
>
  {#snippet control()}
    <Switch
      checked={!app.paused}
      labelledby="power"
      describedby="power-description"
      onchange={(on) => void setOn(on)}
    />
  {/snippet}
</SettingRow>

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

<ShortcutRow />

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
</style>
