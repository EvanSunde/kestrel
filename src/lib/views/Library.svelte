<script lang="ts">
  import { onMount } from "svelte";
  import { Search, Play, FolderPlus, FilePlus2, Download, X } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, img, openPath, pickFolder, type Game } from "../api";
  import { ago, duration } from "../format";
  import { pushHandler } from "../nav";
  import GameCard from "../components/GameCard.svelte";
  import ContextMenu, { type Item } from "../components/ContextMenu.svelte";

  type Filter = "dropped" | "played" | "rom" | "all" | "installed" | "uninstalled" | "favorites" | "playing" | "backlog" | "completed" | "unplayed" | "windows" | "native" | "steam" | "hidden";
  const filters: { id: Filter; label: string }[] = [
    { id: "all", label: "All" },
    { id: "installed", label: "Installed" },
    { id: "favorites", label: "Favorites" },
    { id: "playing", label: "Playing" },
    { id: "backlog", label: "Backlog" },
    { id: "completed", label: "Completed" },
    { id: "dropped", label: "Dropped" },
    { id: "played", label: "Played" },
    { id: "rom", label: "ROMs" },
    { id: "unplayed", label: "Not played" },
    { id: "windows", label: "Windows" },
    { id: "native", label: "Linux" },
    { id: "steam", label: "Steam" },
  ];
  // Filter, sort and genre live in app.ui so they survive switching sections.
  const filter = $derived(app.ui.libFilter as Filter);
  const setFilter = (f: Filter) => (app.ui.libFilter = f);
  let menu = $state<{ x: number; y: number; items: Item[] } | null>(null);
  let searchEl: HTMLInputElement;

  const genres = $derived([...new Set(app.games.flatMap((g) => g.genres))].sort());
  const hiddenCount = $derived(app.games.filter((g) => g.hidden).length);
  const uninstalledCount = $derived(app.games.filter((g) => !g.installed && !g.hidden).length);

  const list = $derived.by(() => {
    const q = app.search.trim().toLowerCase();
    let gs = app.games.filter((g) => (filter === "hidden" ? g.hidden : !g.hidden));
    if (filter === "all" && !app.settings?.show_uninstalled) gs = gs.filter((g) => g.installed);
    if (q) gs = gs.filter((g) => g.title.toLowerCase().includes(q) || g.developer.toLowerCase().includes(q) || g.genres.some((x) => x.toLowerCase().includes(q)) || g.tags.some((x) => x.toLowerCase().includes(q)));
    if (app.ui.libGenre) gs = gs.filter((g) => g.genres.includes(app.ui.libGenre));
    switch (filter) {
      case "favorites": gs = gs.filter((g) => g.favorite); break;
      case "installed": gs = gs.filter((g) => g.installed); break;
      case "uninstalled": gs = gs.filter((g) => !g.installed); break;
      case "rom": gs = gs.filter((g) => g.origin === "rom"); break;
      case "played": gs = gs.filter((g) => g.playtime > 0); break;
      case "dropped": case "playing": case "backlog": case "completed": gs = gs.filter((g) => g.status === filter); break;
      case "unplayed": gs = gs.filter((g) => !g.playtime); break;
      case "windows": case "native": case "steam": gs = gs.filter((g) => g.kind === filter && g.origin !== "rom"); break;
    }
    const by = {
      title: (a: Game, b: Game) => a.title.localeCompare(b.title, undefined, { numeric: true }),
      recent: (a: Game, b: Game) => (b.last_played ?? 0) - (a.last_played ?? 0) || b.added_at - a.added_at,
      playtime: (a: Game, b: Game) => b.playtime - a.playtime,
      added: (a: Game, b: Game) => b.added_at - a.added_at,
      release: (a: Game, b: Game) => (Date.parse(b.release_date) || 0) - (Date.parse(a.release_date) || 0),
    }[app.ui.libSort];
    return [...gs].sort(by);
  });

  const continuing = $derived(
    app.games.filter((g) => g.last_played && !g.hidden && g.installed).sort((a, b) => (b.last_played ?? 0) - (a.last_played ?? 0)).slice(0, 3)
  );
  const showShelf = $derived(!app.search && (filter === "all" || filter === "installed") && !app.ui.libGenre && continuing.length > 0);

  function contextFor(e: MouseEvent, g: Game) {
    menu = {
      x: e.clientX, y: e.clientY,
      items: [
        g.installed
          ? { label: app.running[g.id] ? "Stop" : "Play", run: () => (app.running[g.id] ? app.stop(g.id) : app.play(g.id)) }
          : { label: "Locate game…", run: () => app.locate(g.id) },
        { label: "Details", run: () => app.go({ name: "game", id: g.id }) },
        { label: "Recent sessions", run: () => app.recentSessions(g) },
        { label: g.favorite ? "Remove from favorites" : "Add to favorites", run: () => app.save({ ...g, favorite: !g.favorite }) },
        { label: "Find metadata…", run: () => (app.dialog = { kind: "match", id: g.id }) },
        { label: "Open install folder", run: () => openPath(g.install_dir) },
        { label: g.hidden ? "Unhide" : "Hide", run: () => app.save({ ...g, hidden: !g.hidden }), divider: true },
        { label: "Remove from library…", danger: true, run: () => remove(g) },
      ],
    };
  }

  async function remove(g: Game) {
    const r = await app.confirm({ title: `Remove ${g.title}?`, body: "Game files stay on disk. Playtime history for this game is deleted.", confirm: "Remove", danger: true, check: g.kind === "windows" && !g.prefix ? "Also delete its Wine prefix (saves inside it are lost)" : undefined });
    if (!r.ok) return;
    await api.deleteGame(g.id, true, r.checked);
    await app.refresh();
    app.toast(`Removed ${g.title}`);
  }

  async function addFolder() {
    const f = await pickFolder("Choose a folder that contains your games");
    if (!f || !app.settings) return;
    if (!app.settings.library_folders.includes(f)) {
      app.settings.library_folders.push(f);
      await app.saveSettings(app.settings);
    }
    app.scan();
  }

  onMount(() => pushHandler((b) => {
    if (b === "select") { searchEl?.focus(); return true; }
    if (b === "y") {
      const id = Number((document.activeElement as HTMLElement)?.closest("[data-game]")?.getAttribute("data-game"));
      const g = app.byId(id);
      if (g) { app.save({ ...g, favorite: !g.favorite }); return true; }
    }
    if (b === "x") {
      const id = Number((document.activeElement as HTMLElement)?.closest("[data-game]")?.getAttribute("data-game"));
      if (id) { app.play(id); return true; }
    }
  }));
</script>

<div class="lib">
  <header>
    <div class="titles">
      <h1>Library</h1>
      <span class="count num">{list.length} {list.length === 1 ? "game" : "games"}</span>
    </div>
    <div class="tools">
      <label class="search">
        <Search size={16} />
        <input bind:this={searchEl} bind:value={app.search} placeholder="Search title, developer, genre" spellcheck="false" />
        {#if app.search}<button class="clear" onclick={() => (app.search = "")} aria-label="Clear search"><X size={14} /></button>{/if}
      </label>
      <select class="input sort" bind:value={app.ui.libSort} aria-label="Sort">
        <option value="recent">Recently played</option>
        <option value="title">Name</option>
        <option value="playtime">Most played</option>
        <option value="added">Recently added</option>
        <option value="release">Release date</option>
      </select>
    </div>
  </header>

  {#if app.games.length === 0}
    <section class="empty">
      <h2>Point Kestrel at your games</h2>
      <p class="muted">Pick the folder where your games live. Kestrel finds each game's executable, matches it to its store page for art, genres and descriptions, and keeps watching the folder for new installs.</p>
      <div class="cta">
        <button class="btn primary" onclick={addFolder}><FolderPlus size={17} /> Add a games folder</button>
        <button class="btn" onclick={() => (app.dialog = { kind: "add" })}><FilePlus2 size={17} /> Add one game or run an installer</button>
      </div>
      {#if app.noRunner}
        <div class="note">
          <Download size={18} />
          <span>No Proton is installed yet. Windows games need it.</span>
          <button class="btn sm" onclick={() => app.go({ name: "runners" })}>Install GE-Proton</button>
        </div>
      {/if}
    </section>
  {:else}
    {#if showShelf}
      <section class="shelf">
        <h2>Continue playing</h2>
        <div class="shelf-row">
          {#each continuing as g (g.id)}
            <div class="wide">
              <button class="wide-art" onclick={() => app.go({ name: "game", id: g.id })} aria-label="{g.title} details">
                {#if g.hero || g.cover}<img src={img(g.hero || g.cover, app.artV[g.id])} alt="" />{/if}
                <span class="wide-shade"></span>
                <span class="wide-info">
                  {#if g.logo}<img class="logo" src={img(g.logo, app.artV[g.id])} alt={g.title} />{:else}<span class="wide-title">{g.title}</span>{/if}
                  <span class="wide-sub num"><span>{ago(g.last_played)}</span><span>{duration(g.playtime, true)} played</span></span>
                </span>
              </button>
              <button class="btn primary resume" onclick={() => app.play(g.id)} disabled={!!app.running[g.id]}>
                <Play size={15} fill="currentColor" /> {app.running[g.id] ? "Running" : "Play"}
              </button>
            </div>
          {/each}
        </div>
      </section>
    {/if}

    <div class="filters">
      {#each filters as f}
        <button class="chip" class:on={filter === f.id} onclick={() => setFilter(f.id)}>{f.label}</button>
      {/each}
      {#if uninstalledCount}<button class="chip" class:on={filter === "uninstalled"} onclick={() => setFilter("uninstalled")}>Not installed {uninstalledCount}</button>{/if}
      {#if hiddenCount}<button class="chip" class:on={filter === "hidden"} onclick={() => setFilter("hidden")}>Hidden {hiddenCount}</button>{/if}
      {#if genres.length}
        <select class="input genre" bind:value={app.ui.libGenre} aria-label="Genre">
          <option value="">Any genre</option>
          {#each genres as g}<option value={g}>{g}</option>{/each}
        </select>
      {/if}
    </div>

    {#if list.length === 0}
      <p class="none muted">Nothing matches. Try another filter or clear the search.</p>
    {:else}
      <div class="grid" style="--card:{app.settings?.grid_size ?? 190}px">
        {#each list as g (g.id)}
          <div data-game={g.id}><GameCard game={g} oncontext={contextFor} /></div>
        {/each}
      </div>
    {/if}
  {/if}
</div>

{#if menu}<ContextMenu {...menu} onclose={() => (menu = null)} />{/if}

<style>
  .lib { padding: 8px 36px 48px; display: grid; gap: 26px; align-content: start; }
  header { display: flex; align-items: flex-end; justify-content: space-between; gap: 24px; flex-wrap: wrap; }
  .titles { display: flex; align-items: baseline; gap: 14px; }
  .count { color: var(--muted); font-weight: 550; }
  .tools { display: flex; gap: 10px; align-items: center; }
  .search { display: flex; align-items: center; gap: 8px; height: 38px; width: 320px; padding: 0 12px; background: var(--surface); border: 1px solid var(--line); border-radius: 10px; color: var(--muted); }
  .search:focus-within { border-color: color-mix(in srgb, var(--accent) 70%, var(--line)); }
  .search input { flex: 1; border: 0; background: transparent; outline: none; color: var(--text); min-width: 0; user-select: text; -webkit-user-select: text; }
  .clear { border: 0; background: var(--raised-2); color: var(--text-2); border-radius: 50%; width: 20px; height: 20px; display: grid; place-items: center; cursor: pointer; }
  .sort { width: 170px; height: 38px; }

  .shelf { display: grid; gap: 14px; }
  .shelf-row { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 18px; }
  .wide { position: relative; }
  .wide-art { position: relative; width: 100%; aspect-ratio: 16 / 7.2; border-radius: 16px; overflow: hidden; border: 0; padding: 0; cursor: pointer; background: var(--surface); display: block; transition: transform 0.25s var(--ease); }
  .wide-art:hover { transform: translateY(-3px); }
  .wide-art > img { width: 100%; height: 100%; object-fit: cover; }
  .wide-shade { position: absolute; inset: 0; background: linear-gradient(90deg, rgb(10 13 21 / 0.92) 0%, rgb(10 13 21 / 0.45) 55%, transparent), linear-gradient(0deg, rgb(10 13 21 / 0.6), transparent 60%); }
  .wide-info { position: absolute; left: 20px; right: 120px; bottom: 18px; display: grid; gap: 8px; justify-items: start; text-align: left; }
  .logo { max-width: 72%; max-height: 64px; object-fit: contain; object-position: left bottom; filter: drop-shadow(0 4px 12px rgb(0 0 0 / 0.6)); }
  .wide-title { font-family: var(--display); font-weight: 700; font-size: 22px; line-height: 1.05; color: white; text-wrap: balance; }
  .wide-sub { font-size: 12.5px; color: var(--text-2); display: flex; gap: 14px; }
  .resume { position: absolute; right: 16px; bottom: 16px; }

  .filters { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; }
  .genre { width: auto; height: 30px; border-radius: 999px; font-size: 13px; padding-left: 12px; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(var(--card), 1fr)); gap: 26px 20px; }
  .none { padding: 40px 0; }

  .empty { max-width: 640px; margin: 8vh auto 0; display: grid; gap: 16px; text-align: left; }
  .empty h2 { font-size: 30px; }
  .empty p { font-size: 15px; line-height: 1.6; }
  .cta { display: flex; gap: 10px; flex-wrap: wrap; margin-top: 6px; }
  .cta .btn { height: 42px; padding: 0 18px; }
  .note { display: flex; align-items: center; gap: 12px; padding: 12px 14px; border-radius: 12px; background: var(--surface); border: 1px solid var(--line); color: var(--text-2); margin-top: 10px; }
  .note span { flex: 1; }
  @media (max-width: 1180px) { .shelf-row { grid-template-columns: repeat(2, minmax(0, 1fr)); } .shelf-row > :nth-child(3) { display: none; } }
</style>
