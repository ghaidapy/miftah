<script lang="ts">
  import { t } from "../lib/i18n.svelte";
</script>

<p class="empty">{t("placeholder.soon")}</p>

<style>
  .empty {
    margin: 0;
    padding-block: 32px;
    color: var(--text-muted);
    text-align: center;
  }
</style>
