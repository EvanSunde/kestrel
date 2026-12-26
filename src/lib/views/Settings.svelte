<script lang="ts">
  import { onMount } from "svelte";
  import { FolderPlus, Trash2, FolderOpen, Gamepad2, Plus, LibraryBig, Cpu, SlidersHorizontal, Monitor, Archive, Download, Palette, Info } from "@lucide/svelte";
  import { api, openPath, openUrl, pickFolder, gamescopeFlags, type LutrisStatus, type PadInfo, type Settings } from "../api";
  import { app } from "../state.svelte";
  import { duration } from "../format";
  import Imports from "../components/Imports.svelte";
  import Toggle from "../components/Toggle.svelte";
  import GamescopeEditor from "../components/GamescopeEditor.svelte";

  const cats = [
    { id: "library", label: "Library", icon: LibraryBig },
    { id: "proton", label: "Wine & Proton", icon: Cpu },
    { id: "launch", label: "Launch defaults", icon: SlidersHorizontal },
    { id: "gamescope", label: "Gamescope", icon: Monitor },
    { id: "saves", label: "Save backups", icon: Archive },
    { id: "import", label: "Import", icon: Download },
    { id: "controller", label: "Tray & controller", icon: Gamepad2 },
    { id: "appearance", label: "Appearance", icon: Palette },
    { id: "about", label: "Folders", icon: Info },
  ] as const;
  const cat = $derived((cats.some((c) => c.id === app.ui.settingsCat) ? app.ui.settingsCat : "library") as (typeof cats)[number]["id"]);

  let s = $state<Settings>(structuredClone($state.snapshot(app.settings!)) as Settings);
  let pads = $state<PadInfo[]>([]);
  let paths = $state<Record<string, string>>({});
  let saved = $state(false);
  let lutris = $state<LutrisStatus | null>(null);
  let keepPrefixes = $state(true);
  let importing = $state(false);
  let importMsg = $state("");
  let steamMsg = $state("");
  let timer: ReturnType<typeof setTimeout>;

  onMount(async () => { pads = await api.pads(); paths = await api.paths(); });
  $effect(() => { if (cat === "import" && !lutris) api.lutrisStatus().then((l) => (lutris = l)); });

  // Settings save automatically, debounced.
  let first = true;
  $effect(() => {
    const snap = JSON.stringify(s);
    if (first) { first = false; return; }
    clearTimeout(timer);
    timer = setTimeout(async () => {
      try { await app.saveSettings(JSON.parse(snap)); saved = true; setTimeout(() => (saved = false), 1400); }
      catch (e) { app.toast(String(e), "error"); }
    }, 350);
  });

  async function addFolder() {
    const f = await pickFolder("Add a folder that contains games");
    if (f && !s.library_folders.includes(f)) { s.library_folders.push(f); setTimeout(() => app.scan(), 600); }
  }

  async function importLutris() {
    importing = true; importMsg = "";
    try {
      const r = await api.importLutris(keepPrefixes);
      importMsg = `Added ${r.added} games, matched ${r.linked} you already had${r.updated ? `, updated ${r.updated}` : ""}. Brought in ${duration(r.playtime_added)} of playtime.`;
      lutris = await api.lutrisStatus();
      await app.refresh();
    } catch (e) { importMsg = String(e); }
    importing = false;
  }

  async function importSteam() {
    try {
      const r = await api.importSteamPlaytime();
      steamMsg = !r.found ? "Steam isn't installed." : r.games ? `Added ${duration(r.playtime_added)} across ${r.games} games.` : "Nothing new: your Steam hours are already in.";
      await app.refresh();
    } catch (e) { steamMsg = String(e); }
  }

  const accents = ["#F2B544", "#7CC4F8", "#9DE08E", "#F38BA8", "#C3A6FF", "#F5F0E6"];
</script>

<div class="settings">
  <header>
    <h1>Settings</h1>
    <span class="saved" class:on={saved}>Saved</span>
  </header>

  <div class="layout">
    <nav class="cats" aria-label="Settings categories">
      {#each cats as c}
        <button class:on={cat === c.id} onclick={() => (app.ui.settingsCat = c.id)}><c.icon size={17} /> {c.label}</button>
      {/each}
    </nav>

    <div class="pane">
      {#if cat === "library"}
        <section>
          <h2>Game folders</h2>
          <p class="hint">Kestrel looks for games in these folders.</p>
          <div class="folders">
            {#each s.library_folders as f, i}
              <div class="folder">
                <code>{f}</code>
                <button class="btn sm icon ghost" onclick={() => openPath(f)} aria-label="Open folder"><FolderOpen size={15} /></button>
                <button class="btn sm icon ghost" onclick={() => s.library_folders.splice(i, 1)} aria-label="Remove folder"><Trash2 size={15} /></button>
              </div>
            {:else}
              <p class="hint">No folders yet.</p>
            {/each}
            <button class="btn sm" onclick={addFolder}><FolderPlus size={15} /> Add folder</button>
          </div>
        </section>
        <section class="opts">
          <Toggle bind:checked={s.watch_folders} label="Watch folders for new games" hint="A game copied or installed into one of these folders shows up on its own." />
          <Toggle bind:checked={s.auto_metadata} label="Fetch art and details automatically" hint="Tries Steam, then GOG, then VNDB for visual novels." />
          <label class="field">Minimum recorded session
            <select class="input" bind:value={s.min_session_minutes}>
              <option value={3}>3 minutes</option>
              <option value={5}>5 minutes</option>
            </select>
            <small class="hint">Shorter launches won’t change playtime or recommendations. Existing history is preserved.</small>
          </label>
          <Toggle bind:checked={s.import_steam} label="Include installed Steam games" hint="They launch through Steam; Kestrel still tracks their playtime." />
          <Toggle bind:checked={s.show_uninstalled} label="Show games that aren't installed" hint="Off hides them everywhere, including Big Picture. They stay reachable with the Not installed filter." />
        </section>
        <section>
          <label class="field">
            <span>Library opens on</span>
            <select class="input narrow" bind:value={s.library_start}>
              <option value="last">Whatever filter I used last</option>
              <option value="all">All games</option>
              <option value="installed">Installed games</option>
              <option value="favorites">Favorites</option>
            </select>
          </label>
        </section>
        <section>
          <label class="field">
            <span>SteamGridDB API key</span>
            <input class="input mono" type="password" bind:value={s.steamgriddb_key} placeholder="Optional" autocomplete="off" />
            <small>Better art for games that aren't on Steam or GOG. <button class="link" onclick={() => openUrl("https://www.steamgriddb.com/profile/preferences/api")}>Get a free key</button></small>
          </label>
          <div><button class="btn sm ghost" onclick={async () => { const n = await api.clearIgnored(); app.toast(n ? `${n} removed games can be found again on the next scan` : "No removed games to restore"); }}>Let removed games be re-added</button></div>
        </section>

      {:else if cat === "proton"}
        <section>
          <h2>Prefixes</h2>
          <div class="cards">
            <button class="card" class:on={s.prefix_mode === "per_game"} onclick={() => (s.prefix_mode = "per_game")}>
              <b>A prefix per game</b>
              <span>Games can't break each other, and deleting one game's prefix is safe. Uses more disk.</span>
            </button>
            <button class="card" class:on={s.prefix_mode === "shared"} onclick={() => (s.prefix_mode = "shared")}>
              <b>One shared prefix</b>
              <span>Installed runtimes (vcredist, .NET) are shared and it uses less disk. Games running at the same time must use the same Proton.</span>
            </button>
          </div>
          {#if s.prefix_mode === "shared"}
            <label class="field">
              <span>Shared prefix folder</span>
              <div class="with-btn"><input class="input mono" bind:value={s.shared_prefix} placeholder={(paths.prefixes ?? "") + "/shared"} spellcheck="false" /><button class="btn icon" onclick={async () => { const f = await pickFolder("Choose the shared prefix"); if (f) s.shared_prefix = f; }} aria-label="Choose folder"><FolderOpen size={16} /></button></div>
              <small>Can be an existing Wine or Proton prefix. A game can still get its own prefix in its Launch options.</small>
            </label>
          {/if}
          <p class="hint">Existing games keep any prefix folder they have set explicitly, such as prefixes imported from Lutris.</p>
        </section>
        <section class="opts">
          <Toggle bind:checked={s.check_runner_updates} label="Check for new GE-Proton releases" />
          <Toggle bind:checked={s.auto_update_runner} disabled={!s.check_runner_updates} label="Install new GE-Proton automatically" hint="The new build becomes your default. Games pinned to a version keep it." />
          <Toggle bind:checked={s.prefer_umu} label="Use umu-launcher when installed" hint="Runs Proton inside the Steam Runtime and applies community fixes (protonfixes)." />
        </section>
        <section>
          <h2>System Wine</h2>
          <p class="hint">Your distro's Wine shows up as "System Wine" under Wine & Proton. Make it the default there, or pick it for single games. Unlike Proton, plain Wine doesn't bring DXVK or VKD3D.</p>
          <div class="opts">
            <Toggle bind:checked={s.wine_auto_dxvk} label="Set up DXVK and VKD3D-Proton in Wine prefixes" hint="On a game's first launch with System Wine, runs winetricks dxvk vkd3d in its prefix. Needs winetricks." />
          </div>
        </section>

      {:else if cat === "launch"}
        <section>
          <h2>Launch defaults</h2>
          <p class="hint">Apply to every game unless its own Launch options say otherwise.</p>
          <div class="opts two">
            <Toggle bind:checked={s.defaults.gamemode} label="GameMode" />
            <Toggle bind:checked={s.defaults.mangohud} label="MangoHud overlay" />
            <Toggle bind:checked={s.defaults.wayland} label="Wayland driver" />
            <Toggle bind:checked={s.defaults.nvapi} label="NVIDIA DLSS / NVAPI" />
            <Toggle bind:checked={s.defaults.fsr} label="FSR upscaling" />
            <Toggle bind:checked={s.defaults.hdr} label="HDR" />
            <Toggle bind:checked={s.defaults.ntsync} label="NTSync" />
            <Toggle bind:checked={s.defaults.dxvk_hud} label="DXVK HUD" />
          </div>
        </section>
        <section>
          <label class="field">
            <span>Custom launch command for every game</span>
            <input class="input mono" bind:value={s.defaults.wrapper} placeholder="e.g. obs-gamecapture %command%" spellcheck="false" />
            <small><code>%command%</code> is replaced by the full game command. Each game can override or turn this off.</small>
          </label>
        </section>
        <section class="field">
          <span class="lbl">Environment variables for every game</span>
          {#each s.defaults.env as kv, i}
            <div class="env">
              <input class="input mono" bind:value={kv[0]} placeholder="NAME" spellcheck="false" />
              <input class="input mono" bind:value={kv[1]} placeholder="value" spellcheck="false" />
              <button class="btn icon ghost" onclick={() => s.defaults.env.splice(i, 1)} aria-label="Remove"><Trash2 size={16} /></button>
            </div>
          {/each}
          <div><button class="btn sm" onclick={() => s.defaults.env.push(["", ""])}><Plus size={15} /> Add variable</button></div>
        </section>

      {:else if cat === "gamescope"}
        <section class="opts">
          <Toggle bind:checked={s.defaults.gamescope} label="Run every game in Gamescope" hint="Off means only games you switch on use it. These settings apply to any game that doesn't have its own." />
        </section>
        <section>
          <h2>Global gamescope settings</h2>
          <GamescopeEditor bind:opts={s.defaults.gamescope_opts} />
          {#if s.defaults.gamescope_args}
            <label class="field"><span>Older extra arguments</span><input class="input mono" bind:value={s.defaults.gamescope_args} /><small>From an earlier version. They're still added; move them into Extra gamescope arguments above.</small></label>
          {/if}
        </section>

      {:else if cat === "saves"}
        <section class="opts">
          <Toggle bind:checked={s.auto_backup_on_exit} label="Back up saves after each session" hint="Skipped when nothing changed. Uses the Ludusavi save database." />
        </section>
        <section class="grid2">
          <label class="field">
            <span>Backups folder</span>
            <div class="with-btn"><input class="input mono" bind:value={s.backups_dir} /><button class="btn icon" onclick={async () => { const f = await pickFolder(); if (f) s.backups_dir = f; }} aria-label="Choose folder"><FolderOpen size={16} /></button></div>
            <small>Point this at a synced folder (Syncthing, Nextcloud) to keep saves across machines.</small>
          </label>
          <label class="field">
            <span>Automatic backups kept per game</span>
            <input class="input" type="number" min="1" max="50" bind:value={s.backups_to_keep} />
          </label>
        </section>

      {:else if cat === "import"}
        <section class="box"><Imports /></section>
        <section class="box">
          <h2>Lutris</h2>
          {#if !lutris}
            <p class="hint">Looking for Lutris…</p>
          {:else if !lutris.found}
            <p class="hint">Lutris isn't installed, or hasn't been opened yet. Kestrel looks in ~/.local/share/lutris and the Flatpak folder.</p>
          {:else}
            <p>Found {lutris.games} games ({lutris.installed} installed) with {lutris.hours.toLocaleString()} hours of playtime.{#if lutris.imported} {lutris.imported} are already imported.{/if}</p>
            <p class="hint">Brings in titles, executables, arguments, environment variables, cover art, last played and playtime. Games that aren't installed come in too. Games already in Kestrel are matched, not duplicated. Running it again only adds what's new. Nothing is changed in Lutris.</p>
            <label class="check"><input type="checkbox" bind:checked={keepPrefixes} /> Keep each game's Lutris Wine prefix (turn off to use Kestrel's {s.prefix_mode === "shared" ? "shared prefix" : "prefix per game"})</label>
            <div class="row"><button class="btn primary" onclick={importLutris} disabled={importing}><Download size={16} /> {importing ? "Importing…" : lutris.imported ? "Import again" : "Import from Lutris"}</button></div>
            <p class="note-small">Emulator games and other runners launch through Lutris itself, so their playtime is only tracked when Lutris isn't already open.</p>
          {/if}
          {#if importMsg}<p class="result">{importMsg}</p>{/if}
        </section>
        <section class="box">
          <h2>Steam playtime</h2>
          <p class="hint">Adds the hours Steam recorded to matching games in your library, including games now played through Proton here. Time already tracked by Kestrel isn't counted twice.</p>
          <div class="row"><button class="btn" onclick={importSteam}><Download size={16} /> Import Steam playtime</button></div>
          {#if steamMsg}<p class="result">{steamMsg}</p>{/if}
        </section>

      {:else if cat === "controller"}
        <section>
          <div class="pads"><Gamepad2 size={18} />{#if pads.length}{pads.map((p) => p.name).join(", ")}{:else}<span class="muted">No controller connected</span>{/if}</div>
          <p class="hint">Press Start or F11 for Big Picture. The Guide button brings Kestrel to the front while no game is running.</p>
        </section>
        <section class="opts">
          <Toggle bind:checked={s.tray} label="Show Kestrel in the system tray" hint="Menu with your recent games, stop for running games, Big Picture and Quit. On GNOME this needs the AppIndicator extension." />
          <Toggle bind:checked={s.close_to_tray} disabled={!s.tray} label="Close button keeps Kestrel in the tray" hint="Quit from the tray menu instead." />
          <Toggle bind:checked={s.start_in_tray} disabled={!s.tray} label="Start hidden in the tray" />
          <Toggle bind:checked={s.minimize_on_launch} label="Get out of the way while playing" hint="Hides to the tray (or minimizes) when a game starts and comes back when it closes." />
        </section>
        <section class="opts">
          <Toggle bind:checked={s.start_in_big_picture} label="Open in Big Picture" hint="Good for a living-room PC or a handheld." />
          <Toggle bind:checked={s.big_picture_sounds} label="Navigation sounds in Big Picture" />
        </section>
        <section>
          <h2>Command line</h2>
          <pre class="cli">kestrel --big-picture      Big Picture, fullscreen
kestrel --fullscreen       normal interface, fullscreen
kestrel --tray             start hidden in the tray
kestrel --launch "Hades"   start a game by title or id</pre>
          <p class="hint">Works while Kestrel is already running too. Handy for a Steam Deck–style session or a keyboard shortcut.</p>
        </section>

      {:else if cat === "appearance"}
        <section class="field">
          <span class="lbl">Accent</span>
          <div class="swatches">
            {#each accents as a}<button class="sw" class:on={s.accent.toLowerCase() === a.toLowerCase()} style="background:{a}" onclick={() => (s.accent = a)} aria-label="Accent {a}"></button>{/each}
            <input type="color" bind:value={s.accent} aria-label="Custom accent" />
          </div>
        </section>
        <label class="field">
          <span>Cover size: {s.grid_size}px</span>
          <input type="range" min="130" max="280" step="10" bind:value={s.grid_size} />
        </label>

      {:else if cat === "about"}
        <dl class="paths">
          {#each Object.entries(paths) as [k, v]}
            <div><dt>{k[0].toUpperCase() + k.slice(1)}</dt><dd><code>{v}</code><button class="btn sm icon ghost" onclick={() => openPath(v)} aria-label="Open {k}"><FolderOpen size={14} /></button></dd></div>
          {/each}
        </dl>
        <p class="hint">Global gamescope: <code>gamescope {gamescopeFlags(s.defaults.gamescope_opts) || "(defaults)"}</code></p>
      {/if}
    </div>
  </div>
</div>

<style>
  .settings { padding: 8px 36px 80px; display: grid; gap: 22px; max-width: 1120px; align-content: start; }
  header { display: flex; align-items: baseline; gap: 16px; }
  .saved { color: var(--ok); font-size: 13px; font-weight: 600; opacity: 0; transition: opacity 0.3s; }
  .saved.on { opacity: 1; }
  .layout { display: grid; grid-template-columns: 210px minmax(0, 1fr); gap: 36px; align-items: start; }
  .cats { display: grid; gap: 2px; position: sticky; top: 12px; }
  .cats button { display: flex; align-items: center; gap: 10px; height: 38px; padding: 0 12px; border: 0; border-radius: 9px; background: transparent; color: var(--text-2); cursor: pointer; font-weight: 550; text-align: left; }
  .cats button:hover { background: var(--surface); color: var(--text); }
  .cats button.on { background: var(--raised); color: var(--text); }
  .pane { display: grid; gap: 28px; animation: fade 0.18s ease; min-width: 0; }
  @keyframes fade { from { opacity: 0; } }
  section { display: grid; gap: 12px; }
  h2 { font-size: 18px; }
  .opts { border-top: 1px solid var(--line-soft); gap: 0; }
  .opts > :global(*) { border-bottom: 1px solid var(--line-soft); }
  .opts.two { display: grid; grid-template-columns: 1fr 1fr; column-gap: 40px; }
  .folders { display: grid; gap: 6px; justify-items: start; }
  .folder { display: flex; align-items: center; gap: 6px; width: 100%; padding: 8px 8px 8px 12px; background: var(--surface); border: 1px solid var(--line-soft); border-radius: 10px; }
  .folder code { flex: 1; font-size: 12.5px; }
  .mono { font-family: ui-monospace, monospace; font-size: 12.5px; }
  code { font-size: 12px; color: var(--text-2); user-select: text; -webkit-user-select: text; }
  .lbl, .field > span { font-size: 12.5px; color: var(--text-2); font-weight: 550; }
  .field { display: grid; gap: 6px; }
  .field small { font-size: 12px; color: var(--muted); }
  .env { display: grid; grid-template-columns: 220px 1fr 36px; gap: 8px; }
  .grid2 { display: grid; grid-template-columns: 1.6fr 1fr; gap: 16px; }
  .with-btn { display: flex; gap: 8px; }
  .link { border: 0; background: none; padding: 0; color: var(--accent); cursor: pointer; font-size: inherit; }
  .cards { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  .card { display: grid; gap: 6px; text-align: left; padding: 14px 16px; border-radius: 12px; border: 1px solid var(--line); background: var(--bg-2); color: var(--text-2); cursor: pointer; }
  .card b { color: var(--text); }
  .card span { font-size: 13px; line-height: 1.5; }
  .card.on { border-color: var(--accent); background: color-mix(in srgb, var(--accent) 8%, var(--bg-2)); }
  .box { padding: 20px; background: var(--surface); border: 1px solid var(--line-soft); border-radius: 16px; }
  .box p { line-height: 1.55; }
  .check { display: flex; gap: 10px; align-items: flex-start; color: var(--text-2); font-size: 13.5px; }
  .check input { margin-top: 3px; }
  .row { display: flex; gap: 10px; }
  .result { color: var(--ok); font-size: 13.5px; }
  .note-small { font-size: 12px; color: var(--faint); }
  .narrow { max-width: 320px; }
  .cli { margin: 0; padding: 14px 16px; background: var(--bg-2); border: 1px solid var(--line-soft); border-radius: 10px; font: 12.5px/1.7 ui-monospace, monospace; color: var(--text-2); user-select: text; -webkit-user-select: text; }
  .pads { display: flex; align-items: center; gap: 10px; padding: 12px 14px; background: var(--surface); border-radius: 10px; border: 1px solid var(--line-soft); }
  .swatches { display: flex; gap: 10px; align-items: center; }
  .sw { width: 30px; height: 30px; border-radius: 50%; border: 2px solid transparent; cursor: pointer; box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.2); }
  .sw.on { border-color: var(--text); }
  input[type="color"] { width: 34px; height: 34px; border: 0; background: none; padding: 0; cursor: pointer; }
  input[type="range"] { width: 320px; accent-color: var(--accent); }
  .paths { margin: 0; display: grid; gap: 6px; }
  .paths div { display: grid; grid-template-columns: 90px 1fr; align-items: center; }
  .paths dt { color: var(--muted); font-size: 13px; }
  .paths dd { margin: 0; display: flex; align-items: center; gap: 6px; }
  @media (max-width: 1000px) { .layout { grid-template-columns: 1fr; } .cats { position: static; grid-auto-flow: column; overflow-x: auto; } .opts.two, .cards, .grid2 { grid-template-columns: 1fr; } }
</style>
