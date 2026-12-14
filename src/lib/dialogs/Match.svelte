<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { Search } from "@lucide/svelte";
  import { api, type MetaSource, type SearchHit } from "../api";
  import { app } from "../state.svelte";
  import Modal from "../components/Modal.svelte";

  let { id }: { id: number } = $props();
  const game = $derived(app.byId(id));
  const sources: { id: MetaSource; label: string; hint: string }[] = [
    { id: "steam", label: "Steam", hint: "Most PC games. Includes ProtonDB ratings." },
    { id: "gog", label: "GOG", hint: "GOG releases and classics that aren't on Steam." },
    { id: "vndb", label: "VNDB", hint: "Visual novels, including ones never released in the West." },
  ];
  let source = $state<MetaSource>(untrack(() => (app.byId(id)?.metadata_source === "gog" || app.byId(id)?.metadata_source === "vndb" ? app.byId(id)!.metadata_source : "steam") as MetaSource));
  let term = $state(untrack(() => app.byId(id)?.title ?? ""));
  let hits = $state<SearchHit[]>([]);
  let loading = $state(false);
  let rename = $state(true);
  let applying = $state<string | null>(null);
  let searched = $state(false);

  async function search() {
    if (!term.trim()) return;
    loading = true;
    try { hits = await api.searchMetadata(term.trim(), source); } catch (e) { hits = []; app.toast(String(e), "error"); }
    loading = false; searched = true;
  }
  onMount(search);
  function pickSource(s: MetaSource) { source = s; hits = []; search(); }

  async function pick(h: SearchHit) {
    applying = h.id;
    try {
      await api.applyMetadata(id, h.source, h.id, rename ? h.name : undefined);
      await app.refreshGame(id);
      app.toast(`Matched to ${h.name}`, "success");
      app.dialog = null;
    } catch (e) { app.toast(String(e), "error"); }
    applying = null;
  }
</script>

<Modal title="Find metadata{game ? ` for ${game.title}` : ''}" onclose={() => (app.dialog = null)} width={640}>
  <div class="sources" role="tablist">
    {#each sources as s}<button role="tab" aria-selected={source === s.id} class:on={source === s.id} onclick={() => pickSource(s.id)}>{s.label}</button>{/each}
  </div>
  <p class="hint">{sources.find((s) => s.id === source)?.hint}</p>
  <form class="search" onsubmit={(e) => { e.preventDefault(); search(); }}>
    <Search size={16} />
    <input bind:value={term} placeholder="Search {sources.find((s) => s.id === source)?.label}" spellcheck="false" />
    <button class="btn sm" type="submit" disabled={loading}>{loading ? "Searching…" : "Search"}</button>
  </form>
  <label class="rename"><input type="checkbox" bind:checked={rename} /> Use the store's title</label>
  <ul class="hits">
    {#each hits as h (h.source + h.id)}
      <li>
        <button onclick={() => pick(h)} disabled={applying !== null}>
          {#if h.image}<img src={h.image} alt="" class:tall={h.source === "vndb"} />{:else}<span class="ph"></span>{/if}
          <span class="name">{h.name}{#if h.year}<small>{h.year}</small>{/if}</span>
          <span class="hint num">{applying === h.id ? "Applying…" : h.source === "steam" ? `App ${h.id}` : h.id}</span>
        </button>
      </li>
    {:else}
      {#if searched && !loading}<li class="none">No results. Try a shorter name, drop subtitles and editions, or another source.</li>{/if}
    {/each}
  </ul>
</Modal>

<style>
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
  img.tall { width: 45px; height: 60px; }
  .name { flex: 1; font-weight: 600; display: grid; }
  .name small { font-weight: 500; color: var(--muted); font-size: 12px; }
  .none { color: var(--muted); padding: 16px 8px; }
</style>
