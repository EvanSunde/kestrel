<script lang="ts">
  import { tick } from "svelte";
  import { Copy, FolderOpen, RefreshCw } from "@lucide/svelte";
  import { api, openPath, type Game } from "../../api";
  import { app } from "../../state.svelte";

  let { game }: { game: Game } = $props();
  let text = $state("");
  let pre: HTMLPreElement;
  let follow = $state(true);

  async function load() {
    text = await api.readLog(game.id);
    if (follow) { await tick(); pre?.scrollTo({ top: pre.scrollHeight }); }
  }
  $effect(() => {
    const running = app.running[game.id];
    load(); // Include the final log lines when the game exits.
    if (!running) return;
    const t = setInterval(load, 2000);
    return () => clearInterval(t);
  });

  // Highlight lines that usually explain a crash.
  const lines = $derived(text.split("\n").map((l) => ({ l, err: /\b(err:|error|fatal|exception|crash|failed|not found|unhandled)\b/i.test(l) && !l.startsWith("#"), meta: l.startsWith("#") })));
</script>

<div class="logs">
  <div class="bar">
    <p class="hint">Output from the last launch. Lines that often explain crashes are highlighted.</p>
    <label class="follow"><input type="checkbox" bind:checked={follow} /> Follow</label>
    <button class="btn sm" onclick={load}><RefreshCw size={14} /> Refresh</button>
    <button class="btn sm" onclick={async () => { await navigator.clipboard.writeText(text); app.toast("Log copied"); }}><Copy size={14} /> Copy</button>
    <button class="btn sm" onclick={async () => openPath((await api.paths()).logs)}><FolderOpen size={14} /> Logs folder</button>
  </div>
  <pre bind:this={pre}>{#if !text}<span class="m">No log yet. Launch the game to create one.</span>{:else}{#each lines as x}<span class:e={x.err} class:m={x.meta}>{x.l}</span>{"\n"}{/each}{/if}</pre>
</div>

<style>
  .logs { display: grid; gap: 12px; }
  .bar { display: flex; align-items: center; gap: 8px; }
  .bar .hint { flex: 1; }
  .follow { display: flex; align-items: center; gap: 6px; font-size: 13px; color: var(--text-2); margin-right: 6px; cursor: pointer; }
  pre { margin: 0; height: 56vh; overflow: auto; padding: 16px; background: #0b0e16; border: 1px solid var(--line-soft); border-radius: 12px; font: 12px/1.55 ui-monospace, "JetBrains Mono", monospace; color: #aeb6c8; white-space: pre-wrap; word-break: break-all; user-select: text; -webkit-user-select: text; }
  .e { color: #ff9b8f; background: rgb(242 118 107 / 0.08); }
  .m { color: var(--accent); }
</style>
