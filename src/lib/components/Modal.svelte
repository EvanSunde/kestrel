<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { X } from "@lucide/svelte";
  import { focusFirst, pushHandler } from "../nav";

  let { title, onclose, children, footer, width = 560 }: { title: string; onclose: () => void; children: Snippet; footer?: Snippet; width?: number } = $props();
  let el: HTMLDivElement;
  let prev: Element | null = null;

  onMount(() => {
    prev = document.activeElement;
    const off = pushHandler((b) => { if (b === "b") { onclose(); return true; } });
    requestAnimationFrame(() => focusFirst(el));
    return () => { off(); (prev as HTMLElement | null)?.focus?.(); };
  });
</script>

<div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && onclose()}>
  <div class="modal" bind:this={el} data-nav-scope role="dialog" aria-modal="true" aria-label={title} style="width: min({width}px, 92vw)">
    <header>
      <h2>{title}</h2>
      <button class="btn ghost icon sm" onclick={onclose} aria-label="Close" tabindex="-1"><X size={18} /></button>
    </header>
    <div class="body">{@render children()}</div>
    {#if footer}<footer>{@render footer()}</footer>{/if}
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgb(6 8 14 / 0.66); backdrop-filter: blur(6px); display: grid; place-items: center; z-index: 50; animation: fade 0.15s ease; }
  .modal { max-height: 86vh; display: flex; flex-direction: column; background: var(--surface); border: 1px solid var(--line); border-radius: var(--r-lg); box-shadow: 0 30px 80px rgb(0 0 0 / 0.5); animation: pop 0.22s var(--ease); }
  header { display: flex; align-items: center; justify-content: space-between; padding: 18px 20px 8px; }
  .body { padding: 8px 20px 20px; overflow: auto; }
  footer { display: flex; justify-content: flex-end; gap: 10px; padding: 14px 20px; border-top: 1px solid var(--line-soft); }
  @keyframes fade { from { opacity: 0; } }
  @keyframes pop { from { opacity: 0; transform: translateY(8px) scale(0.985); } }
</style>
