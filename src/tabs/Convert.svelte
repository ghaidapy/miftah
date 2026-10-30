<script lang="ts">
  import { onMount } from "svelte";
  import SettingRow from "../components/SettingRow.svelte";
  import Switch from "../components/Switch.svelte";
  import { type ConvertSettings, getConvertSettings, setConvertSettings } from "../lib/convert";
  import { t } from "../lib/i18n.svelte";

  // What happens around a conversion (FR-5.2). Each change saves at once, like Windows 11 Settings.
  let settings = $state<ConvertSettings | null>(null);
  let error = $state("");

  let started = 0; // the last action started
  let shown = 0; // the action whose result is on screen

  /** Like the Words tab: each response is a full snapshot, and an older one never wins. */
  async function run(action: () => Promise<ConvertSettings>): Promise<void> {
    const id = ++started;
    error = "";
    try {
      const next = await action();
      if (id < shown) return;
      shown = id;
      settings = next;
    } catch (failure) {
      if (id !== started) return;
      error = t("notice.saveFailed", { reason: String(failure) });
      // Show what's stored again, not the change that failed.
      settings = await getConvertSettings().catch(() => settings);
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
