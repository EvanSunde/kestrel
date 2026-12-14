<script lang="ts">
  // A collapsed settings category: one line with a summary; click to open.
  import type { Snippet } from "svelte";
  import { ChevronRight } from "@lucide/svelte";

  let { title, summary, changed = false, open = $bindable(false), icon, children }: {
    title: string; summary: string; changed?: boolean; open?: boolean; icon?: any; children: Snippet;
  } = $props();
</script>

<section class="sec" class:open>
  <button class="head" onclick={() => (open = !open)} aria-expanded={open}>
    {#if icon}{@const Icon = icon}<span class="ic"><Icon size={18} /></span>{/if}
    <span class="t">{title}</span>
    <span class="sum">{summary}</span>
    {#if changed}<span class="changed" title="Differs from your global defaults">Changed</span>{/if}
    <ChevronRight size={18} class="chev" />
  </button>
  {#if open}<div class="body">{@render children()}</div>{/if}
</section>

<style>
  .sec { border-bottom: 1px solid var(--line-soft); }
  .head { width: 100%; display: flex; align-items: center; gap: 14px; padding: 15px 6px; border: 0; background: transparent; color: var(--text); cursor: pointer; text-align: left; border-radius: 10px; }
  .head:hover { background: var(--surface); }
  .ic { color: var(--muted); display: grid; }
  .open .ic { color: var(--accent); }
  .t { font-weight: 600; width: 220px; flex-shrink: 0; }
  .sum { flex: 1; color: var(--muted); font-size: 13.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .changed { font-size: 11.5px; font-weight: 650; color: var(--accent); background: color-mix(in srgb, var(--accent) 14%, transparent); padding: 2px 8px; border-radius: 6px; flex-shrink: 0; }
  .head :global(.chev) { color: var(--faint); transition: transform 0.2s var(--ease); flex-shrink: 0; }
  .open .head :global(.chev) { transform: rotate(90deg); }
  .body { padding: 6px 6px 24px 38px; display: grid; gap: 14px; animation: open 0.2s var(--ease); }
  @keyframes open { from { opacity: 0; transform: translateY(-4px); } }
</style>
