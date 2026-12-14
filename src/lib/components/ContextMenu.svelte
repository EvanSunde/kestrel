<script lang="ts" module>
  export interface Item { label: string; run: () => void; danger?: boolean; divider?: boolean }
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { pushHandler, focusFirst } from "../nav";

  let { x, y, items, onclose }: { x: number; y: number; items: Item[]; onclose: () => void } = $props();
  let el: HTMLDivElement;
  let pos = $state({ x: 0, y: 0 });

  onMount(() => {
    const r = el.getBoundingClientRect();
    pos = { x: Math.min(x, innerWidth - r.width - 8), y: Math.min(y, innerHeight - r.height - 8) };
    const off = pushHandler((b) => { if (b === "b") { onclose(); return true; } });
    requestAnimationFrame(() => focusFirst(el));
    const click = (e: MouseEvent) => { if (!el.contains(e.target as Node)) onclose(); };
    setTimeout(() => window.addEventListener("mousedown", click));
    return () => { off(); window.removeEventListener("mousedown", click); };
  });
</script>

<div class="menu" bind:this={el} data-nav-scope style="left:{pos.x}px; top:{pos.y}px" role="menu">
  {#each items as it}
    {#if it.divider}<hr />{/if}
    <button role="menuitem" class:danger={it.danger} onclick={() => { onclose(); it.run(); }}>{it.label}</button>
  {/each}
</div>

<style>
  .menu { position: fixed; z-index: 70; min-width: 210px; padding: 6px; background: var(--raised); border: 1px solid var(--line); border-radius: 12px; box-shadow: 0 20px 50px rgb(0 0 0 / 0.55); display: grid; animation: in 0.12s ease; }
  button { text-align: left; border: 0; background: transparent; padding: 8px 10px; border-radius: 7px; color: var(--text); cursor: pointer; font-size: 13.5px; }
  button:hover, button:focus { background: var(--raised-2); outline: none; }
  .danger { color: var(--danger); }
  hr { border: 0; border-top: 1px solid var(--line); margin: 5px 4px; }
  @keyframes in { from { opacity: 0; transform: scale(0.98); } }
</style>
