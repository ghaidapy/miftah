<script lang="ts">
  import SettingRow from "../components/SettingRow.svelte";
  import { t } from "../lib/i18n.svelte";
</script>

<section class="intro">
  <h1>{t("app.name")}</h1>
  <p>{t("app.tagline")}</p>
</section>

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
