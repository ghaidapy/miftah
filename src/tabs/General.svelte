<script lang="ts">
  import SettingRow from "../components/SettingRow.svelte";
  import { app, updateUi } from "../lib/app.svelte";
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
