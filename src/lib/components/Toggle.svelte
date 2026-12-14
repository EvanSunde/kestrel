<script lang="ts">
  let { checked = $bindable(false), label, hint, disabled = false, onchange }: { checked?: boolean; label: string; hint?: string; disabled?: boolean; onchange?: (v: boolean) => void } = $props();
</script>

<label class="toggle" class:disabled>
  <span class="text">
    <span class="label">{label}</span>
    {#if hint}<span class="hint">{hint}</span>{/if}
  </span>
  <input type="checkbox" bind:checked {disabled} onchange={() => onchange?.(checked)} />
  <span class="track" aria-hidden="true"><span class="knob"></span></span>
</label>

<style>
  .toggle { display: flex; align-items: center; gap: 16px; padding: 10px 0; cursor: pointer; position: relative; }
  .toggle.disabled { opacity: 0.5; cursor: default; }
  .text { flex: 1; display: grid; gap: 2px; }
  .label { font-weight: 550; }
  input { position: absolute; opacity: 0; width: 40px; height: 24px; right: 0; margin: 0; cursor: pointer; }
  .track { width: 40px; height: 24px; border-radius: 99px; background: var(--raised-2); position: relative; transition: background 0.18s; flex-shrink: 0; }
  .knob { position: absolute; top: 3px; left: 3px; width: 18px; height: 18px; border-radius: 50%; background: var(--text-2); transition: transform 0.2s var(--ease), background 0.18s; }
  input:checked + .track { background: var(--accent); }
  input:checked + .track .knob { transform: translateX(16px); background: var(--accent-ink); }
  input:focus-visible + .track { outline: 2px solid var(--accent); outline-offset: 2px; }
  :global(body.pad) input:focus + .track { outline: 3px solid var(--accent); outline-offset: 3px; }
</style>
