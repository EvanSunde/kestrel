<script lang="ts">
  // Per-game override: follow global default / force on / force off.
  let { value = $bindable(null), label, hint, def }: { value?: boolean | null; label: string; hint?: string; def: boolean } = $props();
  const opts: { v: boolean | null; t: string }[] = [{ v: null, t: "Default" }, { v: true, t: "On" }, { v: false, t: "Off" }];
</script>

<div class="tri">
  <div class="text">
    <span class="label">{label}</span>
    {#if hint}<span class="hint">{hint}</span>{/if}
  </div>
  <div class="seg" role="radiogroup" aria-label={label}>
    {#each opts as o}
      <button type="button" role="radio" aria-checked={value === o.v} class:on={value === o.v} onclick={() => (value = o.v)}>
        {o.t}{#if o.v === null}<em>{def ? "on" : "off"}</em>{/if}
      </button>
    {/each}
  </div>
</div>

<style>
  .tri { display: flex; align-items: center; gap: 16px; padding: 9px 0; }
  .text { flex: 1; display: grid; gap: 2px; }
  .label { font-weight: 550; }
  .seg { display: flex; background: var(--bg-2); border: 1px solid var(--line); border-radius: 9px; padding: 3px; gap: 2px; }
  .seg button { border: 0; background: transparent; color: var(--muted); height: 26px; padding: 0 10px; border-radius: 6px; cursor: pointer; font-size: 12.5px; font-weight: 600; display: flex; gap: 5px; align-items: center; }
  .seg button em { font-style: normal; font-weight: 500; opacity: 0.65; font-size: 11.5px; }
  .seg button:hover { color: var(--text); }
  .seg button.on { background: var(--raised-2); color: var(--text); }
</style>
