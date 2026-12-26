<script lang="ts">
  import { Compass, ExternalLink, Search } from "@lucide/svelte";
  import { api, call, openUrl, type SearchHit } from "../api";
  import { app } from "../state.svelte";
  import { combine, profile } from "../recommend";
  import Cover from "../components/Cover.svelte";

  const taste = $derived(profile(app.games));
  let online = $state(false), busy = $state(false), unplayed = $derived(app.discoverUnplayed);
  let term = $state(""), message = $state("");
  let results = $state.raw<ReturnType<typeof combine>>([]);
  const picks = $derived(taste.picks.filter(p => !unplayed || !p.game.playtime));
  const count = $derived(app.discoverLimit);

  async function browse(search = false) {
    busy = true;
    results = [];
    message = "";
    try {
      if (search) {
        results = combine(app.games, [{hits:await api.searchMetadata(term.trim(), "steam")}]);
      } else {
        const groups = await Promise.allSettled(taste.seeds.map(async seed => ({
          seed, hits:await call<SearchHit[]>("similar_games", {appid:seed.game.steam_appid})
        })));
        results = combine(app.games, groups.flatMap(g => g.status === "fulfilled" ? [g.value] : []));
        if (groups.every(g => g.status === "rejected")) message = "Couldn’t load Steam recommendations. Try a title search or check your connection.";
      }
      if (!message && !results.length) message = "No new titles found. Try another search.";
    } catch(e) { message = String(e); }
    finally { busy = false; }
  }
</script>

<div class="discover">
  <header>
    <h1>Discover</h1>
    <div class="seg">
      <button aria-pressed={!online} class:on={!online} onclick={() => online = false}>In your library</button>
      <button aria-pressed={online} class:on={online} onclick={() => online = true}>Find new games</button>
    </div>
  </header>
  {#if !online}
    <div class="intro">
      <div><h2>What to play next</h2>
        <p>Your favorites, ratings, play history and status shape these picks on this device.</p>
      </div>
      <button class="btn sm" aria-pressed={unplayed} class:primary={unplayed} onclick={() => app.discoverUnplayed = !unplayed}>Unplayed only</button>
    </div>
    <div class="grid">
      {#each picks.slice(0,count) as {game,reason} (game.id)}
        <button class="pick" onclick={() => app.go({name:"game",id:game.id})}>
          <span class="image"><Cover {game} kind="hero" mini /></span>
          <span class="copy">
            <small>{game.status === "none" ? (game.playtime ? "Played" : "Unplayed") : game.status}</small>
            <strong>{game.title}</strong>
            <span>{reason}</span>
          </span>
        </button>
      {:else}<p>No matching games. Add games or browse new titles on Steam.</p>{/each}
    </div>
    {#if picks.length > count}<button class="btn" onclick={() => app.discoverLimit += 12}>Show more</button>{/if}
  {:else}
    <section class="panel">
      <h2>Explore Steam</h2>
      {#if taste.seeds.length}
        <p>Find games similar to <b>{taste.seeds.map(s => s.game.title).join(", ")}</b>. Kestrel sends these Steam IDs to the store and ranks results locally.</p>
        <button class="btn primary" disabled={busy} onclick={() => browse()}><Compass size={16} /> Get recommendations</button>
      {:else}
        <p>Play, rate or favorite a Steam-matched game for personalized suggestions.</p>
      {/if}
      <form onsubmit={e => { e.preventDefault(); if (!busy && term.trim()) browse(true); }}>
        <input class="input" placeholder="Search Steam by title" aria-label="Search Steam" bind:value={term} />
        <button class="btn" disabled={busy || !term.trim()}><Search size={16} /> Search</button>
      </form>
    </section>
    {#if busy}<p>Looking for games…</p>{/if}
    {#if message}<p role="status">{message}</p>{/if}
    <div class="grid">
      {#each results as {hit,reasons} (hit.id)}
        <button class="pick" onclick={() => openUrl("https://store.steampowered.com/app/" + hit.id + "/")}>
          <span class="image">{#if hit.image}<img src={hit.image} alt="" loading="lazy" onerror={e => e.currentTarget.setAttribute("hidden","")} />{/if}</span>
          <span class="copy">
            <small>Steam <ExternalLink size={12} /></small>
            <strong>{hit.name}</strong>
            {#if reasons.length}<span>Similar to {reasons.join(" and ")}</span>{/if}
          </span>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .discover { padding:8px 36px 50px; max-width:1480px; margin:auto }
  header,.intro,form { display:flex; align-items:center; justify-content:space-between; flex-wrap:wrap; gap:12px; margin-bottom:20px }
  h1,h2,p { margin:0 }
  h2 { font-size:18px }
  p,.copy { color:var(--text-2) }
  section { padding:20px; margin-bottom:20px }
  section p { margin:6px 0 16px; max-width:75ch }
  form { margin:16px 0 0; max-width:590px }
  input { flex:1 }
  .grid { display:grid; gap:18px; grid-template-columns:repeat(auto-fill,minmax(min(255px,100%),1fr)); margin-bottom:18px }
  .pick { background:var(--surface); padding:0; border:1px solid var(--line); border-radius:var(--r-md); overflow:hidden; display:flex; flex-direction:column; text-align:left; cursor:pointer; transition:transform .18s var(--ease), border-color .18s }
  .pick:hover,.pick:focus-visible { transform:translateY(-3px); border-color:var(--accent) }
  .copy { display:grid; gap:4px; padding:14px 16px 18px; font-size:13px; overflow-wrap:anywhere }
  .copy strong { font:650 18px var(--display); color:var(--text) }
  small { text-transform:uppercase; font-weight:650; letter-spacing:.07em; color:var(--accent); display:flex; align-items:center; gap:6px }
  .image { width:100%; aspect-ratio:2.15; overflow:hidden; display:block; background:var(--raised) }
  img { width:100%; height:100%; object-fit:cover }
</style>
