<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { ArrowLeft, Play, Square, Star, FolderOpen, MoreHorizontal } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, img, openPath, openUrl, type Game, type Runner } from "../api";
  import { ago, duration, hours, tierColor } from "../format";
  import { ambient } from "../color";
  import { pushHandler } from "../nav";
  import ContextMenu, { type Item } from "../components/ContextMenu.svelte";
  import Overview from "./game/Overview.svelte";
  import LaunchTab from "./game/LaunchTab.svelte";
  import SavesTab from "./game/SavesTab.svelte";
  import LogsTab from "./game/LogsTab.svelte";
  import ArtTab from "./game/ArtTab.svelte";

  let { id, tab: initialTab }: { id: number; tab?: string } = $props();
  const game = $derived(app.byId(id));
  let tab = $state("overview");
  let glow = $state("var(--accent)");
  let runners = $state<Runner[]>([]);
  let menu = $state<{ x: number; y: number; items: Item[] } | null>(null);
  const running = $derived(!!app.running[id]);

  const tabs = [
    { id: "overview", label: "Overview" },
    { id: "launch", label: "Launch options" },
    { id: "saves", label: "Saves" },
    { id: "logs", label: "Logs" },
    { id: "art", label: "Artwork & info" },
  ];

  // Remember the open tab per game; an explicit tab (e.g. "open log") wins.
  $effect(() => { tab = initialTab ?? untrack(() => app.ui.gameTab[String(id)]) ?? "overview"; });
  $effect(() => { const t = tab; untrack(() => { app.ui.gameTab[String(id)] = t; }); });
  $effect(() => {
    const g = game;
    let active = true;
    if (!g) return;
    ambient(img(g.cover || g.hero, app.artV[g.id])).then((c) => { if (active) glow = c; });
    return () => { active = false; };
  });

  const runnerName = $derived.by(() => {
    if (game?.origin === "rom") return "ROM";
    if (!game || game.kind !== "windows") return game?.kind === "steam" ? "Steam" : "Native";
    return runners.find((r) => r.id === game.runner)?.name ?? runners.find((r) => r.id === app.settings?.default_runner)?.name ?? runners.find((r) => r.name.startsWith("GE-Proton"))?.name ?? runners[0]?.name ?? "No Proton";
  });

  onMount(() => {
    api.runners().then((r) => (runners = r.filter((runner) => runner.compatible)));
    return pushHandler((b) => {
      if (b === "b") { app.back(); return true; }
      if (b === "x" && !running) { app.play(id); return true; }
      if (b === "lb" || b === "rb") {
        const i = tabs.findIndex((t) => t.id === tab);
        tab = tabs[(i + (b === "rb" ? 1 : tabs.length - 1)) % tabs.length].id;
        return true;
      }
    });
  });

  async function setProgress(g: Game, status: Game["status"]) {
    try { await app.save({ ...g, status }); }
    catch (e) { app.toast(String(e), "error"); }
  }

  function more(e: MouseEvent) {
    if (!game) return;
    const g = game;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = {
      x: r.left, y: r.bottom + 6,
      items: [
        ...(g.status === "completed" ? [] : [{ label: g.status === "dropped" ? "Resume automatic tracking" : "Mark as dropped", run: () => setProgress(g, g.status === "dropped" ? "none" : "dropped") }]),
        { label: "Open install folder", run: () => openPath(g.install_dir) },
        { label: "Add to app menu", run: async () => { try { await api.desktopEntry(g.id); app.toast("Added to your app menu", "success"); } catch (e) { app.toast(String(e), "error"); } } },
        { label: "Find metadata…", run: () => (app.dialog = { kind: "match", id: g.id }) },
        { label: g.hidden ? "Unhide" : "Hide from library", run: () => app.save({ ...g, hidden: !g.hidden }) },
        { label: "Remove from library…", danger: true, divider: true, run: async () => {
          const res = await app.confirm({ title: `Remove ${g.title}?`, body: "Game files stay on disk. Playtime history for this game is deleted.", confirm: "Remove", danger: true, check: g.kind === "windows" && !g.prefix ? "Also delete its Wine prefix (saves inside it are lost)" : undefined });
          if (!res.ok) return;
          await api.deleteGame(g.id, true, res.checked);
          app.back();
          await app.refresh();
        } },
      ],
    };
  }
</script>

{#if game}
  <div class="detail" style="--glow:{glow}">
    <section class="hero">
      <div class="hero-img">
        {#if game.hero || game.cover}<img src={img(game.hero || game.cover, app.artV[game.id])} alt="" class:cover-only={!game.hero} />{/if}
      </div>
      <div class="hero-fade"></div>
      <button class="back btn ghost" onclick={() => app.back()}><ArrowLeft size={18} /> Back</button>

      <div class="hero-content">
        {#if game.logo}
          <img class="logo" src={img(game.logo, app.artV[game.id])} alt={game.title} />
        {:else}
          <h1 class="title">{game.title}</h1>
        {/if}
        <div class="actions">
          {#if !game.installed}
            <button class="btn primary play" onclick={() => app.locate(id)} data-nav-default><FolderOpen size={18} /> Locate game</button>
            {#if game.origin === "lutris" && game.origin_ref}
              <button class="btn play stop" onclick={() => openUrl(`lutris:rungameid/${game.origin_ref}`)}>Install with Lutris</button>
            {/if}
          {:else if running}
            <button class="btn play stop" onclick={() => app.stop(id)}><Square size={16} fill="currentColor" /> Stop</button>
          {:else}
            <button class="btn primary play" onclick={() => app.play(id)} data-nav-default><Play size={18} fill="currentColor" /> Play</button>
          {/if}
          <button class="btn icon round" class:fav={game.favorite} onclick={() => app.save({ ...game, favorite: !game.favorite })} title={game.favorite ? "Remove from favorites" : "Add to favorites"}>
            <Star size={18} fill={game.favorite ? "currentColor" : "none"} />
          </button>
          <button class="btn finish" class:done={game.status === "completed"} onclick={() => setProgress(game!, game!.status === "completed" ? "none" : "completed")}>
            {game.status === "completed" ? "Undo completion" : "Mark complete"}
          </button>
          <button class="btn icon round" onclick={() => openPath(game.install_dir)} title="Open install folder"><FolderOpen size={18} /></button>
          <button class="btn icon round" onclick={more} title="More"><MoreHorizontal size={18} /></button>
        </div>
      </div>
    </section>

    <section class="facts">
      <div class="fact"><span class="v num">{game.playtime ? hours(game.playtime) : "0"}<small>h</small></span><span class="k">Played</span></div>
      <div class="fact"><span class="v">{ago(game.last_played)}</span><span class="k">Last played</span></div>
      <button class="fact" title="View sessions in the 30 days up to your last play" onclick={() => app.recentSessions(game!)}><span class="v num">{game.play_count}</span><span class="k">Sessions ↗</span></button>
      <button class="fact progress" data-status={app.status(game)} title="Show games with this progress" onclick={() => app.library(app.status(game!))}>
        <span class="v">{app.status(game)}</span><span class="k">{game.status === "completed" ? "Finished" : "Progress"}</span>
      </button>
      {#if game.protondb_tier && game.kind !== "native"}
        <div class="fact"><span class="v tier" style="color:{tierColor[game.protondb_tier] ?? 'var(--text)'}">{game.protondb_tier[0].toUpperCase() + game.protondb_tier.slice(1)}</span><span class="k">ProtonDB</span></div>
      {/if}
      <div class="fact"><span class="v">{runnerName}</span><span class="k">{game.kind === "windows" ? "Runs with" : "Platform"}</span></div>
      {#if !game.installed}<div class="fact"><span class="v muted">Not installed</span><span class="k">Status</span></div>{/if}
      {#if running}<div class="fact live"><span class="v num">{duration(app.now - app.running[id].started_at)}</span><span class="k">This session</span></div>{/if}
    </section>

    <nav class="tabs" aria-label="Game sections">
      {#each tabs as t}
        <button class:on={tab === t.id} onclick={() => (tab = t.id)}>{t.label}</button>
      {/each}
    </nav>

    <div class="tab-body">
      {#key id}
        {#if tab === "overview"}<Overview {game} />
        {:else if tab === "launch"}<LaunchTab {game} {runners} />
        {:else if tab === "saves"}<SavesTab {game} />
        {:else if tab === "logs"}<LogsTab {game} />
        {:else if tab === "art"}<ArtTab {game} />{/if}
      {/key}
    </div>
  </div>
{:else}
  <div class="missing"><p class="muted">This game isn't in your library anymore.</p><button class="btn" onclick={() => app.go({ name: "library" })}>Back to library</button></div>
{/if}

{#if menu}<ContextMenu {...menu} onclose={() => (menu = null)} />{/if}

<style>
  .detail { position: relative; min-height: 100%; padding-bottom: 60px; }
  .detail::before { content: ""; position: absolute; inset: 0 0 auto 0; height: 900px; pointer-events: none; background: radial-gradient(70% 60% at 30% 40%, color-mix(in srgb, var(--glow) 22%, transparent), transparent 70%); z-index: 0; }
  .hero { position: relative; height: min(52vh, 520px); min-height: 340px; margin-top: calc(var(--titlebar) * -1); }
  .hero-img { position: absolute; inset: 0; overflow: hidden; }
  .hero-img img { width: 100%; height: 100%; object-fit: cover; object-position: center 25%; animation: settle 0.9s var(--ease); }
  .hero-img img.cover-only { filter: blur(28px) saturate(1.3); transform: scale(1.2); opacity: 0.7; }
  @keyframes settle { from { opacity: 0; transform: scale(1.04); } }
  .hero-fade { position: absolute; inset: 0; background: linear-gradient(180deg, rgb(16 20 31 / 0.35) 0%, transparent 25%, transparent 45%, var(--bg) 100%), linear-gradient(90deg, rgb(16 20 31 / 0.75), transparent 60%); }
  .back { position: absolute; top: calc(var(--titlebar) + 6px); left: 28px; background: rgb(10 13 21 / 0.45); backdrop-filter: blur(10px); color: var(--text); }
  .hero-content { position: absolute; left: 40px; right: 40px; bottom: 26px; display: grid; gap: 22px; justify-items: start; }
  .logo { max-width: min(460px, 45vw); max-height: 150px; object-fit: contain; object-position: left bottom; filter: drop-shadow(0 6px 24px rgb(0 0 0 / 0.7)); }
  .title { font-size: clamp(36px, 5vw, 64px); font-weight: 750; letter-spacing: -0.03em; font-variation-settings: "wdth" 88; max-width: 16ch; text-wrap: balance; text-shadow: 0 4px 30px rgb(0 0 0 / 0.6); }
  .actions { display: flex; gap: 10px; align-items: center; }
  .play { height: 52px; padding: 0 34px; font-size: 17px; border-radius: 14px; box-shadow: 0 12px 34px -10px color-mix(in srgb, var(--accent) 70%, transparent); }
  .stop { background: var(--raised-2); color: var(--text); box-shadow: none; }
  .round { width: 52px; height: 52px; border-radius: 14px; background: rgb(24 30 45 / 0.7); backdrop-filter: blur(10px); }
  .round.fav { color: var(--accent); }

  .facts { position: relative; z-index: 1; display: flex; flex-wrap: wrap; gap: 0; margin: 8px 40px 0; border-top: 1px solid var(--line-soft); border-bottom: 1px solid var(--line-soft); }
  button.fact { cursor:pointer; text-align:left; background:transparent; border:0 }
  .progress .v { text-transform:capitalize; color:var(--slate) }
  .progress[data-status="playing"] .v { color:var(--accent) }
  .progress[data-status="completed"] .v,.finish.done { color:var(--ok) }
  button.fact:hover { color:var(--accent) }
  .fact { display: grid; padding: 16px 28px 16px 0; margin-right: 28px; border-right: 1px solid var(--line-soft); }
  .fact:last-child { border-right: 0; }
  .fact .v { font-family: var(--display); font-weight: 650; font-size: 20px; letter-spacing: -0.01em; }
  .fact .v small { font-size: 14px; color: var(--muted); margin-left: 2px; font-weight: 550; }
  .fact .k { font-size: 12.5px; color: var(--muted); }
  .fact.live .v { color: var(--ok); }
  .tabs { position: relative; z-index: 1; display: flex; gap: 4px; margin: 22px 40px 0; }
  .tabs button { border: 0; background: transparent; color: var(--muted); height: 36px; padding: 0 14px; border-radius: 9px; cursor: pointer; font-weight: 600; }
  .tabs button:hover { color: var(--text); background: var(--surface); }
  .tabs button.on { color: var(--text); background: var(--raised); }
  .tab-body { position: relative; z-index: 1; padding: 22px 40px 0; }
  .missing { display: grid; place-items: center; gap: 12px; height: 60vh; }
</style>
