<script lang="ts">
  import { ChevronLeft, ChevronRight, Minus, Square, X, Gamepad2 } from "@lucide/svelte";
  import { isTauri } from "../api";
  import { app } from "../state.svelte";

  async function win() {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    return getCurrentWindow();
  }
</script>

<div class="titlebar" data-tauri-drag-region data-nav-skip>
  <button class="tb" title="Back (Alt + Left)" disabled={!app.canBack} onclick={() => app.back()}><ChevronLeft size={18} /></button>
  <button class="tb" title="Forward (Alt + Right)" disabled={!app.canForward} onclick={() => app.forward()}><ChevronRight size={18} /></button>
  <div class="spacer" data-tauri-drag-region></div>
  {#if app.meta}
    <div class="status" data-tauri-drag-region>
      <span class="pulse"></span> Fetching art & info {app.meta.done + 1}/{app.meta.total}: {app.meta.title}
    </div>
  {:else if app.scanning}
    <div class="status" data-tauri-drag-region><span class="pulse"></span> Scanning library folders</div>
  {/if}
  <button class="tb" title="Big Picture (F11 / Start)" onclick={() => (app.bigPicture = true)}><Gamepad2 size={16} /></button>
  {#if isTauri}
    <button class="tb" title="Minimize" onclick={async () => (await win()).minimize()}><Minus size={16} /></button>
    <button class="tb" title="Maximize" onclick={async () => (await win()).toggleMaximize()}><Square size={13} /></button>
    <button class="tb close" title="Close" onclick={async () => (await win()).close()}><X size={16} /></button>
  {/if}
</div>

<style>
  .titlebar { height: var(--titlebar); display: flex; align-items: center; gap: 2px; padding: 0 6px 0 0; position: relative; z-index: 20; }
  .spacer { flex: 1; height: 100%; }
  .status { position: absolute; left: 50%; transform: translateX(-50%); font-size: 12.5px; color: var(--muted); display: flex; align-items: center; gap: 8px; max-width: 50%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pulse { width: 7px; height: 7px; border-radius: 50%; background: var(--accent); animation: pulse 1.2s ease-in-out infinite; flex-shrink: 0; }
  @keyframes pulse { 50% { opacity: 0.3; } }
  .tb { width: 38px; height: 30px; border: 0; background: transparent; color: var(--muted); border-radius: 7px; display: grid; place-items: center; cursor: pointer; }
  .tb:disabled { opacity: .35; cursor: default; }
  .tb:enabled:hover { background: var(--raised); color: var(--text); }
  .tb.close:hover { background: #c4433a; color: white; }
</style>
