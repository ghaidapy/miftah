<script lang="ts">
  import type { Snippet } from "svelte";

  // One Windows 11-style settings card: label and description at the start, control at the end.
  // With a `labelId`, the description gets `${labelId}-description` so a control can point to it.
  let {
    label,
    description,
    labelId,
    control,
  }: { label: string; description?: string; labelId?: string; control?: Snippet } = $props();
</script>

<div class="row">
  <div class="text">
    <span class="label" id={labelId}>{label}</span>
    {#if description}
      <span class="description" id={labelId ? `${labelId}-description` : undefined}>
        {description}
      </span>
    {/if}
  </div>
  {@render control?.()}
</div>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 16px;
    align-items: center;
    justify-content: space-between;
    padding-block: 12px;
    padding-inline: 14px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .text {
    display: flex;
    flex: 1 1 220px;
    flex-direction: column;
    gap: 2px;
    min-inline-size: 0;
  }

  .label {
    font-weight: 600;
  }

  .description {
    color: var(--text-muted);
    font-size: 0.9em;
  }
</style>
