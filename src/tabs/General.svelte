<script lang="ts">
  import SettingRow from "../components/SettingRow.svelte";
  import Switch from "../components/Switch.svelte";
  import {
    app,
    checkNow,
    restartNow,
    setAutoUpdates,
    setStartup,
    updateUi,
  } from "../lib/app.svelte";
  import { type LanguageSetting, t } from "../lib/i18n.svelte";
  import type { ThemeSetting } from "../lib/ipc";

  const languages: LanguageSetting[] = ["system", "en", "ar"];
  const themes: ThemeSetting[] = ["system", "light", "dark"];
</script>

<SettingRow label={t("general.language.label")} labelId="language-label">
  {#snippet control()}
    <select
      aria-labelledby="language-label"
      value={app.ui.language}
      onchange={(event) => updateUi({ language: event.currentTarget.value as LanguageSetting })}
    >
      {#each languages as option (option)}
        <option value={option} lang={option === "system" ? undefined : option}>
          {t(`general.language.${option}`)}
        </option>
      {/each}
    </select>
  {/snippet}
</SettingRow>

<SettingRow
  label={t("general.theme.label")}
  description={t("general.theme.note")}
  labelId="theme-label"
>
  {#snippet control()}
    <select
      aria-labelledby="theme-label"
      value={app.ui.theme}
      onchange={(event) => updateUi({ theme: event.currentTarget.value as ThemeSetting })}
    >
      {#each themes as option (option)}
        <option value={option}>{t(`general.theme.${option}`)}</option>
      {/each}
    </select>
  {/snippet}
</SettingRow>

<!-- On from the installer (S73, ADR 0013); kept in Windows' startup list, not in settings. -->
<SettingRow
  label={t("general.startWithWindows.label")}
  description={t("general.startWithWindows.description")}
  labelId="start-with-windows"
>
  {#snippet control()}
    <Switch
      checked={app.startWithWindows}
      labelledby="start-with-windows"
      describedby="start-with-windows-description"
      onchange={(on) => void setStartup(on)}
    />
  {/snippet}
</SettingRow>

<!-- Checked at startup and a day later on opening (F11, ADR 0014); off, no network at all (S63). -->
<SettingRow
  label={t("general.updates.label")}
  description={t("general.updates.description")}
  labelId="updates"
>
  {#snippet control()}
    <Switch
      checked={app.updates.automatic}
      labelledby="updates"
      describedby="updates-description"
      onchange={(on) => void setAutoUpdates(on)}
    />
  {/snippet}
</SettingRow>

<SettingRow
  label={t(`general.updates.${app.update.kind}`, {
    version: "version" in app.update ? app.update.version : "",
  })}
  labelId="update-status"
>
  {#snippet control()}
    {#if "version" in app.update}
      <button
        type="button"
        class="button accent"
        disabled={app.update.kind === "installing"}
        onclick={() => void restartNow()}
      >
        {t("general.updates.restart")}
      </button>
    {:else}
      <button
        type="button"
        class="button"
        disabled={app.update.kind === "checking"}
        onclick={() => void checkNow()}
      >
        {t("general.updates.check")}
      </button>
    {/if}
  {/snippet}
</SettingRow>

<SettingRow
  label={t("general.about.label")}
  description={t("general.about.version", { version: app.version })}
/>

<style>
  select {
    min-inline-size: 150px;
    padding-block: 4px;
    padding-inline: 8px;
    background: var(--surface);
    border: 1px solid var(--control-border);
    border-radius: 4px;
  }
</style>
