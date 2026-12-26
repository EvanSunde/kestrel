<script lang="ts">
  import { call, type Session } from "../api";
  import { app, type SessionQuery } from "../state.svelte";
  import { duration, localDay } from "../format";
  import Modal from "../components/Modal.svelte";

  let { query }: { query: SessionQuery } = $props();
  let offset = $state(0);
  let limit = $state(50);
  const day = (date: string, n: number) => {
    const d = new Date(date + "T12:00:00");
    d.setDate(d.getDate() + n);
    return d;
  };
  const start = $derived(day(query.date, offset));
  const last = $derived(day(query.date, offset + query.days - 1));
  const rows = $derived(call<(Session & { seconds: number })[]>("session_detail", { ...query, date: localDay(start) }));
  const time = (ts: number) => new Date(ts * 1000).toLocaleString(undefined, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  function move(n: number) { limit = 50; offset += n * query.days; }
  function open(id: number) { app.dialog = null; app.go({name: "game", id}); }
</script>
<Modal title={query.gameId ? app.byId(query.gameId)?.title + " · Sessions" : "Sessions"} onclose={() => app.dialog = null}>
  <div class="period">
    <button class="btn sm" onclick={() => move(-1)} aria-label="Previous period">‹</button>
    <b>{start.toLocaleDateString()}{query.days > 1 ? " – " + last.toLocaleDateString() : ""}</b>
    <button class="btn sm" onclick={() => move(1)} disabled={localDay(last) >= localDay(new Date())} aria-label="Next period">›</button>
  </div>
  {#if query.hour != null}<strong>{query.hour}:00 – {query.hour}:59</strong>{/if}
  {#if query.weekday != null}<strong>{["Monday","Tuesday","Wednesday","Thursday","Friday","Saturday","Sunday"][query.weekday]}</strong>{/if}
  {#await rows}
    <p>Loading…</p>
  {:then list}
    <p class="hint">{list.length} {list.length === 1 ? "session" : "sessions"} {#if list.length}· {duration(list.reduce((n,s) => n + s.seconds, 0))} in this period{/if}</p>
    {#each list.slice(0, limit) as s}
      <button class="session" onclick={() => open(s.game_id)}>
        <span>{app.byId(s.game_id)?.title}
          <small>{time(s.started_at)} – {time(s.ended_at)}</small>
        </span>
        <span class="num">{duration(s.seconds)}{#if s.duration !== s.seconds}<small>of {duration(s.duration)}</small>{/if}</span>
      </button>
    {/each}
    {#if limit < list.length}<button class="btn" onclick={() => limit += 50}>Show more</button>{/if}
  {:catch error}<p>{String(error)}</p>{/await}
</Modal>
<style>
  .period,.session { display:flex; justify-content:space-between; gap:10px; align-items:center }
  .session { cursor:pointer; background:none; border:0; width:100%; text-align:left; padding:12px 6px; border-bottom:1px solid var(--line-soft) }
  .session:hover { color:var(--accent); background:var(--raised) }
  small { display:block; color:var(--muted); margin-top:4px }
  .num { text-align:right; flex-shrink:0 }
</style>
