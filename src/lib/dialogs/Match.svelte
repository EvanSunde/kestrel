<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { Search } from "@lucide/svelte";
  import { api, type MetaSource, type SearchHit } from "../api";
  import { app } from "../state.svelte";
  import Modal from "../components/Modal.svelte";

  let { id }: { id: number } = $props();
  const game = $derived(app.byId(id));
  const sources: { id: MetaSource; label: string; hint: string }[] = [
    { id: "openvgdb", label: "ROMs", hint: "OpenVGDB · Search releases, descriptions and box art. The first search caches a 9 MB download." },
    { id: "libretro", label: "Libretro", hint: "Choose a console to find alternate box art. Your title and game details stay unchanged." },
    { id: "steam", label: "Steam", hint: "Most PC games. Includes ProtonDB ratings." },
    { id: "gog", label: "GOG", hint: "GOG releases and classics that aren't on Steam." },
    { id: "vndb", label: "VNDB", hint: "Visual novels, including ones never released in the West." },
  ];
  const consoles = [
    ["GBA","Game Boy Advance","Nintendo_-_Game_Boy_Advance","gba"],
    ["GB","Game Boy","Nintendo_-_Game_Boy","gb"],
    ["GBC","Game Boy Color","Nintendo_-_Game_Boy_Color","gbc"],
    ["NES","NES","Nintendo_-_Nintendo_Entertainment_System","nes"],
    ["SNES","SNES","Nintendo_-_Super_Nintendo_Entertainment_System","sfc smc"],
    ["N64","Nintendo 64","Nintendo_-_Nintendo_64","n64 v64 z64"],
    ["NDS","Nintendo DS","Nintendo_-_Nintendo_DS","nds"],
    ["NGC","GameCube","Nintendo_-_GameCube","gcm rvz"],
    ["MD","Mega Drive / Genesis","Sega_-_Mega_Drive_-_Genesis","md gen"],
    ["GG","Game Gear","Sega_-_Game_Gear","gg"],
    ["SMS","Master System","Sega_-_Master_System_-_Mark_III","sms"],
    ["PSX","PlayStation","Sony_-_PlayStation","cue"],
    ["PSP","PSP","Sony_-_PlayStation_Portable","cso"],
    ["2600","Atari 2600","Atari_-_2600","a26"],
    ["PCE","PC Engine","NEC_-_PC_Engine_-_TurboGrafx_16","pce"],
  ];
  let system = $state(untrack(() => {
    const ext = game?.exe.split(".").pop()?.toLowerCase();
    return consoles.find(row => row[3].split(" ").includes(ext ?? ""))?.[0] ?? "";
  }));
  let source = $state<MetaSource>(untrack(() => {
    if (game?.metadata_source === "gog" || game?.metadata_source === "vndb") return game.metadata_source;
    return game?.origin === "rom" || game?.metadata_source.startsWith("openvgdb:") ? "openvgdb" : "steam";
  }));
  const rom = $derived(source === "openvgdb" || source === "libretro");
  let term = $state(untrack(() => app.byId(id)?.title ?? ""));
  let hits = $state<SearchHit[]>([]);
  let loading = $state(false);
  let rename = $state(true);
  let applying = $state<string | null>(null);
  let searched = $state(false);

  let request = 0;
  let error = $state("");
  async function search() {
    const seq = ++request;
    error = ""; hits = []; searched = false;
    loading = false;
    if (!term.trim() || (source === "libretro" && !system)) return;
    loading = true;
    try {
      const platform = source === "libretro" ? consoles.find(c => c[0] === system)?.[2] ?? "" : system;
      const result = rom ? await api.searchRoms(term.trim(),platform,source) : await api.searchMetadata(term.trim(),source);
      if (seq === request) hits = result;
    } catch (e) { if (seq === request) error = String(e); }
    finally { if (seq === request) {loading = false; searched = true;} }
  }
  onMount(() => { if (source !== "openvgdb" || app.settings?.auto_metadata) search(); });
  function pickSource(s: MetaSource) { source = s; search(); }

  async function pick(h: SearchHit) {
    applying = h.id;
    try {
      await api.applyMetadata(id, h.source, h.id, rename && h.source !== "libretro" ? h.name : undefined);
      await app.refreshGame(id);
      app.toast(`Matched to ${h.name}`, "success");
      app.dialog = null;
    } catch (e) { app.toast(String(e), "error"); }
    applying = null;
  }
</script>

<Modal title="Find metadata{game ? ` for ${game.title}` : ''}" onclose={() => (app.dialog = null)} width={640}>
  <div class="sources" role="tablist">
    {#each sources as s}<button role="tab" aria-selected={source === s.id} disabled={!!applying} class:on={source === s.id} onclick={() => pickSource(s.id)}>{s.label}</button>{/each}
  </div>
  <p class="hint">{sources.find((s) => s.id === source)?.hint}</p>
  {#if rom}
    <select class="input platform" aria-label="Console" value={system} onchange={e => { system = e.currentTarget.value; search(); }}>
      <option value="">{source === "libretro" ? "Choose a console" : "All consoles"}</option>
      {#each consoles as row}<option value={row[0]}>{row[1]}</option>{/each}
    </select>
  {/if}
  <form class="search" onsubmit={(e) => { e.preventDefault(); search(); }}>
    <Search size={16} />
    <input bind:value={term} placeholder="Search {sources.find((s) => s.id === source)?.label}" spellcheck="false" />
    <button class="btn sm" type="submit" disabled={loading || !term.trim() || (source === "libretro" && !system)}>{loading ? "Searching…" : "Search"}</button>
  </form>
  {#if source !== "libretro"}<label class="rename"><input type="checkbox" bind:checked={rename} /> Use the matched title</label>{/if}
  {#if error}<p role="alert">{error}</p>{/if}
  <ul class="hits">
    {#each hits as h (h.source + h.id)}
      <li>
        <button onclick={() => pick(h)} disabled={applying !== null}>
          {#if h.image}<img src={h.image} loading="lazy" alt="" class:tall={h.source === "vndb" || rom} onerror={e => e.currentTarget.setAttribute("hidden","")} />{:else}<span class="ph"></span>{/if}
          <span class="name">{h.name}{#if h.year}<small>{h.year}</small>{/if}</span>
          <span class="hint num">{applying === h.id ? "Applying…" : h.source === "steam" ? `App ${h.id}` : rom ? "Select" : h.id}</span>
        </button>
      </li>
    {:else}
      {#if searched && !loading && !error}<li class="none">No results. Try a shorter name, drop subtitles and editions, or another source.</li>{/if}
    {/each}
  </ul>
</Modal>

<style>
  .platform { margin-bottom:10px }
  .sources { display: flex; gap: 4px; margin-bottom: 8px; }
  .sources button { border: 0; background: transparent; color: var(--muted); height: 32px; padding: 0 14px; border-radius: 8px; cursor: pointer; font-weight: 600; }
  .sources button.on { background: var(--raised-2); color: var(--text); }
  .hint { margin-bottom: 12px; }
  .search { display: flex; align-items: center; gap: 8px; height: 42px; padding: 0 6px 0 12px; background: var(--bg-2); border: 1px solid var(--line); border-radius: 10px; color: var(--muted); }
  .search:focus-within { border-color: var(--accent); }
  .search input { flex: 1; border: 0; background: transparent; outline: none; color: var(--text); user-select: text; -webkit-user-select: text; }
  .rename { display: flex; gap: 8px; align-items: center; margin: 12px 0; color: var(--text-2); font-size: 13px; }
  .hits { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }
  .hits button { width: 100%; display: flex; align-items: center; gap: 14px; padding: 8px; border-radius: 10px; border: 0; background: transparent; color: inherit; cursor: pointer; text-align: left; }
  .hits button:hover, .hits button:focus { background: var(--raised); }
  img, .ph { width: 120px; height: 45px; object-fit: cover; border-radius: 6px; background: var(--raised); flex-shrink: 0; }
  img.tall { width: 66px; height: 84px; object-fit:contain }
  .name { flex: 1; font-weight: 600; display: grid; }
  .name small { font-weight: 500; color: var(--muted); font-size: 12px; }
  .none { color: var(--muted); padding: 16px 8px; }
</style>
