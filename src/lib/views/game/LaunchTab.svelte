<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { Copy, FolderOpen, Plus, Trash2, Wrench, FileUp, Gamepad2, Cpu, Monitor, Gauge, ShieldCheck, Terminal, Variable, ScrollText, Code } from "@lucide/svelte";
  import { api, openPath, pickFile, pickFolder, gamescopeFlags, type Game, type Runner, type LaunchOverrides } from "../../api";
  import { app } from "../../state.svelte";
  import Tri from "../../components/Tri.svelte";
  import Section from "../../components/Section.svelte";
  import GamescopeEditor from "../../components/GamescopeEditor.svelte";

  let { game, runners }: { game: Game; runners: Runner[] } = $props();
  let draft = $state<Game>(untrack(() => structuredClone($state.snapshot(game)) as Game));
  let command = $state("");
  let prefix = $state("");
  const dirty = $derived(JSON.stringify(draft) !== JSON.stringify(game));
  const s = $derived(app.settings!);
  const d = $derived(s.defaults);
  const L = $derived(draft.launch);

  let base = untrack(() => JSON.stringify(game));
  $effect(() => {
    const now = JSON.stringify(game);
    untrack(() => {
      if (now === base) return;
      // Keep unsaved launch options when progress changes in another part of the UI.
      const before = JSON.parse(base);
      const merged = JSON.parse(now);
      for (const [field, value] of Object.entries($state.snapshot(draft))) {
        if (JSON.stringify(value) !== JSON.stringify(before[field])) merged[field] = value;
      }
      draft = merged;
      base = now;
    });
  });

  async function refreshCommand() {
    try { command = await api.launchCommand(game.id); } catch (e) { command = String(e); }
    if (game.kind === "windows") prefix = await api.prefixPath(game.id);
  }
  onMount(refreshCommand);

  async function save() {
    try { await app.save(draft); app.toast("Launch options saved", "success"); refreshCommand(); }
    catch (e) { app.toast(String(e), "error"); }
  }

  // ----- summaries -----
  const on = (v: boolean | null, def: boolean) => v ?? def;
  const file = (p: string) => p.split("/").pop() || p;
  const defaultRunner = $derived(runners.find((r) => r.id === s.default_runner)?.name ?? runners.find((r) => r.name.startsWith("GE-Proton"))?.name ?? runners[0]?.name ?? "no Proton installed");
  const kindLabel = $derived(({ windows: "Windows game", native: draft.origin === "rom" ? "ROM" : "Linux game", steam: "Steam game" } as const)[draft.kind]);

  const gameSum = $derived(draft.kind === "steam" ? `Steam app ${draft.steam_appid ?? "?"}` : draft.exe ? `${kindLabel}, ${file(draft.exe)}${draft.args ? ", with arguments" : ""}` : "No executable set");
  const protonSum = $derived(`${draft.runner ? runners.find((r) => r.id === draft.runner)?.name ?? `${defaultRunner} (fallback)` : `${defaultRunner} (default)`}, ${draft.prefix ? "its own prefix folder" : s.prefix_mode === "shared" ? "shared prefix" : "separate prefix"}`);
  const gsOn = $derived(on(L.gamescope, d.gamescope));
  const gsOpts = $derived(L.gamescope_opts ?? d.gamescope_opts);
  const gsSum = $derived.by(() => {
    if (!gsOn) return L.gamescope === false ? "Off for this game" : "Off";
    const parts = [L.gamescope_opts ? "custom settings" : "global settings"];
    if (gsOpts.game_w) parts.push(`renders ${gsOpts.game_w}×${gsOpts.game_h}`);
    if (gsOpts.filter) parts.push(gsOpts.filter.toUpperCase());
    if (gsOpts.fps_limit) parts.push(`${gsOpts.fps_limit} FPS cap`);
    return "On, " + parts.join(", ");
  });
  const perfKeys = ["mangohud", "gamemode"] as const;
  const compatKeys = ["online_fix", "wayland", "nvapi", "fsr", "hdr", "ntsync", "dxvk_hud", "disable_esync", "disable_fsync"] as const;
  const names: Record<string, string> = { online_fix: "Online-Fix", mangohud: "MangoHud", gamemode: "GameMode", wayland: "Wayland", nvapi: "DLSS/NVAPI", fsr: "FSR", hdr: "HDR", ntsync: "NTSync", dxvk_hud: "DXVK HUD", disable_esync: "esync off", disable_fsync: "fsync off" };
  const listOn = (keys: readonly string[]) => keys.filter((k) => on((L as any)[k], (d as any)[k])).map((k) => names[k]);
  const anySet = (keys: readonly string[]) => keys.some((k) => (L as any)[k] !== null && (L as any)[k] !== undefined);
  const perfSum = $derived(listOn(perfKeys).join(", ") || "Nothing extra");
  const compatSum = $derived(listOn(compatKeys).join(", ") || "Proton's defaults");
  const wrapSum = $derived(L.wrapper != null ? L.wrapper || "Disabled for this game" : d.wrapper ? `Global: ${d.wrapper}` : "Not set");
  const envSum = $derived(draft.env.length ? draft.env.map((e) => e[0]).filter(Boolean).join(", ") : "None");
  const scriptSum = $derived([draft.pre_launch && "before launch", draft.post_exit && "after exit"].filter(Boolean).join(" and ") || "None");

  const changedCount = $derived(
    [draft.runner || draft.prefix, L.gamescope !== null || L.gamescope_opts !== null, anySet(perfKeys), anySet(compatKeys), L.wrapper !== null, draft.env.length, draft.pre_launch || draft.post_exit].filter(Boolean).length
  );

  async function resetAll() {
    const r = await app.confirm({ title: "Reset launch options?", body: "Proton version, prefix, gamescope, overlays, compatibility options, custom command, variables and scripts go back to your global defaults. The executable and arguments stay.", confirm: "Reset" });
    if (!r.ok) return;
    const blank: LaunchOverrides = { mangohud: null, gamemode: null, gamescope: null, gamescope_args: null, wayland: null, nvapi: null, online_fix: null, fsr: null, dxvk_hud: null, disable_esync: null, disable_fsync: null, ntsync: null, hdr: null, gamescope_opts: null, wrapper: null };
    draft.launch = blank; draft.runner = ""; draft.prefix = ""; draft.env = []; draft.pre_launch = ""; draft.post_exit = "";
  }

  async function browseExe() {
    const f = await pickFile(undefined, "Choose the game's executable");
    if (!f) return;
    draft.exe = f;
    draft.uninstalled = false;
    if (draft.origin !== "rom" && f.toLowerCase().endsWith(".exe")) draft.kind = "windows";
    if (!draft.work_dir) draft.work_dir = f.substring(0, f.lastIndexOf("/"));
  }

  async function tool(t: string) {
    if (dirty) await save();
    try {
      if (t === "exe") {
        const f = await pickFile([{ name: "Windows programs", extensions: ["exe", "msi", "bat"] }], "Run a program inside this prefix");
        if (!f) return;
        await api.runInPrefix(game.id, "exe", f);
      } else await api.runInPrefix(game.id, t);
      app.toast(`Started ${t === "exe" ? "program" : t} in the prefix`);
    } catch (e) { app.toast(String(e), "error"); }
  }

  async function resetPrefix() {
    const shared = !draft.prefix && s.prefix_mode === "shared";
    const r = await app.confirm({
      title: shared ? "Delete the shared prefix?" : "Delete this prefix?",
      body: shared ? "Every game that uses the shared prefix loses its Windows setup and any saves stored inside it. It is rebuilt on next launch." : "The Wine prefix is rebuilt on next launch. Saves stored inside it are deleted, so back them up first in the Saves tab.",
      confirm: "Delete prefix", danger: true,
    });
    if (!r.ok) return;
    try { await api.resetPrefix(game.id); app.toast("Prefix deleted"); } catch (e) { app.toast(String(e), "error"); }
  }

  async function copy() { await navigator.clipboard.writeText(command); app.toast("Command copied"); }
</script>

<div class="launch">
  <div class="top">
    <p>{changedCount ? `${changedCount} ${changedCount === 1 ? "category differs" : "categories differ"} from your defaults.` : "Using your global defaults. Open a category to change it for this game."}</p>
    {#if changedCount}<button class="btn sm ghost" onclick={resetAll}>Reset to defaults</button>{/if}
  </div>

  <div class="list">
    <Section title="Game" summary={gameSum} icon={Gamepad2} open={!draft.exe && draft.kind !== "steam"}>
      <div class="grid2">
        <label class="field"><span>Title</span><input class="input" bind:value={draft.title} /></label>
        <label class="field">
          <span>Runs as</span>
          <select class="input" disabled={draft.origin === "rom"} bind:value={draft.kind}>
            <option value="windows">Windows game, through Proton or Wine</option>
            <option value="native">{draft.origin === "rom" ? "Emulator" : "Native Linux game"}</option>
            <option value="steam">Steam game, through the Steam client</option>
          </select>
        </label>
      </div>
      {#if draft.origin === "rom"}
        <label class="field"><span>Emulator</span>
          <div class="with-btn"><input class="input mono" bind:value={draft.origin_ref} /><button class="btn" onclick={async () => { const p = await pickFile(); if (p) draft.origin_ref = p; }}>Browse</button></div>
        </label>
      {/if}
      {#if draft.kind !== "steam"}
        <label class="field">
          <span>{draft.origin === "rom" ? "ROM file" : "Executable"}</span>
          <div class="with-btn"><input class="input mono" bind:value={draft.exe} spellcheck="false" /><button class="btn" onclick={browseExe}>Browse</button></div>
        </label>
        <div class="grid2">
          <label class="field"><span>Arguments</span><input class="input mono" bind:value={draft.args} placeholder="-dx11 -skipintro" spellcheck="false" /></label>
          <label class="field">
            <span>Working folder</span>
            <div class="with-btn"><input class="input mono" bind:value={draft.work_dir} placeholder="Executable's folder" spellcheck="false" /><button class="btn icon" onclick={async () => { const f = await pickFolder(); if (f) draft.work_dir = f; }} aria-label="Choose folder"><FolderOpen size={16} /></button></div>
          </label>
        </div>
      {:else}
        <label class="field"><span>Steam app ID</span><input class="input mono" type="number" bind:value={draft.steam_appid} /></label>
      {/if}
    </Section>

    {#if draft.kind === "windows"}
      <Section title="Wine/Proton & prefix" summary={protonSum} icon={Cpu} changed={!!(draft.runner || draft.prefix)}>
        <div class="grid2">
          <label class="field">
            <span>Runs with</span>
            <select class="input" bind:value={draft.runner}>
              <option value="">Default ({defaultRunner})</option>
              {#if draft.runner && !runners.some((r) => r.id === draft.runner)}
                <option disabled value={draft.runner}>Unavailable · using {defaultRunner}</option>
              {/if}
              {#each runners as r}<option value={r.id}>{r.name}{r.source === "steam" ? " (Steam)" : r.source === "system" && r.kind === "proton" ? " (system)" : ""}</option>{/each}
            </select>
            <small>{runners.find((r) => r.id === (draft.runner || s.default_runner))?.kind === "wine" ? (s.wine_auto_dxvk ? "System Wine: DXVK and VKD3D-Proton are installed into the prefix on first launch." : "System Wine: DXVK isn't set up automatically (see Settings).") : "Proton sets up DXVK, VKD3D-Proton and the prefix on first launch."}</small>
          </label>
          <label class="field">
            <span>Prefix</span>
            <div class="with-btn">
              <input class="input mono" bind:value={draft.prefix} placeholder={s.prefix_mode === "shared" ? "Shared prefix (default)" : "Separate prefix (default)"} spellcheck="false" />
              <button class="btn icon" onclick={async () => { const f = await pickFolder("Use an existing Wine prefix"); if (f) draft.prefix = f; }} aria-label="Choose prefix"><FolderOpen size={16} /></button>
            </div>
            <small>{s.prefix_mode === "shared" ? "Games share one prefix (change in Settings). Enter a folder to give this game its own." : "Each game gets its own prefix (change in Settings). Enter a folder to use an existing one."}</small>
          </label>
        </div>
        {#if prefix}<p class="hint">In use: <code>{prefix}</code></p>{/if}
        <div class="tools">
          <button class="btn sm" onclick={() => openPath(draft.prefix || prefix)}><FolderOpen size={15} /> Open prefix</button>
          <button class="btn sm" onclick={() => tool("winecfg")}><Wrench size={15} /> Wine config</button>
          <button class="btn sm" onclick={() => tool("winetricks")}><Wrench size={15} /> Winetricks</button>
          <button class="btn sm" onclick={() => tool("regedit")}>Registry editor</button>
          <button class="btn sm" onclick={() => tool("exe")}><FileUp size={15} /> Run an .exe here</button>
          <button class="btn sm danger" onclick={resetPrefix}><Trash2 size={15} /> Delete prefix</button>
        </div>
      </Section>
    {/if}

    {#if draft.kind !== "steam"}
      <Section title="Gamescope" summary={gsSum} icon={Monitor} changed={L.gamescope !== null || L.gamescope_opts !== null}>
        <Tri label="Run inside Gamescope" hint="Valve's compositor: upscaling, resolution and FPS control, HDR" bind:value={draft.launch.gamescope} def={d.gamescope} />
        {#if gsOn}
          <div class="seg-row">
            <button class="choice" class:on={!L.gamescope_opts} onclick={() => (draft.launch.gamescope_opts = null)}>Use my global gamescope settings</button>
            <button class="choice" class:on={!!L.gamescope_opts} onclick={() => (draft.launch.gamescope_opts ??= structuredClone($state.snapshot(d.gamescope_opts)))}>Custom for this game</button>
          </div>
          {#if draft.launch.gamescope_opts}
            <GamescopeEditor bind:opts={draft.launch.gamescope_opts} />
          {:else}
            <p class="hint">Global: <code>gamescope {gamescopeFlags(d.gamescope_opts) || "(defaults)"}</code></p>
          {/if}
        {/if}
      </Section>

      <Section title="Overlays & performance" summary={perfSum} icon={Gauge} changed={anySet(perfKeys)}>
        <div class="opts">
          <Tri label="MangoHud" hint="FPS, frametime and temperature overlay" bind:value={draft.launch.mangohud} def={d.mangohud} />
          <Tri label="GameMode" hint="CPU governor and scheduling tweaks while playing" bind:value={draft.launch.gamemode} def={d.gamemode} />
        </div>
      </Section>

      {#if draft.kind === "windows"}
        <Section title="Compatibility" summary={compatSum} icon={ShieldCheck} changed={anySet(compatKeys)}>
          <div class="opts">
            <Tri label="Online-Fix co-op" hint="Use trusted Online-Fix DLLs already installed with this game. Start Steam first if required." bind:value={draft.launch.online_fix} def={false} />
            <Tri label="Wayland driver" hint="Native Wayland instead of XWayland (GE-Proton 10+)" bind:value={draft.launch.wayland} def={d.wayland} />
            <Tri label="NVIDIA DLSS / NVAPI" hint="Lets DLSS and Reflex work" bind:value={draft.launch.nvapi} def={d.nvapi} />
            <Tri label="FSR upscaling" hint="Wine fullscreen FSR; pick a lower in-game resolution" bind:value={draft.launch.fsr} def={d.fsr} />
            <Tri label="HDR" hint="Needs an HDR desktop or Gamescope" bind:value={draft.launch.hdr} def={d.hdr} />
            <Tri label="NTSync" hint="Kernel NT synchronisation (Linux 6.14+)" bind:value={draft.launch.ntsync} def={d.ntsync} />
            <Tri label="DXVK HUD" hint="DXVK's own FPS and GPU overlay" bind:value={draft.launch.dxvk_hud} def={d.dxvk_hud} />
            <Tri label="Disable esync" hint="Troubleshooting only" bind:value={draft.launch.disable_esync} def={d.disable_esync} />
            <Tri label="Disable fsync" hint="Troubleshooting only" bind:value={draft.launch.disable_fsync} def={d.disable_fsync} />
          </div>
        </Section>
      {/if}

      <Section title="Custom launch command" summary={wrapSum} icon={Terminal} changed={L.wrapper !== null}>
        <label class="field">
          <span>Command</span>
          <input class="input mono" value={L.wrapper ?? ""} oninput={(e) => { const v = (e.currentTarget as HTMLInputElement).value; draft.launch.wrapper = v.trim() ? v : null; }} placeholder={d.wrapper || "e.g. PROTON_LOG=1 obs-gamecapture %command% -dx11"} spellcheck="false" />
          <small>Works like Steam's launch options. <code>%command%</code> is replaced by the full game command, including Proton and gamescope. Without it, your text goes in front. Leave empty to use the global command{d.wrapper ? "" : " (none set)"}.</small>
        </label>
        {#if d.wrapper}<button class="btn sm ghost" onclick={() => (draft.launch.wrapper = "%command%")}>Don't use the global command for this game</button>{/if}
      </Section>

      <Section title="Environment variables" summary={envSum} icon={Variable} changed={draft.env.length > 0}>
        {#each draft.env as kv, i}
          <div class="env">
            <input class="input mono" bind:value={kv[0]} placeholder="NAME" spellcheck="false" />
            <input class="input mono" bind:value={kv[1]} placeholder="value" spellcheck="false" />
            <button class="btn icon ghost" onclick={() => draft.env.splice(i, 1)} aria-label="Remove variable"><Trash2 size={16} /></button>
          </div>
        {/each}
        <div><button class="btn sm" onclick={() => draft.env.push(["", ""])}><Plus size={15} /> Add variable</button></div>
        {#if d.env.length}<p class="hint">Also applied from global settings: {d.env.map((e) => e[0]).join(", ")}</p>{/if}
      </Section>

      <Section title="Scripts" summary={scriptSum} icon={ScrollText} changed={!!(draft.pre_launch || draft.post_exit)}>
        <div class="grid2">
          <label class="field"><span>Before launch</span><textarea class="input" rows="3" bind:value={draft.pre_launch} placeholder="Runs with sh, up to 60 s"></textarea></label>
          <label class="field"><span>After exit</span><textarea class="input" rows="3" bind:value={draft.post_exit} placeholder="e.g. rsync saves somewhere"></textarea></label>
        </div>
      </Section>
    {/if}

    <Section title="Full command" summary="The exact command Kestrel runs" icon={Code}>
      <div class="cmd"><code>{command}</code><button class="btn sm icon ghost" onclick={copy} aria-label="Copy command"><Copy size={15} /></button></div>
      {#if dirty}<p class="hint">Save to update the command.</p>{/if}
    </Section>
  </div>
</div>

{#if dirty}
  <div class="savebar">
    <span>Unsaved changes</span>
    <button class="btn ghost" onclick={() => (draft = structuredClone($state.snapshot(game)) as Game)}>Discard</button>
    <button class="btn primary" onclick={save}>Save changes</button>
  </div>
{/if}

<style>
  .launch { display: grid; gap: 10px; max-width: 980px; padding-bottom: 40px; }
  .top { display: flex; align-items: center; justify-content: space-between; gap: 16px; color: var(--text-2); }
  .list { border-top: 1px solid var(--line-soft); }
  .grid2 { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  .field { display: grid; gap: 6px; }
  .field > span { font-size: 12.5px; color: var(--text-2); font-weight: 550; }
  .field small { font-size: 12px; color: var(--muted); }
  .with-btn { display: flex; gap: 8px; }
  .mono { font-family: ui-monospace, "JetBrains Mono", monospace; font-size: 12.5px; }
  code { font-size: 12px; color: var(--text-2); user-select: text; -webkit-user-select: text; }
  .tools { display: flex; flex-wrap: wrap; gap: 8px; }
  .opts { border-top: 1px solid var(--line-soft); }
  .opts > :global(*) { border-bottom: 1px solid var(--line-soft); }
  .seg-row { display: flex; gap: 8px; }
  .choice { flex: 1; height: 38px; border-radius: 10px; border: 1px solid var(--line); background: var(--bg-2); color: var(--text-2); cursor: pointer; font-weight: 550; }
  .choice.on { border-color: var(--accent); color: var(--text); background: color-mix(in srgb, var(--accent) 8%, var(--bg-2)); }
  .env { display: grid; grid-template-columns: 240px 1fr 36px; gap: 8px; }
  .cmd { display: flex; gap: 10px; align-items: flex-start; padding: 12px 14px; background: var(--bg-2); border: 1px solid var(--line); border-radius: 10px; }
  .cmd code { flex: 1; line-height: 1.6; word-break: break-all; }
  .savebar { position: sticky; bottom: 18px; margin-top: 10px; display: flex; align-items: center; gap: 10px; padding: 10px 10px 10px 18px; width: fit-content; margin-left: auto; background: var(--raised); border: 1px solid var(--line); border-radius: 14px; box-shadow: 0 18px 44px rgb(0 0 0 / 0.5); animation: up 0.2s var(--ease); z-index: 5; }
  .savebar span { color: var(--text-2); margin-right: 8px; }
  @keyframes up { from { opacity: 0; transform: translateY(8px); } }
  @media (max-width: 1100px) { .grid2 { grid-template-columns: 1fr; } }
</style>
