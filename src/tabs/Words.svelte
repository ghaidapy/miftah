<script lang="ts">
  import { onMount } from "svelte";
  import MyWords from "../components/MyWords.svelte";
  import SettingRow from "../components/SettingRow.svelte";
  import Switch from "../components/Switch.svelte";
  import { currentLang, formatNumber, t } from "../lib/i18n.svelte";
  import { getPacks, type PackView, setPackEnabled } from "../lib/words";

  // The word packs Miftah uses to settle ambiguous readings (FR-4), each with its source.
  let packs = $state<PackView[] | null>(null);
  let error = $state("");

  function errorText(code: string): string {
    const key = `words.errors.${code}`;
    const text = t(key);
    return text === key ? t("notice.saveFailed", { reason: code }) : text;
  }

  let started = 0; // the last action started
  let shown = 0; // the action whose result is on screen

  /** Like the Keyboard tab: each response is a full snapshot, and an older one never wins. */
  async function run(action: () => Promise<PackView[]>): Promise<void> {
    const id = ++started;
    error = "";
    try {
      const next = await action();
      if (id < shown) return;
      shown = id;
      packs = next;
    } catch (failure) {
      if (id === started) error = errorText(String(failure));
    }
  }

  onMount(() => void run(getPacks));

  const packName = (pack: PackView): string => pack.name[currentLang()] ?? pack.name.en ?? pack.id;

  function details(pack: PackView): string {
    if (pack.problem) return t(`words.problem.${pack.problem}`);
    return t("words.details", {
      count: formatNumber(pack.words ?? 0),
      source: pack.source.name,
      author: pack.source.author,
      license: pack.source.license,
    });
  }
</script>

{#if error}
  <p class="notice" role="alert">{error}</p>
{/if}

<SettingRow label={t("words.title")} description={t("words.intro")} />

{#if packs?.length === 0}
  <!-- Nothing installed (S82): conversion still works, without word lists. -->
  <p class="notice">{t("words.none")}</p>
{/if}

{#each packs ?? [] as pack (pack.id)}
  <SettingRow label={packName(pack)} description={details(pack)} labelId={`pack-${pack.id}`}>
    {#snippet control()}
      <Switch
        checked={pack.enabled && pack.problem === null}
        disabled={pack.problem !== null}
        labelledby={`pack-${pack.id}`}
        describedby={`pack-${pack.id}-description`}
        onchange={(enabled) => void run(() => setPackEnabled(pack.id, enabled))}
      />
    {/snippet}
  </SettingRow>
{/each}

<MyWords />
