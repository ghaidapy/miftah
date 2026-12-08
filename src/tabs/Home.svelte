<script lang="ts">
  import SettingRow from "../components/SettingRow.svelte";
  import ShortcutRow from "../components/ShortcutRow.svelte";
  import Switch from "../components/Switch.svelte";
  import TryIt from "../components/TryIt.svelte";
  import { app, chooseAuto, selectTab, setOn } from "../lib/app.svelte";
  import { t } from "../lib/i18n.svelte";
  import type { AutoSettings } from "../lib/ipc";

  const modeOf = (auto: AutoSettings) => (auto.enabled ? "auto" : "manual");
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

<!-- Manual by default; Auto fixes each word on Space (FR-8.3, ADR 0002). -->
<SettingRow
  label={t("home.mode.label")}
  description={t(app.auto.enabled ? "home.mode.auto" : "home.mode.manual")}
  labelId="mode-label"
>
  {#snippet control()}
    <select
      aria-labelledby="mode-label"
      aria-describedby="mode-label-description"
      value={modeOf(app.auto)}
      onchange={(event) =>
        void chooseAuto(
          event.currentTarget,
          { enabled: event.currentTarget.value === "auto" },
          modeOf,
        )}
    >
      <option value="manual">{t("home.mode.manualOption")}</option>
      <option value="auto">{t("home.mode.autoOption")}</option>
    </select>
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
  select {
    min-inline-size: 150px;
    padding-block: 4px;
    padding-inline: 8px;
    background: var(--surface);
    border: 1px solid var(--control-border);
    border-radius: 4px;
  }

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
