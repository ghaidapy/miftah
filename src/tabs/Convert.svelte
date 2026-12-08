<script lang="ts">
  import { onMount } from "svelte";
  import SettingRow from "../components/SettingRow.svelte";
  import Switch from "../components/Switch.svelte";
  import { type ConvertSettings, getConvertSettings, setConvertSettings } from "../lib/convert";
  import { app, chooseAuto, setAuto } from "../lib/app.svelte";
  import { formatNumber, t } from "../lib/i18n.svelte";

  const lengths = [1, 2, 3, 4, 5];

  // What happens around a conversion (FR-5.2). Each change saves at once, like Windows 11 Settings.
  let settings = $state<ConvertSettings | null>(null);
  let error = $state("");

  let started = 0; // the last action started

  /** Changes show at once, so only the latest action's reply may replace what's on screen. */
  async function run(action: () => Promise<ConvertSettings>): Promise<void> {
    const id = ++started;
    error = "";
    try {
      const next = await action();
      if (id === started) settings = next;
    } catch (failure) {
      if (id !== started) return;
      error = t("notice.saveFailed", { reason: String(failure) });
      // Show what's stored again, not the change that failed, unless a newer one came meanwhile.
      const stored = await getConvertSettings().catch(() => null);
      if (stored && id === started) settings = stored;
    }
  }

  /** Shows the change at once, so a quick second change builds on it, then saves both. */
  function change(patch: Partial<ConvertSettings>): void {
    if (!settings) return;
    const next = { ...settings, ...patch };
    settings = next;
    void run(() => setConvertSettings(next));
  }

  onMount(() => void run(getConvertSettings));
</script>

{#if error}
  <p class="notice" role="alert">{error}</p>
{/if}

{#if settings}
  <SettingRow
    label={t("convert.switchKeyboard.label")}
    description={t("convert.switchKeyboard.description")}
    labelId="switch-keyboard"
  >
    {#snippet control()}
      <Switch
        checked={settings?.switchKeyboard ?? true}
        labelledby="switch-keyboard"
        describedby="switch-keyboard-description"
        onchange={(on) => change({ switchKeyboard: on })}
      />
    {/snippet}
  </SettingRow>

  <SettingRow
    label={t("convert.swapNumbers.label")}
    description={t("convert.swapNumbers.description")}
    labelId="swap-numbers"
  >
    {#snippet control()}
      <Switch
        checked={settings?.swapNumbers ?? false}
        labelledby="swap-numbers"
        describedby="swap-numbers-description"
        onchange={(on) => change({ swapNumbers: on })}
      />
    {/snippet}
  </SettingRow>
{/if}

<!-- Auto mode (FR-8.3): words shorter than this aren't fixed. -->
<SettingRow
  label={t("convert.shortest.label")}
  description={t("convert.shortest.description")}
  labelId="shortest-label"
>
  {#snippet control()}
    <select
      aria-labelledby="shortest-label"
      aria-describedby="shortest-label-description"
      value={app.auto.shortest}
      onchange={(event) =>
        void chooseAuto(
          event.currentTarget,
          { shortest: Number(event.currentTarget.value) },
          (auto) => String(auto.shortest),
        )}
    >
      {#each lengths as length (length)}
        <option value={length}>{formatNumber(length)}</option>
      {/each}
    </select>
  {/snippet}
</SettingRow>

<!-- Auto mode (S39): with Caps Lock on, words are left alone unless this is turned off. -->
<SettingRow
  label={t("convert.capsLockPause.label")}
  description={t("convert.capsLockPause.description")}
  labelId="caps-lock-pause"
>
  {#snippet control()}
    <Switch
      checked={app.auto.capsLockPause}
      labelledby="caps-lock-pause"
      describedby="caps-lock-pause-description"
      onchange={(on) => void setAuto({ capsLockPause: on })}
    />
  {/snippet}
</SettingRow>

<!-- Auto mode (S45): nothing typed in a password field is changed unless this is turned off. -->
<SettingRow
  label={t("convert.passwordPause.label")}
  description={t("convert.passwordPause.description")}
  labelId="password-pause"
>
  {#snippet control()}
    <Switch
      checked={app.auto.passwordPause}
      labelledby="password-pause"
      describedby="password-pause-description"
      onchange={(on) => void setAuto({ passwordPause: on })}
    />
  {/snippet}
</SettingRow>

<style>
  select {
    min-inline-size: 80px;
    padding-block: 4px;
    padding-inline: 8px;
    background: var(--surface);
    border: 1px solid var(--control-border);
    border-radius: 4px;
  }
</style>
