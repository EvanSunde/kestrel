<script lang="ts">
  import { onMount } from "svelte";
  import { ChevronLeft, ChevronRight, X } from "@lucide/svelte";
  import { call, type Session } from "../api";
  import { app, type SessionQuery } from "../state.svelte";
  import { duration, localDay } from "../format";
  import { pushHandler } from "../nav";
  import Cover from "../components/Cover.svelte";

  let { query }: { query: SessionQuery } = $props();
  let panel: HTMLElement;
  let close: HTMLButtonElement;
  let offset = $state(0);
  let limit = $state(40);
  const day = (date: string, n: number) => {
    const d = new Date(date + "T12:00:00");
    d.setDate(d.getDate() + n);
    return d;
  };
  const start = $derived(day(query.date, offset));
  const last = $derived(day(query.date, offset + query.days - 1));
  const rows = $derived(call<(Session & { seconds: number })[]>("session_detail", { ...query, date: localDay(start) }));
  const date = (d:Date) => d.toLocaleDateString(undefined,{month:"short",day:"numeric",year:"numeric"});
  const time = (ts: number) => new Date(ts * 1000).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" });
  const byId = $derived(new Map(app.games.map(g => [g.id,g])));
  function move(n: number) { limit = 40; offset += n * query.days; }
  function dismiss() { app.dialog = null; }
  function open(id: number) { dismiss(); app.go({name:"game", id}); }
  function outside(e:PointerEvent) { if (panel && !panel.contains(e.target as Node)) dismiss(); }
  onMount(() => {
    const previous = document.activeElement as HTMLElement | null;
    close.focus({preventScroll:true});
    return pushHandler(b => {
      if (b === "b") { dismiss(); previous?.focus({preventScroll:true}); return true; }
    });
  });
</script>
<svelte:window onpointerdown={outside} />
<div class="drawer" bind:this={panel} data-nav-scope role="dialog" aria-label="Sessions">
  <header>
    <h2>{query.gameId ? byId.get(query.gameId)?.title : "Sessions"}</h2>
    <button class="btn ghost icon sm" bind:this={close} onclick={dismiss} aria-label="Close sessions"><X size={17}/></button>
  </header>
  <div class="period">
    <button class="btn ghost sm icon" onclick={() => move(-1)} aria-label="Previous period"><ChevronLeft size={17}/></button>
    <strong>{date(start)}{query.days > 1 ? " – " + date(last) : ""}</strong>
    <button class="btn ghost sm icon" onclick={() => move(1)} disabled={localDay(last) >= localDay(new Date())} aria-label="Next period"><ChevronRight size={17}/></button>
  </div>
  {#if query.hour != null}<b>{query.hour}:00 – {query.hour}:59</b>{/if}
  {#if query.weekday != null}<b>{["Monday","Tuesday","Wednesday","Thursday","Friday","Saturday","Sunday"][query.weekday]}</b>{/if}
  {#await rows}
    <p>Loading…</p>
  {:then list}
    {#if !list.length}<p>No recorded play in this period.</p>
    {:else}
      {@const total = list.reduce((n,s) => n + s.seconds, 0)}
      <div class="summary">
        <span><strong>{duration(total)}</strong>Played</span>
        <span><strong>{list.length}</strong>Sessions</span>
        <span><strong>{duration(Math.round(total/list.length))}</strong>Average</span>
      </div>
      <div class="entries">
        {#each list.slice(0, limit) as s,i (s.id)}
          {@const g = byId.get(s.game_id)}
          {@const d = new Date(s.started_at * 1000)}
          {#if !i || date(d) !== date(new Date(list[i-1].started_at * 1000))}
            <h3>{date(d)}</h3>
          {/if}
          <button class="session" onclick={() => open(s.game_id)}>
            {#if g}<span class="cover"><Cover game={g} mini/></span>{/if}
            <span class="info"><strong>{g?.title}</strong>
              <small>{time(s.started_at)} – {time(s.ended_at)}</small>
            </span>
            <span class="num">{duration(s.seconds)}{#if s.duration !== s.seconds}<small>of {duration(s.duration)}</small>{/if}</span>
          </button>
        {/each}
        {#if limit < list.length}<button class="btn" onclick={() => limit += 40}>Show more</button>{/if}
      </div>
    {/if}
  {:catch error}<p>{String(error)}</p>{/await}
</div>
<style>
  .drawer { position:fixed; z-index:45; right:16px; top:calc(var(--titlebar) + 12px); width:min(395px,94vw); max-height:calc(100vh - var(--titlebar) - 30px); display:flex; flex-direction:column; padding:16px; gap:12px; background:var(--surface); border:1px solid var(--line); box-shadow:0 16px 58px #0007; border-radius:18px; animation:reveal .18s var(--ease) }
  @keyframes reveal { from { opacity:0; transform:translateX(18px) } }
  .period,header,.session,.summary { display:flex; justify-content:space-between; gap:10px; align-items:center }
  .period { background:var(--bg-2); padding:4px; border-radius:10px; font-size:13px }
  h2 { font-size:19px; line-height:1.25; margin:0 }
  h3 { font:600 12px var(--font); margin:12px 6px 4px; color:var(--muted) }
  .summary { padding:4px 6px; font-size:12px; color:var(--muted) }
  .summary strong { display:block; color:var(--text); font:650 18px var(--display) }
  .summary span:first-child strong { color:var(--accent) }
  .entries { overflow:auto; overscroll-behavior:contain; border-top:1px solid var(--line) }
  .session { cursor:pointer; background:none; border:0; width:100%; text-align:left; padding:8px 6px; border-radius:9px }
  .session:hover { color:var(--accent); background:var(--raised) }
  .info { flex:1; min-width:0 }
  .info strong { display:block; overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
  .cover { width:32px; height:44px; border-radius:5px; overflow:hidden; flex-shrink:0 }
  small { display:block; color:var(--muted); margin-top:3px }
  .num { text-align:right; flex-shrink:0; font-size:13px }
</style>
