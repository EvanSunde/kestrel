<script lang="ts">
  import { onMount } from "svelte";
  import { app } from "../state.svelte";
  import { call, pickFolder, pickFile, openUrl, type Game, type Status } from "../api";
  import { duration } from "../format";

  let folder = $state(""), emulator = $state(""), args = $state("");
  let busy = $state(false), result = $state("");
  async function importRoms() {
    busy = true;
    try {
      const n = await call<number>("import_roms", { folder, emulator, args });
      result = n ? "Added " + n + (n === 1 ? " game." : " games.") : "No new ROMs found.";
    } catch (e) { result = String(e); }
    finally { busy = false; await app.refresh(); }
  }

  type Entry = { id: string; vote: number | null; labels: { label: string }[]; vn: { title: string; length_minutes: number | null } };
  let user = $state<string | null>(null), token = $state(""), loading = $state(false);
  let page = $state(0);
  let list = $state<{ results: Entry[]; more: boolean } | null>(null);
  onMount(() => { call<string | null>("vndb_account", {disconnect:false}).then(name => user = name); });

  async function connect() {
    loading = true;
    try {
      user = await call<string>("vndb_login", {token:token.trim()});
      await load(1);
    } catch(e) { app.toast(String(e), "error"); }
    finally { loading = false; token = ""; }
  }
  async function disconnect() {
    await call("vndb_account", {disconnect:true});
    user = list = null;
    page = 0;
  }
  async function load(n:number) {
    loading = true;
    try {
      list = await call("vndb_list", {page:n});
      page = n;
    } catch(e) { app.toast(String(e), "error"); }
    finally { loading = false; }
  }
  function match(entry:Entry) {
    return app.games.find(g => g.vndb_id === entry.id) ??
      app.games.find(g => !g.vndb_id && g.title.toLowerCase() === entry.vn.title.toLowerCase());
  }
  async function apply(entry: Entry, game: Game) {
    const statuses: Record<string,Status> = {finished:"completed", playing:"playing", dropped:"dropped", wishlist:"backlog", stalled:"backlog"};
    const status = entry.labels.map(l => statuses[l.label.toLowerCase()]).find(Boolean) ?? game.status;
    const rating = entry.vote ? Math.max(1, Math.round(entry.vote / 20)) : game.rating;
    const {ok} = await app.confirm({ title:"Update " + game.title + "?", body:"Local status will be " + status + " and rating " + (rating ? rating + "/5" : "unset") + ". Your VNDB list stays unchanged.", confirm:"Apply" });
    if (ok) {
      try { await app.save({...game, status, rating, vndb_id:entry.id, vndb_minutes:entry.vn.length_minutes}); app.toast("Updated " + game.title, "success"); }
      catch(e) { app.toast(String(e), "error"); }
    }
  }
</script>

<h2>ROMs</h2>
<p class="hint">Choose one system folder. Kestrel reads local artwork and descriptions from EmulationStation’s gamelist.xml, or uses filenames. Existing games are skipped.</p>
<div class="row"><input class="input" aria-label="ROM folder" placeholder="ROM folder" bind:value={folder} /><button class="btn" onclick={async () => folder = await pickFolder() ?? folder}>Browse</button></div>
<div class="row"><input class="input" aria-label="Emulator" placeholder="Emulator executable" bind:value={emulator} /><button class="btn" onclick={async () => emulator = await pickFile() ?? emulator}>Browse</button></div>
<div class="row"><input class="input" aria-label="Emulator arguments" placeholder="Optional arguments before the ROM path" bind:value={args} /><button class="btn primary" disabled={busy || !folder || !emulator} onclick={importRoms}>{busy ? "Importing…" : "Import ROMs"}</button></div>
{#if result}<p>{result} <button class="btn sm" onclick={() => app.library("rom")}>View ROMs</button></p>{/if}

<h2>VNDB</h2>
{#if !user}
  <p class="hint">Sign in with a read-only token (listread). Kestrel keeps it in memory until you disconnect or quit.</p>
  <div class="row">
    <input class="input" type="password" autocomplete="off" aria-label="VNDB token" placeholder="VNDB API token" bind:value={token} />
    <button class="btn primary" disabled={!token.trim() || loading} onclick={connect}>Sign in</button>
    <button class="btn" onclick={() => openUrl("https://vndb.org/u/tokens")}>Get token ↗</button>
  </div>
{:else}
  <div class="row"><b>{user}</b>
    <button class="btn" disabled={loading} onclick={() => load(1)}>{loading ? "Loading…" : "My list"}</button>
    <button class="btn ghost" disabled={loading} onclick={disconnect}>Disconnect</button>
  </div>
  {#if list}
    {#each list.results as entry}
      {@const game = match(entry)}
      <div class="row entry">
        <div>
          <button class="btn ghost sm" onclick={() => openUrl("https://vndb.org/" + entry.id)}>{entry.vn.title} ↗</button>
          <small>{entry.labels.map(l => l.label).join(", ")} {entry.vote ? " · " + entry.vote/10 + "/10" : ""} {entry.vn.length_minutes ? " · " + duration(entry.vn.length_minutes * 60) : ""}</small>
        </div>
        {#if game}
          <button class="btn sm" onclick={() => app.go({name:"game",id:game.id})}>Open</button>
          <button class="btn sm" onclick={() => apply(entry,game)}>Apply locally</button>
        {/if}
      </div>
    {:else}<p>Your list is empty.</p>{/each}
    <div class="row"><button class="btn sm" disabled={loading || page < 2} onclick={() => load(page-1)}>Previous</button>{page}<button class="btn sm" disabled={loading || !list.more} onclick={() => load(page+1)}>Next</button></div>
  {/if}
{/if}
<style>
  .row { display:flex; gap:10px; align-items:center; margin:6px 0 }
  input,.entry div { flex:1; min-width:0 }
  .entry { border-top:1px solid var(--line-soft); padding:8px 0 }
  .entry button { white-space:normal; text-align:left }
  small { display:block; color:var(--muted) }
  h2 { font-size:18px; margin:12px 0 0 }
</style>
