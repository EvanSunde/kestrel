<script lang="ts">
  import { CircleCheck, CircleAlert, Info, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
</script>

<div class="toasts" aria-live="polite" data-nav-skip>
  {#each app.toasts as t (t.id)}
    <div class="toast {t.kind}">
      {#if t.kind === "success"}<CircleCheck size={18} />{:else if t.kind === "error"}<CircleAlert size={18} />{:else}<Info size={18} />{/if}
      <span class="text">{t.text}</span>
      {#if t.action}
        <button class="btn sm" onclick={() => { t.action!.run(); app.dismiss(t.id); }}>{t.action.label}</button>
      {/if}
      <button class="x" onclick={() => app.dismiss(t.id)} aria-label="Dismiss"><X size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts { position: fixed; right: 20px; bottom: 20px; display: grid; gap: 10px; z-index: 80; width: min(420px, calc(100vw - 40px)); }
  .toast { display: flex; align-items: center; gap: 10px; padding: 12px 12px 12px 14px; background: var(--raised); border: 1px solid var(--line); border-radius: var(--r-md); box-shadow: 0 16px 40px rgb(0 0 0 / 0.4); animation: in 0.25s var(--ease); }
  .toast :global(svg) { flex-shrink: 0; }
  .success :global(svg:first-child) { color: var(--ok); }
  .error { border-color: color-mix(in srgb, var(--danger) 45%, var(--line)); }
  .error :global(svg:first-child) { color: var(--danger); }
  .info :global(svg:first-child) { color: var(--slate); }
  .text { flex: 1; font-size: 13.5px; user-select: text; -webkit-user-select: text; }
  .x { border: 0; background: none; color: var(--muted); cursor: pointer; padding: 4px; border-radius: 6px; display: grid; }
  .x:hover { color: var(--text); background: var(--raised-2); }
  @keyframes in { from { opacity: 0; transform: translateY(10px); } }
</style>
