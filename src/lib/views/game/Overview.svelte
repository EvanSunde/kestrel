<script lang="ts">
  import BeatTimes from "../../components/BeatTimes.svelte";
  import { untrack } from "svelte";
  import { api, type Game, type GameStats } from "../../api";
  import { app } from "../../state.svelte";
  import { date, duration, hours, localDay } from "../../format";

  let { game }: { game: Game } = $props();
  let stats = $state<GameStats | null>(null);
  let notes = $state(untrack(() => game.notes));
  let adjust = $state(false);
  let adjustH = $state(0);

  $effect(() => {
    game.playtime;
    let active = true;
    api.gameStats(game.id).then(result => { if (active) stats = result; });
    return () => { active = false; };
  });

  const maxWeek = $derived(Math.max(1, ...(stats?.weeks.map((w) => w.seconds) ?? [1])));

  async function saveAdjust() {
    const secs = Math.round(adjustH * 3600);
    if (secs) await api.adjustPlaytime(game.id, secs);
    adjust = false;
    app.toast(secs > 0 ? `Added ${adjustH} h` : `Removed ${Math.abs(adjustH)} h`, "success");
    adjustH = 0;
  }
</script>

<div class="ov">
  <div class="main">
    {#if game.description}<p class="desc">{game.description}</p>{/if}

    <dl class="details">
      {#if game.developer}<div><dt>Developer</dt><dd>{game.developer}</dd></div>{/if}
      {#if game.publisher && game.publisher !== game.developer}<div><dt>Publisher</dt><dd>{game.publisher}</dd></div>{/if}
      {#if game.release_date}<div><dt>Released</dt><dd>{game.release_date}</dd></div>{/if}
      {#if game.metacritic}<div><dt>{game.metadata_source === "vndb" ? "VNDB" : "Metacritic"}</dt><dd class="num">{game.metacritic}</dd></div>{/if}
      <div><dt>Added</dt><dd>{new Date(game.added_at * 1000).toLocaleDateString()}</dd></div>
      <div class="wide-dd"><dt>Location</dt><dd class="path">{game.install_dir || "—"}</dd></div>
    </dl>

    {#if game.genres.length || game.tags.length}
      <div class="tags">
        {#each game.genres as g}<button class="tag genre" onclick={() => app.library("all", g)}>{g}</button>{/each}
        {#each game.tags as t}<span class="tag">{t}</span>{/each}
      </div>
    {/if}

    {#if game.metadata_source === "none"}
      <div class="nomatch">
        <span>No store match yet, so there's no art or description.</span>
        <button class="btn sm" onclick={() => (app.dialog = { kind: "match", id: game.id })}>Find metadata</button>
      </div>
    {/if}

    <div class="row2">
      <div class="field">
        <span class="lbl">Your rating</span>
        <div class="stars" role="radiogroup" aria-label="Rating">
          {#each [1, 2, 3, 4, 5] as n}
            <button role="radio" aria-checked={game.rating === n} class:on={(game.rating ?? 0) >= n} onclick={() => app.save({ ...game, rating: game.rating === n ? null : n })} aria-label="{n} of 5">★</button>
          {/each}
        </div>
      </div>
    </div>

    <label class="field">
      <span>Notes</span>
      <textarea class="input notes" rows="3" bind:value={notes} onblur={() => notes !== game.notes && app.save({ ...game, notes })} placeholder="Builds, codes, where you left off…"></textarea>
    </label>
  </div>

  <aside class="side">
    <div class="panel play">
      <div class="big">
        <span class="h num">{hours(game.playtime)}</span>
        <span class="u">hours played</span>
      </div>
      {#if game.imported_playtime > 0}<small class="hint">Includes {duration(game.imported_playtime, true)} imported from Lutris or Steam</small>{/if}
      {#if stats}
        <div class="mini">
          <button onclick={() => app.sessions(stats!.weeks.at(-1)!.date, 7, {gameId:game.id})}><span class="num">{duration(stats.this_week, true)}</span><small>This week</small></button>
          <div><span class="num">{duration(stats.this_month, true)}</span><small>This month</small></div>
          <div><span class="num">{duration(stats.avg_session, true)}</span><small>Avg session</small></div>
          <div><span class="num">{duration(stats.longest_session, true)}</span><small>Longest</small></div>
        </div>
        <div class="weeks" aria-label="Playtime per week, last 16 weeks">
          {#each stats.weeks as w}
            <button onclick={() => app.sessions(w.date, 7, {gameId: game.id})} class="bar" style="height:{Math.max(3, (w.seconds / maxWeek) * 100)}%" class:zero={!w.seconds} title="Week of {w.date}: {duration(w.seconds)}"></button>
          {/each}
        </div>
        <div class="axis"><span>15 weeks ago</span><span>This week</span></div>
      {/if}
      {#if adjust}
        <div class="adjust">
          <input class="input" type="number" step="0.5" bind:value={adjustH} aria-label="Hours to add (negative to remove)" />
          <button class="btn sm primary" onclick={saveAdjust}>Apply</button>
          <button class="btn sm ghost" onclick={() => (adjust = false)}>Cancel</button>
        </div>
        <small class="hint">Hours to add, e.g. time played in another launcher. Use a negative number to remove.</small>
      {:else}
        <button class="link" onclick={() => (adjust = true)}>Adjust playtime</button>
      {/if}
    </div>

    <BeatTimes {game} />
    {#if stats?.sessions.length}
      <div class="panel sessions">
        <h3>Recent sessions</h3>
        <ul>
          {#each stats.sessions.slice(0, 8) as s}
            <li><button onclick={() => app.sessions(localDay(new Date(s.started_at * 1000)), 1, {gameId: game.id})}><span>{date(s.started_at)}</span><span class="num">{duration(s.duration)}</span></button></li>
          {/each}
        </ul>
        {#if stats.first_played}<small class="hint">First played {new Date(stats.first_played * 1000).toLocaleDateString()}</small>{/if}
      </div>
    {/if}
  </aside>
</div>

<style>
  .ov { display: grid; grid-template-columns: minmax(0, 1fr) 360px; gap: 40px; align-items: start; }
  .main { display: grid; gap: 22px; max-width: 760px; }
  .desc { font-size: 16px; line-height: 1.65; color: var(--text-2); max-width: 68ch; }
  .details { display: grid; grid-template-columns: repeat(auto-fill, minmax(180px, 1fr)); gap: 14px 24px; margin: 0; }
  .details .wide-dd { grid-column: span 2; }
  .details dt { font-size: 12.5px; color: var(--muted); }
  .details dd { margin: 2px 0 0; font-weight: 550; }
  .path { word-break: break-all; font-size: 13px; user-select: text; -webkit-user-select: text; }
  .tags { display: flex; gap: 8px; flex-wrap: wrap; }
  .genre { border: 0; cursor: pointer; color: var(--text); background: color-mix(in srgb, var(--glow, var(--accent)) 16%, var(--raised)); }
  .nomatch { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 12px 14px; border-radius: 12px; border: 1px dashed var(--line); color: var(--text-2); }
  .row2 { display: flex; }
  .field { display: grid; gap: 6px; }
  .field > span, .lbl { font-size: 12.5px; color: var(--text-2); font-weight: 550; }
  .stars { display: flex; gap: 2px; height: 36px; align-items: center; }
  .stars button { border: 0; background: none; font-size: 24px; color: var(--raised-2); cursor: pointer; padding: 0 3px; line-height: 1; }
  .stars button.on { color: var(--accent); }
  .stars button:hover { transform: scale(1.12); }
  .notes { font-family: var(--font); font-size: 14px; }

  .side { display: grid; gap: 16px; }
  .panel { padding: 20px; }
  .big { display: flex; align-items: baseline; gap: 10px; }
  .big .h { font-family: var(--display); font-size: 52px; font-weight: 700; letter-spacing: -0.03em; line-height: 1; }
  .big .u { color: var(--muted); }
  .mini button { display:grid; background:none; border:0; padding:0; text-align:left; cursor:pointer }
  .mini button:hover { color:var(--accent) }
  .mini { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin: 18px 0; }
  .mini div { display: grid; }
  .mini span { font-weight: 650; font-size: 15px; }
  .mini small { color: var(--muted); font-size: 12px; }
  .weeks { display: flex; align-items: flex-end; gap: 4px; height: 70px; }
  .bar:hover { background: var(--accent) }
  .bar { cursor:pointer; border:0; padding:0; flex: 1; background: color-mix(in srgb, var(--glow, var(--accent)) 80%, white 0%); border-radius: 3px 3px 1px 1px; min-height: 2px; }
  .bar.zero { background: var(--raised-2); }
  .axis { display: flex; justify-content: space-between; font-size: 11.5px; color: var(--faint); margin-top: 6px; }
  .link { border: 0; background: none; padding: 0; margin-top: 14px; color: var(--muted); cursor: pointer; font-size: 13px; text-decoration: underline; text-underline-offset: 3px; }
  .link:hover { color: var(--text); }
  .adjust { display: flex; gap: 8px; margin-top: 14px; }
  .adjust .input { width: 100px; }
  .sessions h3 { margin-bottom: 10px; }
  .sessions ul { list-style: none; padding: 0; margin: 0 0 10px; display: grid; }
  .sessions button:hover { color:var(--accent) }
  .sessions button { cursor:pointer; border:0; background:none; width:100%; display: flex; justify-content: space-between; padding: 7px 0; border-bottom: 1px solid var(--line-soft); font-size: 13.5px; }
  .sessions li span:first-child { color: var(--text-2); }
  @media (max-width: 1200px) { .ov { grid-template-columns: 1fr; } }
</style>
