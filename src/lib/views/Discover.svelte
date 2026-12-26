<script lang="ts">
  import { ChevronLeft, ChevronRight, ExternalLink, Play, Search, X, ArrowRight } from "@lucide/svelte";
  import { api, call, openUrl, type SearchHit } from "../api";
  import { app } from "../state.svelte";
  import { combine, profile } from "../recommend";
  import { ago } from "../format";
  import Cover from "../components/Cover.svelte";
  import VisualNovels from "../components/VisualNovels.svelte";

  const tabs = [["forYou","For you"],["store","New games"],["vndb","Visual novels"]] as const;
  const tab = $derived(app.discoverTab);
  const taste = $derived(profile(app.games,app.progressTime));
  const playable = $derived(taste.picks.filter(p=>!app.running[p.game.id]));
  const picks = $derived(playable.filter(p=>!app.discoverUnplayed || !p.game.playtime));
  let index = $state(0);
  const spot = $derived(playable[index % Math.max(1,playable.length)]);
  let term = $state(""), search = $state(""), filter = $state("");
  let busy = $state(false), message = $state(""), retry = $state(0), online = $state(false);
  // Re-rank on local changes without fetching the same Steam lists again.
  const seedIds = $derived(taste.seeds.map(s => s.game.steam_appid).join(","));
  let batches = $state.raw<{appid?:number;hits:SearchHit[]}[]>([]);
  const groups = $derived(batches.map(b => ({
    hits:b.hits, seed:taste.seeds.find(s=>s.game.steam_appid===b.appid)
  })));
  const results = $derived(combine(app.games,groups.filter(g => !filter || filter === g.seed?.game.title))
    .filter(r => !app.ui.dismissed.includes(r.hit.id)));
  const enabled = $derived(online || app.settings?.auto_metadata);
  const query = $derived(tab === "store" ? search : "");
  const needsStore = $derived(tab !== "vndb");

  $effect(() => {
    retry;
    if (!needsStore) return;
    const q = query;
    const seeds = !q && seedIds ? seedIds.split(",").map(Number) : [];
    batches = []; message = ""; filter = ""; busy = false;
    if (!q && (!enabled || !seeds.length)) return;
    let active = true;
    busy = true;
    async function load() {
      try {
        if (q) {
          const hits = await api.searchMetadata(q,"steam");
          if (active) batches = [{hits}];
        } else {
          const fetched = await Promise.allSettled(seeds.map(async appid => ({
            appid,hits:await call<SearchHit[]>("similar_games",{appid})
          })));
          if (!active) return;
          const loaded = fetched.flatMap(r => r.status === "fulfilled" ? [r.value] : []);
          batches = loaded;
          if (!loaded.length) message = "Steam suggestions are unavailable right now.";
        }
      } catch { if (active) message = "Couldn’t reach Steam. Check your connection."; }
      finally { if (active) busy = false; }
    }
    load();
    return () => { active = false; };
  });

  function select(t:typeof tab) {
    app.discoverTab = t;
    filter = ""; term = search = "";
    app.scroller?.scrollTo({top:0});
  }
  function dismiss(id:string) {
    app.ui.dismissed = [...app.ui.dismissed.slice(-199),id];
    app.toast("Suggestion hidden","info",{label:"Undo",run:()=>app.ui.dismissed=app.ui.dismissed.filter(x=>x!==id)});
  }
</script>

<div class="discover">
  <header>
    <h1>Discover</h1>
    <div class="seg">
      {#each tabs as [id,title]}<button aria-pressed={id===tab} class:on={id===tab} onclick={()=>select(id)}>{title}</button>{/each}
    </div>
  </header>

  {#if tab === "vndb"}
    <VisualNovels />
  {:else}
    {#if tab === "forYou" && spot}
      {@const g = spot.game}
      <section class="hero">
        {#key g.id}
          <div class="back"><Cover game={g} kind="hero" mini/></div>
          <div class="feature">
            <small>{g.last_played ? "Worth revisiting" : "From your backlog"}</small>
            <h2>{g.title}</h2>
            <div class="tags">{[...g.genres.slice(0,3),g.last_played ? ago(g.last_played) : "Unplayed"].join("   ·   ")}</div>
            <p>{spot.reason}</p>
            <div class="actions">
              <button class="btn primary" data-nav-default onclick={()=>app.play(g.id)}><Play size={16} fill="currentColor"/> Play</button>
              <button class="btn" onclick={()=>app.go({name:"game",id:g.id})}>Details</button>
            </div>
          </div>
        {/key}
        {#if playable.length>1}
          <div class="arrows">
            <button aria-label="Previous pick" class="btn icon" onclick={()=>index=(index+playable.length-1)%playable.length}><ChevronLeft size={18}/></button>
            <button aria-label="Next pick" class="btn icon" onclick={()=>index=(index+1)%playable.length}><ChevronRight size={18}/></button>
          </div>
        {/if}
      </section>
    {/if}

    {#if tab==="store"}
      <form onsubmit={e=>{e.preventDefault();search=term.trim();filter="";}}>
        <Search size={18}/>
        <input type="search" placeholder="Search Steam for new games" aria-label="Search Steam" bind:value={term} oninput={e=>{if(!e.currentTarget.value)search="";}}/>
        <button class="btn sm">Search</button>
      </form>
      {#if !query && groups.length}
        <div class="filters">
          <button class="chip" class:on={!filter} onclick={()=>filter=""}>All picks</button>
          {#each groups as group}
            {#if group.seed}<button class="chip" class:on={filter===group.seed.game.title} onclick={()=>filter=group.seed!.game.title}>Like {group.seed.game.title}</button>{/if}
          {/each}
        </div>
      {/if}
    {/if}
    <section>
      <div class="heading">
        <h2>{query ? "Results for “" + query + "”" : "New games for you"}</h2>
        {#if tab==="forYou"}<button class="btn ghost sm" onclick={()=>select("store")}>Browse all <ArrowRight size={15}/></button>
        {:else if app.ui.dismissed.length}<button class="btn ghost sm" onclick={()=>app.ui.dismissed=[]}>Restore hidden picks</button>{/if}
      </div>
      {#if busy}
        <div class="grid" aria-label="Loading recommendations">{#each [1,2,3] as n}<div class="placeholder"></div>{/each}</div>
      {:else if message}
        <div class="notice panel">{message}<button class="btn sm" onclick={()=>retry++}>Retry</button></div>
      {:else if !query && !taste.seeds.length}
        <div class="notice panel">Play or favorite a Steam-matched game for suggestions. You can also search Steam by title.</div>
      {:else if !query && !enabled}
        <div class="notice panel">Automatic metadata is off. Show similar titles using up to three Steam IDs?
          <button class="btn sm" onclick={()=>online=true}>Load suggestions</button>
        </div>
      {:else}
        <div class="grid">
          {#each results.slice(0,tab==="forYou" ? 3 : 36) as {hit,reasons} (hit.id)}
            <article>
              <button class="pick" onclick={()=>openUrl("https://store.steampowered.com/app/"+hit.id+"/")}>
                <span class="image">
                  <span>{hit.name}</span>
                  {#if hit.image}<img src={hit.image} alt="" loading="lazy" onerror={e=>e.currentTarget.setAttribute("hidden","")}/>{/if}
                </span>
                <strong>{hit.name} <ExternalLink size={13}/></strong>
                <span class="reason">{reasons.length ? "Like " + reasons.slice(0,2).join(" and ") : "View on Steam"}</span>
              </button>
              <button class="hide" aria-label={"Hide " + hit.name} title="Not interested" onclick={()=>dismiss(hit.id)}><X size={15}/></button>
            </article>
          {:else}<p class="hint">No more matching titles. Try a different search.</p>{/each}
        </div>
      {/if}
    </section>

    {#if tab==="forYou"}
      <section>
        <div class="heading">
          <h2>In your library</h2>
          <button class="chip" class:on={app.discoverUnplayed} aria-pressed={app.discoverUnplayed} onclick={()=>app.discoverUnplayed=!app.discoverUnplayed}>Unplayed only</button>
        </div>
        <div class="library">
          {#each picks.slice(0,app.discoverLimit) as {game,reason} (game.id)}
            <article>
              <button class="pick" onclick={()=>app.go({name:"game",id:game.id})}>
                <span class="poster"><Cover {game} /></span>
                <strong>{game.title}</strong><span class="reason">{reason}</span>
              </button>
              <button class="quick" aria-label={"Play "+game.title} onclick={()=>app.play(game.id)}><Play size={15} fill="currentColor"/></button>
            </article>
          {:else}<p class="hint">No matching installed games.</p>{/each}
        </div>
        {#if picks.length>app.discoverLimit}<button class="btn" onclick={()=>app.discoverLimit+=12}>Show more</button>{/if}
      </section>
    {/if}
  {/if}
</div>
<style>
  .discover { max-width:1500px; margin:auto; padding:10px 36px 48px }
  header,.heading,form,.actions,.arrows,.filters,.notice { display:flex; align-items:center; gap:12px }
  header,.heading,.notice { justify-content:space-between; flex-wrap:wrap }
  header { margin-bottom:23px }
  .heading { margin:28px 0 15px }
  h2 { font-size:23px }
  .hero { position:relative; border-radius:20px; overflow:hidden; isolation:isolate; background:var(--surface) }
  .back,.hero::after { position:absolute; inset:0; z-index:-2 }
  .hero::after { content:""; z-index:-1; background:linear-gradient(90deg,#090f1bf5 0%,#090f1bc9 33%,#090f1b08 93%),linear-gradient(0deg,#080c17a8,transparent 65%) }
  .feature { min-height:clamp(268px,24vw,356px); display:flex; flex-direction:column; justify-content:center; align-items:start; padding:32px 38px; width:80%; max-width:710px; color:white }
  .feature,.back { animation:arrive .25s var(--ease) }
  @keyframes arrive { from { opacity:.25; transform:translateY(5px) } }
  small { color:var(--accent); font-weight:700; text-transform:uppercase; letter-spacing:.12em; font-size:12px }
  .feature h2 { font-size:clamp(32px,3.7vw,60px); text-wrap:balance; line-height:1.04; font-weight:720; letter-spacing:-.035em; margin:12px 0; overflow-wrap:anywhere }
  .tags { color:#c9d0df; font-size:13px; white-space:pre-wrap }
  .feature p { margin:14px 0 20px; line-height:1.35 }
  .actions .btn { min-width:98px }
  .arrows { position:absolute; bottom:24px; right:24px; gap:8px }
  .arrows button { border-radius:50%; background:#0f1525be; border:1px solid #ffffff38 }
  .arrows button:hover { background:var(--raised-2) }
  form { padding:8px 10px 8px 15px; background:var(--surface); border:1px solid var(--line); border-radius:12px; color:var(--muted) }
  form:focus-within { border-color:var(--accent) }
  input { border:0; color:var(--text); padding:0; background:none; outline:none; flex:1 }
  .filters { margin-top:16px; flex-wrap:wrap; gap:8px }
  .notice { padding:22px; color:var(--text-2) }
  .grid,.library { display:grid; gap:24px 20px; grid-template-columns:repeat(3,minmax(0,1fr)); margin-bottom:20px }
  .library { grid-template-columns:repeat(auto-fill,minmax(157px,1fr)) }
  article { position:relative; min-width:0 }
  .pick { cursor:pointer; background:none; border:0; padding:0; display:grid; grid-template-columns:minmax(0,1fr); text-align:left; width:100%; border-radius:12px; gap:6px }
  .image,.poster,.placeholder { width:100%; aspect-ratio:1.94; position:relative; overflow:hidden; border-radius:13px; background:linear-gradient(120deg,#25334a,#493858); margin-bottom:6px; display:grid; place-items:center; transition:transform .18s var(--ease) }
  article:nth-child(3n+2) .image { background:linear-gradient(120deg,#294040,#253348) }
  article:nth-child(3n) .image { background:linear-gradient(120deg,#513941,#39284e) }
  .image span { font:650 23px var(--display); text-align:center; padding:18px; text-wrap:balance }
  .poster { aspect-ratio:2/3; display:block }
  .image img { position:absolute; inset:0; width:100%; height:100%; object-fit:cover }
  .pick:hover .image,.pick:hover .poster { transform:translateY(-3px) }
  strong { font:650 17px var(--display); overflow:hidden; text-overflow:ellipsis; white-space:nowrap }
  .reason { font-size:13px; color:var(--muted); line-height:1.35 }
  .hide,.quick { position:absolute; right:9px; top:9px; background:#090f1bc9; border:0; cursor:pointer; border-radius:50%; width:30px; height:30px; display:grid; place-items:center; opacity:0; transition:opacity .15s }
  .quick { width:36px; height:36px; background:var(--accent); color:var(--accent-ink) }
  article:hover button,article:focus-within button { opacity:1 }
  @media(max-width:1080px) { .discover { padding-inline:24px } .feature { padding:24px } .grid { gap:14px } }
</style>
