<script lang="ts">
  // An on/off switch, like Windows 11's toggle. Its thumb moves to the end side, so it mirrors in
  // Arabic.
  let {
    checked,
    labelledby,
    describedby,
    disabled = false,
    onchange,
  }: {
    checked: boolean;
    labelledby: string;
    describedby?: string;
    disabled?: boolean;
    onchange: (checked: boolean) => void;
  } = $props();
</script>

<button
  type="button"
  role="switch"
  class="switch"
  aria-checked={checked}
  aria-labelledby={labelledby}
  aria-describedby={describedby}
  {disabled}
  onclick={() => onchange(!checked)}
>
  <span class="thumb"></span>
</button>

<style>
  .switch {
    position: relative;
    flex: none;
    inline-size: 40px;
    block-size: 20px;
    padding: 0;
    cursor: pointer;
    background: var(--surface);
    border: 1px solid var(--text-muted);
    border-radius: 10px;
  }

  .thumb {
    position: absolute;
    inset-block-start: 3px;
    inset-inline-start: 3px;
    inline-size: 12px;
    block-size: 12px;
    background: var(--text-muted);
    border-radius: 50%;
    transition: inset-inline-start 0.1s;
  }

  .switch[aria-checked="true"] {
    background: var(--accent);
    border-color: var(--accent-text);
  }

  .switch[aria-checked="true"] .thumb {
    inset-inline-start: 23px;
    background: var(--on-accent);
  }

  .switch:disabled {
    cursor: default;
    opacity: 0.5;
  }

  /* Contrast themes: keep the system colors the tokens already resolve to (see ADR 0006). */
  @media (forced-colors: active) {
    .switch {
      forced-color-adjust: none;
    }
  }
</style>
