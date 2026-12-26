<script lang="ts">
  import { Compass, LibraryBig, ChartColumnBig, Cpu, Settings2, Square, Plus, RefreshCw } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { img } from "../api";
  import { ago, clock } from "../format";
  import Cover from "./Cover.svelte";

  const items = [
    { name: "library", label: "Library", icon: LibraryBig },
    { name: "discover", label: "Discover", icon: Compass },
    { name: "stats", label: "Statistics", icon: ChartColumnBig },
    { name: "runners", label: "Wine & Proton", icon: Cpu },
    { name: "settings", label: "Settings", icon: Settings2 },
  ] as const;

  const active = $derived(app.view.name === "game" ? "library" : app.view.name);
  const playing = $derived(Object.values(app.running).filter((r) => !r.tool));
  const recent = $derived(app.recent.slice(0, 5));
</script>

<nav class="rail" data-tauri-drag-region>
  <div class="brand" data-tauri-drag-region>
    <svg viewBox="280 280 500 500" width="26" height="26" aria-hidden="true">
      <path d="M300 300 L560 540 L470 760 Z" fill="#9FB0D8" />
      <path d="M300 300 L760 420 L560 540 Z" fill="var(--accent)" />
      <path d="M560 540 L760 420 L720 640 Z" fill="#E08A2E" />
    </svg>
    <span>Kestrel</span>
  </div>

  <div class="items">
    {#each items as it}
      <button class="item" class:on={active === it.name} onclick={() => app.go({ name: it.name } as any)}>
        <it.icon size={18} />
        <span>{it.label}</span>
        {#if it.name === "runners" && (app.update || app.noRunner)}<i class="dot" title="Update available"></i>{/if}
      </button>
    {/each}
  </div>

  <div class="actions">
    <button class="item" onclick={() => (app.dialog = { kind: "add" })}><Plus size={18} /><span>Add game</span></button>
    <button class="item" onclick={() => app.scan()} disabled={app.scanning}><RefreshCw size={18} class={app.scanning ? "spin" : ""} /><span>{app.scanning ? "Scanning…" : "Scan folders"}</span></button>
  </div>

  {#if recent.length}
    <div class="recent">
      <span class="section">Recent</span>
      {#each recent as g (g.id)}
        <button class="mini" onclick={() => app.go({ name: "game", id: g.id })} title={g.title}>
          <span class="thumb"><Cover game={g} mini /></span>
          <span class="detail"><span class="t">{g.title}</span><small>{ago(g.last_played)}</small></span>
          {#if app.running[g.id]}<i class="live"></i>{/if}
        </button>
      {/each}
    </div>
  {/if}

  <div class="grow" data-tauri-drag-region></div>

  {#each playing as r (r.game_id)}
    {@const g = app.byId(r.game_id)}
    {#if g}
      <div class="now">
        {#if g.hero || g.cover}<img class="bg" src={img(g.hero || g.cover, app.artV[g.id])} alt="" />{/if}
        <div class="now-in">
          <span class="label"><i class="live"></i> Playing</span>
          <button class="now-title" onclick={() => app.go({ name: "game", id: g.id })}>{g.title}</button>
          <div class="row">
            <span class="num timer">{clock(app.now - r.started_at)}</span>
            <button class="btn sm" onclick={() => app.stop(g.id)} title="Force-quit the game"><Square size={12} /> Stop</button>
          </div>
        </div>
      </div>
    {/if}
  {/each}
</nav>

<style>
  .rail { width: var(--rail); flex-shrink: 0; display: flex; flex-direction: column; gap: 6px; padding: 14px 12px 14px; background: var(--bg-2); border-right: 1px solid var(--line-soft); overflow-y: auto; overflow-x: hidden; }
  .brand { display: flex; align-items: center; gap: 10px; padding: 2px 10px 18px; font-family: var(--display); font-weight: 700; font-size: 20px; letter-spacing: -0.02em; }
  .items, .actions { display: grid; gap: 2px; }
  .actions { margin-top: 14px; padding-top: 14px; border-top: 1px solid var(--line-soft); }
  .item { display: flex; align-items: center; gap: 12px; height: 40px; padding: 0 12px; border-radius: 10px; border: 0; background: transparent; color: var(--text-2); cursor: pointer; font-weight: 550; font-size: 14px; text-align: left; position: relative; }
  .item:hover { background: var(--raised); color: var(--text); }
  .item.on { background: var(--raised); color: var(--text); }
  .item.on::before { content: ""; position: absolute; left: -12px; top: 10px; bottom: 10px; width: 3px; border-radius: 0 3px 3px 0; background: var(--accent); }
  .item:disabled { opacity: 0.6; }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--accent); margin-left: auto; }
  :global(.spin) { animation: spin 1s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  .recent { margin-top: 14px; padding-top: 14px; border-top: 1px solid var(--line-soft); display: grid; gap: 6px; }
  .section { font-size: 12px; color: var(--faint); font-weight: 600; padding: 0 12px 6px; }
  .mini { display: flex; align-items: center; gap: 12px; height: 62px; min-width:0; padding: 0 8px; border-radius: 9px; border: 0; background: transparent; color: var(--text-2); cursor: pointer; text-align: left; font-size: 13px; }
  .mini:hover { background: var(--raised); color: var(--text); }
  .thumb { width: 36px; height: 52px; border-radius: 6px; overflow: hidden; flex-shrink: 0; font-size: 5px; }
  .detail { flex:1; min-width:0; display:grid; gap:3px }
  .detail small { font-size:11.5px; color:var(--muted) }
  .t { font-weight:600; color:var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .grow { flex: 1; min-height: 12px; }
  .live { width: 8px; height: 8px; border-radius: 50%; background: var(--ok); box-shadow: 0 0 0 3px color-mix(in srgb, var(--ok) 25%, transparent); display: inline-block; flex-shrink: 0; }
  .now { position: relative; border-radius: 14px; overflow: hidden; border: 1px solid var(--line); background: var(--surface); }
  .now .bg { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; opacity: 0.28; filter: blur(2px) saturate(1.2); }
  .now-in { position: relative; padding: 12px; display: grid; gap: 4px; background: linear-gradient(180deg, transparent, rgb(16 20 31 / 0.85)); }
  .label { font-size: 12px; color: var(--ok); font-weight: 600; display: flex; align-items: center; gap: 8px; }
  .now-title { border: 0; background: none; padding: 0; text-align: left; color: var(--text); font-family: var(--display); font-weight: 650; font-size: 16px; cursor: pointer; line-height: 1.2; }
  .row { display: flex; align-items: center; justify-content: space-between; margin-top: 6px; }
  .timer { font-size: 15px; font-weight: 600; }
</style>
