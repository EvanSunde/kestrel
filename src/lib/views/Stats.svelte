<script lang="ts">
  import { api, type Overview } from "../api";
  import { app } from "../state.svelte";
  import { duration, hours, ago, date, localDay } from "../format";
  import Cover from "../components/Cover.svelte";
  import Tip, { show, hide } from "../components/Tip.svelte";

  const ranges = [
    { d: 7, t: "7 days" },
    { d: 30, t: "30 days" },
    { d: 90, t: "90 days" },
    { d: 365, t: "Year" },
  ];
  const range = $derived(app.ui.statsRange);
  let o = $state<Overview | null>(null);
  let showTable = $state(false);

  $effect(() => { let active = true; app.games; app.statsRevision; api.stats(range).then((r) => { if (active) o = r; }); return () => { active = false; }; });

  const progressCounts = $derived.by(() => {
    const counts = {backlog:0, completed:0, playing:0, dropped:0};
    for (const g of app.games) if (!g.hidden) counts[app.status(g)]++;
    return counts;
  });
  const delta = $derived(o && o.prev_range_total > 0 ? Math.round(((o.range_total - o.prev_range_total) / o.prev_range_total) * 100) : null);

  // Heatmap: 53 weeks × 7 days, Monday-first columns.
  const heat = $derived.by(() => {
    if (!o) return { weeks: [] as { date: string; seconds: number }[][], months: [] as { i: number; label: string }[], max: 1 };
    const days = o.days.slice(-371);
    const first = new Date(days[0].date + "T12:00:00");
    const pad = (first.getDay() + 6) % 7;
    const cells = [...Array(pad).fill(null), ...days];
    const weeks: any[][] = [];
    for (let i = 0; i < cells.length; i += 7) weeks.push(cells.slice(i, i + 7));
    const months: { i: number; label: string }[] = [];
    let last = -1;
    weeks.forEach((w, i) => {
      const d = w.find(Boolean);
      if (!d) return;
      const m = new Date(d.date + "T12:00:00").getMonth();
      if (m !== last) { months.push({ i, label: new Date(d.date + "T12:00:00").toLocaleString(undefined, { month: "short" }) }); last = m; }
    });
    const vals = days.map((d) => d.seconds).filter((s) => s > 0).sort((a, b) => a - b);
    const max = vals.length ? vals[Math.floor(vals.length * 0.9)] || vals[vals.length - 1] : 1;
    return { weeks, months, max };
  });
  function latest(el: HTMLElement) {
    const frame = requestAnimationFrame(() => el.scrollLeft = el.scrollWidth);
    return { destroy: () => cancelAnimationFrame(frame) };
  }
  function level(s: number) {
    if (!s) return 0;
    const r = s / heat.max;
    return r < 0.25 ? 1 : r < 0.5 ? 2 : r < 0.8 ? 3 : 4;
  }

  const byWeek = $derived(app.ui.statsWeekly || range === 365);
  const bars = $derived.by(() => {
    const out: { date: string; days: number; label: string; seconds: number }[] = [];
    for (const d of o?.days.slice(-range) ?? []) {
      const day = new Date(d.date + "T12:00:00");
      if (!byWeek || !out.length || day.getDay() === 1) {
        out.push({ date: d.date, days: 0, seconds: 0, label: day.toLocaleDateString(undefined, { month: "short", day: "numeric" }) });
      }
      const bar = out[out.length - 1];
      bar.days++;
      bar.seconds += d.seconds;
      if (byWeek && bar.days > 1) bar.label = bar.label.split(" – ")[0] + " – " + day.toLocaleDateString(undefined, { month: "short", day: "numeric" });
    }
    return out;
  });
  function inspect(filters: { hour?: number; weekday?: number } = {}) {
    hide();
    if (o) app.sessions(o.days[o.days.length - o.range_days].date, o.range_days, filters);
  }
  const barMax = $derived(Math.max(60, ...bars.map((b) => b.seconds)));
  const yTicks = $derived.by(() => {
    const h = barMax / 3600;
    const step = h <= 2 ? 0.5 : h <= 6 ? 1 : h <= 12 ? 2 : h <= 30 ? 5 : 10;
    const t = [];
    for (let v = step; v <= h; v += step) t.push(v);
    return t;
  });

  const hourMax = $derived(Math.max(1, ...(o?.hours ?? [1])));
  const wdMax = $derived(Math.max(1, ...(o?.weekdays ?? [1])));
  const topMax = $derived(Math.max(1, ...(o?.top_range.map((t) => t.seconds) ?? [1])));
  const genreMax = $derived(Math.max(1, ...(o?.genres.map((g) => g.seconds) ?? [1])));
  const wd = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
  const peakHour = $derived(o ? o.hours.indexOf(Math.max(...o.hours)) : 0);
</script>

<Tip />

<div class="stats">
  <header>
    <h1>Statistics</h1>
    <div class="seg" role="radiogroup" aria-label="Time range">
      {#each ranges as r}
        <button role="radio" aria-checked={range === r.d} class:on={range === r.d} onclick={() => (app.ui.statsRange = r.d)}>{r.t}</button>
      {/each}
    </div>
  </header>

  {#if !o}
    <p class="muted">Crunching numbers…</p>
  {:else if o.total_sessions === 0 && o.total_playtime === 0}
    <section class="empty panel">
      <h2>Nothing to count yet</h2>
      <p class="muted">Play something from your library. Sessions of at least {app.settings?.min_session_minutes ?? 3} minutes count toward playtime.</p>
    </section>
  {:else}
    <section class="top">
      <div class="hero-num">
        <span class="label">Played in the last {range === 365 ? "year" : `${range} days`}</span>
        <span class="big num">{hours(o.range_total)}<small>hours</small></span>
        <span class="cmp">
          {#if delta !== null}
            <b class:up={delta >= 0} class:down={delta < 0}>{delta >= 0 ? "▲" : "▼"} {Math.abs(delta)}%</b> vs the previous {range === 365 ? "year" : `${range} days`}
          {:else}
            {o.range_sessions} sessions
          {/if}
        </span>
      </div>
      <div class="tiles">
        <div class="tile"><span class="v num">{hours(o.total_playtime)}<small>h</small></span><span class="k">All time</span></div>
        <button class="tile" onclick={() => app.library("played")}><span class="v num">{o.games_played}<small>/ {o.library_size}</small></span><span class="k">Games played</span></button>
        <div class="tile"><span class="v num">{o.current_streak}<small>{o.current_streak === 1 ? "day" : "days"}</small></span><span class="k">Current streak</span></div>
        <div class="tile"><span class="v num">{o.longest_streak}<small>{o.longest_streak === 1 ? "day" : "days"}</small></span><span class="k">Longest streak</span></div>
        <div class="tile"><span class="v num">{duration(o.avg_session)}</span><span class="k">Average session</span></div>
        <div class="tile"><button class="link" onclick={() => app.library("completed")}>{progressCounts.completed} completed</button>
          <button class="link" onclick={() => app.library("backlog")}>{progressCounts.backlog} in backlog</button></div>
      </div>
    </section>

    <section class="panel card">
      <div class="card-head"><h2>Daily activity</h2><span class="hint">Last 12 months. Days with at least 5 minutes count toward streaks.</span></div>
      <div class="heat-wrap">
        <div class="heat-days" aria-hidden="true"><span></span><span>Mon</span><span></span><span>Wed</span><span></span><span>Fri</span><span></span><span></span></div>
        <div class="heat-scroll" use:latest>
          <div class="heat-months" style="grid-template-columns: repeat({heat.weeks.length}, 14px)">
            {#each heat.months as m}<span style="grid-column:{m.i + 1}">{m.label}</span>{/each}
          </div>
          <div class="heat" style="grid-template-columns: repeat({heat.weeks.length}, 14px)">
            {#each heat.weeks as w}
              <div class="col">
                {#each w as d}
                  {#if d}
                    <button class="cell l{level(d.seconds)}" onclick={() => { hide(); app.sessions(d.date); }} aria-label="{d.date}: {duration(d.seconds)}"
                      onmouseenter={(e) => show(e, new Date(d.date + "T12:00:00").toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric" }), d.seconds ? duration(d.seconds) : "No play")}
                      onmouseleave={hide}></button>
                  {:else}<span class="cell blank"></span>{/if}
                {/each}
              </div>
            {/each}
          </div>
        </div>
      </div>
      <div class="legend" aria-hidden="true"><span>Less</span>{#each [0, 1, 2, 3, 4] as l}<span class="cell l{l}"></span>{/each}<span>More</span></div>
    </section>

    <section class="panel card">
      <div class="card-head">
        <h2>{!byWeek ? "Hours per day" : "Hours per week"}</h2>
        <div class="seg">
          <button disabled={range === 365} class:on={!byWeek} onclick={() => app.ui.statsWeekly = false}>Daily</button>
          <button class:on={byWeek} onclick={() => app.ui.statsWeekly = true}>Weekly</button>
        </div>
        <button class="btn sm" onclick={() => inspect()}>{o.range_sessions} sessions</button>
        <button class="btn sm ghost" onclick={() => (showTable = !showTable)}>{showTable ? "Show chart" : "Show as table"}</button>
      </div>
      {#if showTable}
        <div class="table-wrap">
          <table>
            <thead><tr><th>{!byWeek ? "Day" : "Week"}</th><th class="r">Played</th></tr></thead>
            <tbody>{#each [...bars].reverse() as b}<tr><td><button class="link" onclick={() => app.sessions(b.date,b.days)}>{b.label}</button></td><td class="r num">{b.seconds ? duration(b.seconds) : "—"}</td></tr>{/each}</tbody>
          </table>
        </div>
      {:else}
        <div class="chart">
          <div class="yaxis">{#each yTicks as t}<span style="bottom:{(t * 3600 / barMax) * 100}%">{t}h</span>{/each}</div>
          <div class="plot">
            {#each yTicks as t}<i class="grid" style="bottom:{(t * 3600 / barMax) * 100}%"></i>{/each}
            <div class="bars" style="gap:{bars.length > 60 ? 1 : 2}px">
              {#each bars as b}
                <button class="bar-hit" onclick={() => { hide(); app.sessions(b.date,b.days); }} onmouseenter={(e) => show(e, b.label, b.seconds ? duration(b.seconds) : "No play")} onmouseleave={hide} aria-label="{b.label}: {duration(b.seconds)}">
                  <span class="bar" style="height:{(b.seconds / barMax) * 100}%"></span>
                </button>
              {/each}
            </div>
          </div>
        </div>
        <div class="xaxis"><span>{bars[0]?.label}</span><span>{bars[bars.length - 1]?.label}</span></div>
      {/if}
    </section>

    <div class="two">
      <section class="panel card">
        <div class="card-head"><h2>Most played</h2><span class="hint">{range === 365 ? "This year" : `Last ${range} days`}</span></div>
        {#if o.top_range.length}
          <ol class="rank">
            {#each o.top_range as t (t.game_id)}
              {@const g = app.byId(t.game_id)}
              <li>
                <button class="rank-row" onclick={() => app.go({ name: "game", id: t.game_id })}>
                  <span class="thumb">{#if g}<Cover game={g} mini />{/if}</span>
                  <span class="rank-main">
                    <span class="rank-top"><span class="rank-title">{t.title}</span><span class="num v">{duration(t.seconds, true)}</span></span>
                    <span class="track"><span class="fill" style="width:{(t.seconds / topMax) * 100}%"></span></span>
                    <span class="hint">{t.sessions} {t.sessions === 1 ? "session" : "sessions"}</span>
                  </span>
                </button>
              </li>
            {/each}
          </ol>
        {:else}<p class="hint">No play in this period.</p>{/if}
      </section>

      <section class="panel card">
        <div class="card-head"><h2>Genres</h2><span class="hint">Share of playtime. Games with several genres count toward each.</span></div>
        {#if o.genres.length}
          <ul class="hbars">
            {#each o.genres.slice(0, 9) as g}
              <li onmouseenter={(e) => show(e, g.genre, duration(g.seconds))} onmouseleave={hide}>
                <button class="link hl" onclick={() => { hide(); app.library("all",g.genre); }}>{g.genre}</button>
                <span class="track"><span class="fill" style="width:{(g.seconds / genreMax) * 100}%"></span></span>
                <span class="num hv">{duration(g.seconds, true)}</span>
              </li>
            {/each}
          </ul>
        {:else}<p class="hint">Genres come from store metadata. Match your games to see this.</p>{/if}
      </section>
    </div>

    <div class="two">
      <section class="panel card">
        <div class="card-head"><h2>Time of day</h2><span class="hint">{o.range_total ? "You play most around " + peakHour + ":00" : "No play in this period"}</span></div>
        <div class="mini-bars">
          {#each o.hours as h, i}
            <button class="mb-hit" onclick={() => inspect({hour:i})} onmouseenter={(e) => show(e, `${i}:00 to ${i + 1}:00`, duration(h))} onmouseleave={hide} aria-label="{i}:00, {duration(h)}">
              <span class="bar" style="height:{(h / hourMax) * 100}%"></span>
            </button>
          {/each}
        </div>
        <div class="xaxis hours"><span>0:00</span><span>6:00</span><span>12:00</span><span>18:00</span><span>23:00</span></div>
      </section>
      <section class="panel card">
        <div class="card-head"><h2>Day of week</h2></div>
        <div class="mini-bars wd">
          {#each o.weekdays as h, i}
            <button class="mb-hit" onclick={() => inspect({weekday:i})} onmouseenter={(e) => show(e, wd[i], duration(h))} onmouseleave={hide} aria-label="{wd[i]}, {duration(h)}">
              <span class="bar" style="height:{(h / wdMax) * 100}%"></span>
            </button>
          {/each}
        </div>
        <div class="xaxis wdl">{#each wd as d}<span>{d}</span>{/each}</div>
      </section>
    </div>

    <div class="two">
      <section class="panel card">
        <div class="card-head"><h2>Recent sessions</h2></div>
        <ul class="sessions">
          {#each o.recent as s}
            <li><button onclick={() => app.sessions(localDay(new Date(s.started_at * 1000)))}><span class="st">{s.title}</span><span class="hint">{date(s.started_at)}</span><span class="num">{duration(s.duration)}</span></button></li>
          {/each}
        </ul>
      </section>
      <section class="panel card">
        <div class="card-head"><h2>All-time favourites</h2></div>
        <ul class="sessions">
          {#each o.top_all_time as t}
            <li><button onclick={() => app.go({ name: "game", id: t.game_id })}><span class="st">{t.title}</span><span class="hint">{ago(t.last_played)}</span><span class="num">{duration(t.seconds, true)}</span></button></li>
          {/each}
        </ul>
        {#if o.longest_session}
          <button class="longest link" onclick={() => app.sessions(localDay(new Date(o!.longest_session!.started_at * 1000)), 1, {gameId:o!.longest_session!.game_id})}>Longest session · <b>{duration(o.longest_session.duration)}</b> of {o.longest_session.title}, {new Date(o.longest_session.started_at * 1000).toLocaleDateString()}</button>
        {/if}
      </section>
    </div>
  {/if}
</div>

<style>
  .link, button.tile, button.cell { cursor:pointer; text-align:left; border:0 }
  .link { background:none; padding:0 }
  .link:hover,button.tile:hover { color:var(--accent) }
  button.cell { padding:0 }
  button.cell:hover { outline:2px solid var(--accent) }

  .stats { grid-template-columns:minmax(0,1fr); padding: 8px 36px 60px; display: grid; gap: 22px; align-content: start; max-width: 1320px; }
  header { display: flex; flex-wrap:wrap; gap:12px; justify-content: space-between; align-items: flex-end; }

  .empty { padding: 28px; display: grid; gap: 10px; max-width: 620px; }

  .top { display: grid; grid-template-columns: minmax(280px, 0.9fr) 2fr; gap: 28px; align-items: center; padding: 6px 0 4px; }
  .hero-num { display: grid; gap: 4px; }
  .label { color: var(--text-2); font-weight: 550; }
  .big { font-family: var(--display); font-size: 92px; font-weight: 700; letter-spacing: -0.045em; line-height: 0.95; font-variation-settings: "wdth" 85; }
  .big small { font-size: 22px; letter-spacing: 0; margin-left: 10px; color: var(--muted); font-weight: 550; }
  .cmp { color: var(--muted); font-size: 13.5px; }
  .cmp b { font-weight: 650; }
  .cmp b.up { color: var(--ok); }
  .cmp b.down { color: var(--text-2); }
  .tiles { display: grid; grid-template-columns: repeat(3, 1fr); gap: 1px; background: var(--line-soft); border-radius: 16px; overflow: hidden; border: 1px solid var(--line-soft); }
  .tile { background: var(--surface); padding: 16px 18px; display: grid; gap: 2px; }
  .tile .v { font-family: var(--display); font-size: 26px; font-weight: 650; letter-spacing: -0.02em; }
  .tile .v small { font-size: 13px; color: var(--muted); margin-left: 5px; font-weight: 550; letter-spacing: 0; }
  .tile .k { font-size: 12.5px; color: var(--muted); }

  .card { min-width:0; grid-template-columns:minmax(0,1fr); padding: 20px 22px; display: grid; gap: 14px; align-content: start; }
  .card-head { flex-wrap:wrap; display: flex; justify-content: space-between; align-items: baseline; gap: 16px; }
  .card-head h2 { font-size: 17px; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 22px; }

  .heat-wrap { display: flex; gap: 8px; }
  .heat-days { display: grid; grid-template-rows: 15px repeat(7, 14px); gap: 3px; font-size: 10.5px; line-height: 14px; color: var(--faint); }
  .heat-scroll { overflow-x: auto; padding-bottom: 4px; }
  .heat-months { display: grid; gap: 3px; height: 18px; font-size: 11px; color: var(--muted); }
  .heat-months span { white-space: nowrap; }
  .heat { display: grid; gap: 3px; }
  .col { display: grid; grid-template-rows: repeat(7, 14px); gap: 3px; }
  .cell { width: 14px; height: 14px; border-radius: 3px; display: block; }
  .cell.blank { background: transparent; }
  .l0 { background: #1d2434; }
  .l1 { background: color-mix(in srgb, var(--accent) 28%, #1d2434); }
  .l2 { background: color-mix(in srgb, var(--accent) 52%, #1d2434); }
  .l3 { background: color-mix(in srgb, var(--accent) 76%, #1d2434); }
  .l4 { background: var(--accent); }
  .heat .cell:not(.blank):hover { outline: 2px solid var(--text); outline-offset: 1px; }
  .legend { display: flex; align-items: center; gap: 4px; font-size: 11.5px; color: var(--muted); justify-content: flex-end; }
  .legend span:first-child { margin-right: 4px; } .legend span:last-child { margin-left: 4px; }

  .chart { display: flex; gap: 10px; height: 200px; }
  .yaxis { position: relative; width: 30px; font-size: 11px; color: var(--faint); }
  .yaxis span { position: absolute; right: 0; transform: translateY(50%); }
  .plot { position: relative; flex: 1; border-bottom: 1px solid var(--line); }
  .grid { position: absolute; left: 0; right: 0; border-top: 1px dashed var(--line-soft); }
  .bars { position: absolute; inset: 0; display: flex; align-items: flex-end; }
  .bar-hit, .mb-hit { flex: 1; height: 100%; display: flex; align-items: flex-end; border: 0; padding: 0; background: transparent; cursor: pointer; min-width: 0; }
  .bar { width: 100%; background: var(--accent); border-radius: 4px 4px 0 0; min-height: 0; transition: filter 0.12s, height 180ms var(--ease); }
  .bar-hit:hover .bar, .mb-hit:hover .bar { filter: brightness(1.18); }
  .bar-hit:hover, .mb-hit:hover { background: rgb(255 255 255 / 0.03); }
  .xaxis { display: flex; justify-content: space-between; font-size: 11.5px; color: var(--faint); padding-left: 40px; }
  .xaxis.hours, .xaxis.wdl { padding-left: 0; }
  .xaxis.wdl span { flex: 1; text-align: center; }
  .table-wrap { max-height: 260px; overflow: auto; }
  table { width: 100%; border-collapse: collapse; font-size: 13.5px; }
  th { text-align: left; color: var(--muted); font-weight: 550; padding: 6px 4px; border-bottom: 1px solid var(--line); position: sticky; top: 0; background: var(--surface); }
  td { padding: 6px 4px; border-bottom: 1px solid var(--line-soft); }
  .r { text-align: right; }

  .rank { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; }
  .rank-row { width: 100%; display: flex; gap: 12px; align-items: center; border: 0; background: transparent; padding: 6px; border-radius: 10px; cursor: pointer; text-align: left; color: inherit; }
  .rank-row:hover { background: var(--raised); }
  .thumb { width: 34px; height: 51px; border-radius: 5px; overflow: hidden; flex-shrink: 0; font-size: 6px; background: var(--raised); }
  .rank-main { flex: 1; display: grid; gap: 5px; min-width: 0; }
  .rank-top { display: flex; justify-content: space-between; gap: 10px; }
  .rank-title { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .rank .v { font-weight: 600; flex-shrink: 0; }
  .track { display: block; height: 6px; border-radius: 4px; background: var(--raised); overflow: hidden; }
  .fill { display: block; height: 100%; background: var(--accent); border-radius: 4px; }
  .hbars { list-style: none; margin: 0; padding: 0; display: grid; gap: 12px; }
  .hbars li { display: grid; grid-template-columns: 130px 1fr 60px; gap: 12px; align-items: center; }
  .hl { font-size: 13.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .hv { text-align: right; font-size: 13px; color: var(--text-2); }
  .mini-bars { display: flex; align-items: flex-end; gap: 2px; height: 120px; border-bottom: 1px solid var(--line); }
  .mini-bars.wd { gap: 10px; }
  .sessions { list-style: none; margin: 0; padding: 0; display: grid; }
  .sessions button { width: 100%; display: grid; grid-template-columns: 1fr auto 80px; gap: 12px; align-items: center; padding: 9px 4px; border: 0; border-bottom: 1px solid var(--line-soft); background: transparent; color: inherit; text-align: left; cursor: pointer; font-size: 13.5px; }
  .sessions button:hover { background: var(--raised); }
  .sessions .num { text-align: right; }
  .st { font-weight: 550; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .longest { font-size: 13px; color: var(--muted); margin-top: 6px; }
  .longest b { color: var(--text); }
  @media (max-width: 900px) { .tiles { grid-template-columns:repeat(2,1fr) } .stats { padding-inline:20px } }
  @media (max-width: 1150px) { .top, .two { grid-template-columns: 1fr; } }
</style>
