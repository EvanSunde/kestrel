<script lang="ts">
  import { call, openUrl, type Game } from "../api";
  import { duration } from "../format";

  let { game }: { game: Game } = $props();
  type Estimate = { source: string; url: string; times: [string,number][] };
  let requested = $state(false);
  const estimate = $derived.by(() => {
    if (game.vndb_id && game.vndb_minutes) {
      return Promise.resolve<Estimate>({source:"VNDB", url:"https://vndb.org/" + game.vndb_id, times:[["Reading time", game.vndb_minutes]]});
    }
    game.gog_id; game.title;
    return call<Estimate | null>("beat_times", { id: game.id, lookup: requested });
  });
</script>
<section class="panel">
  <h3>Time to beat</h3>
  {#await estimate}
    <small>Checking estimates…</small>
  {:then data}
    {#if data}
      {#each data.times as [label, minutes]}
        <div><span>{label}</span><strong class="num">{duration(minutes * 60)}</strong></div>
      {/each}
      <button class="btn ghost sm" onclick={() => openUrl(data.url)}>{data.source} ↗</button>
    {:else if requested}
      <small>No matching estimate available.</small>
    {:else}
      <button class="btn sm" onclick={() => requested = true}>{game.vndb_id ? "Check VNDB" : "Look up on GOG"}</button>
    {/if}
  {:catch error}
    <small title={String(error)}>Lookup failed.</small>
    <button class="btn sm" onclick={() => requested = false}>Reset</button>
  {/await}
  {#if requested}
    <button class="btn ghost sm" onclick={() => openUrl("https://howlongtobeat.com/?q=" + encodeURIComponent(game.title))}>Search HowLongToBeat ↗</button>
  {/if}
</section>
<style>
  section { padding:16px; display:grid; gap:8px }
  h3 { margin:0 0 4px; font-size:16px }
  div { display:flex; justify-content:space-between; color:var(--text-2) }
  strong { color:var(--text) }
  small { color:var(--muted) }
</style>
