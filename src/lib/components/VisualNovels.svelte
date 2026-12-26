<script lang="ts">
  import { ExternalLink, Link2, Play, Star, Search, ChevronLeft, ChevronRight } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { call, api, openUrl, pickFile, img, type Game, type Status } from "../api";
  import { duration } from "../format";
  import VndbAccount from "./VndbAccount.svelte";

  type Entry = {
    id:string; vote:number|null; labels:{id:number;label:string}[];
    vn:{title:string; released:string|null; length_minutes:number|null; rating:number|null;
      image:{thumbnail:string;sexual:number;violence:number}|null;
      description:string|null; developers:{name:string}[]};
  };
  const labels = ["All titles","Playing","Finished","Stalled","Dropped","Wishlist"];
  let user = $state<string|null>(null);
  let term = $state(app.vnTerm);
  let action = $state("");
  let linking = $state("");
  let candidate = $state(0);
  let retry = $state(0);
  const list = $derived.by(() => {
    retry;
    return user ? call<{results:Entry[];more:boolean}>("vndb_list",{page:app.vnPage,search:app.vnTerm,label:app.vnLabel}) : null;
  });
  const key = (s:string) => s.toLowerCase().replace(/[^\p{L}\p{N}]/gu,"");
  const library = $derived.by(() => {
    const ids = new Map<string,Game>(), titles = new Map<string,Game|null>();
    for (const g of app.games) {
      if (g.hidden) continue;
      if (g.vndb_id) ids.set(g.vndb_id,g);
      else if (key(g.title)) titles.set(key(g.title),titles.has(key(g.title)) ? null : g);
    }
    return {ids,titles};
  });
  const match = (e:Entry) => library.ids.get(e.id) ?? library.titles.get(key(e.vn.title));
  function cover(e:Entry, g?:Game|null) {
    const pic=e.vn.image;
    if (g?.cover) return img(g.cover,app.artV[g.id]);
    return pic && pic.sexual < 0.5 && pic.violence < 0.5 ? pic.thumbnail : "";
  }
  function description(text:string|null) {
    return (text ?? "").replace(/\[spoiler\][\s\S]*?\[\/spoiler\]|\[\/?[a-z]+(?:=[^\]]*)?\]/gi,"").trim();
  }
  function page(n:number) {
    linking = "";
    app.vnPage = n;
    app.scroller?.scrollTo({top:0});
  }

  async function link(e:Entry, g?:Game|null) {
    if (action) return;
    action = e.id;
    try {
      let file: string | null = null;
      if (!g) {
        file = await pickFile(undefined,"Choose the executable for " + e.vn.title);
        if (!file) return;
        g = app.games.find(item => item.exe === file);
      }
      const finish = e.labels.some(l => l.id === 2);
      const status:Status = finish || g?.status === "completed" ? "completed" : e.labels.some(l => l.id === 4) ? "dropped" : g?.status ?? "none";
      const rating = e.vote ? Math.max(1,Math.round(e.vote/20)) : g?.rating ?? null;
      const importInfo = !g || (!g.vndb_id && g.metadata_source === "none");
      const {ok} = await app.confirm({
        title:g ? "Link " + g.title + "?" : "Add " + e.vn.title + "?",
        body:"Use " + e.vn.title + " for reading time" + (importInfo ? ", artwork and details" : "") +
          ". " + (rating ? "Local rating " + rating + "/5. " : "") +
          (status === "completed" || status === "dropped" ? "Progress " + status + ". " : "") +
          "Your VNDB list stays unchanged.",
        confirm:"Apply to library"
      });
      if (!ok) return;
      if (!g && file) g = await api.addGame(file,e.vn.title,true);
      if (!g) return;
      if (importInfo) await api.applyMetadata(g.id,"vndb",e.id);
      const latest = await api.game(g.id);
      await app.save({...latest, status, rating, vndb_id:e.id, vndb_minutes:e.vn.length_minutes});
      await app.refreshGame(g.id);
      app.toast("Linked " + g.title,"success");
      linking = "";
    } catch(e) { app.toast(String(e),"error"); }
    finally { action = ""; }
  }
</script>

<VndbAccount bind:user inline />
{#if user}
  <div class="tools">
    <select class="input" aria-label="VNDB list" value={app.vnLabel} onchange={e => {app.vnLabel = Number(e.currentTarget.value);page(1);}}>
      {#each labels as title,i}<option value={i}>{title}</option>{/each}
    </select>
    <form onsubmit={e => {e.preventDefault();app.vnTerm = term.trim();page(1);}}>
      <input class="input" type="search" placeholder="Search your VNDB list" aria-label="Search your VNDB list" bind:value={term} oninput={e=>{if (!e.currentTarget.value) {app.vnTerm="";page(1);}}} />
      <button class="btn" aria-label="Search collection"><Search size={17}/></button>
    </form>
  </div>
  {#await list}
    <p>Loading visual novels…</p>
  {:then data}
    {#if data}
      <div class="novels">
        {#each data.results as e (e.id)}
          {@const g = match(e)}
          {@const image = cover(e,g)}
          <article class="panel">
            <button class="art" aria-label={"View " + e.vn.title + " on VNDB"} onclick={() => openUrl("https://vndb.org/"+e.id)}>
              <span>{e.vn.title.slice(0,1)}</span>
              {#if image}<img src={image} loading="lazy" alt="" onerror={event=>event.currentTarget.setAttribute("hidden","")}/>{/if}
            </button>
            <div class="info">
              <small>{e.labels.map(l=>l.label).join(" · ") || "In your list"} {g?.vndb_id === e.id ? " · Linked" : ""}</small>
              <h3>{e.vn.title}</h3>
              <span class="studio">{[e.vn.developers?.[0]?.name,e.vn.released?.slice(0,4)].filter(Boolean).join(" · ")}</span>
              <div class="numbers">
                {#if e.vote}<span><Star size={13} fill="currentColor"/> You {e.vote/10}</span>{/if}
                {#if e.vn.rating}<span>VNDB {(e.vn.rating/10).toFixed(1)}</span>{/if}
                {#if e.vn.length_minutes}<span>{duration(e.vn.length_minutes*60)}</span>{/if}
              </div>
              {#if e.vn.description}<p>{description(e.vn.description)}</p>{/if}
              <div class="actions">
                {#if g}
                  {#if g.installed}<button class="btn primary sm" disabled={!!app.running[g.id]} onclick={()=>app.play(g.id)}><Play size={13}/> Play</button>{/if}
                  <button class="btn sm" onclick={()=>app.go({name:"game",id:g.id})}>Details</button>
                  <button class="btn sm" disabled={!!action} onclick={()=>link(e,g)}>{action === e.id ? "Linking…" : g.vndb_id ? "Sync" : "Link"}</button>
                {:else}
                  <button class="btn sm primary" disabled={!!action} onclick={()=>{linking = linking===e.id ? "" : e.id;candidate=0;}}><Link2 size={14}/> Link game</button>
                {/if}
                <button class="btn ghost sm" onclick={()=>openUrl("https://vndb.org/"+e.id)}>VNDB <ExternalLink size={13}/></button>
              </div>
            </div>
            {#if linking===e.id}
              <div class="linker">
                <select class="input" aria-label="Library game" bind:value={candidate}>
                  <option value={0}>Add from executable…</option>
                  {#each app.games.filter(game=>!game.hidden && !game.vndb_id) as game}<option value={game.id}>{game.title}</option>{/each}
                </select>
                <button class="btn sm" disabled={!!action} onclick={()=>link(e,app.byId(candidate))}>{candidate ? "Link" : "Choose file"}</button>
              </div>
            {/if}
          </article>
        {:else}<p>No visual novels match these filters.</p>{/each}
      </div>
      {#if app.vnPage>1 || data.more}
        <footer><button class="btn sm" disabled={app.vnPage===1} onclick={()=>page(app.vnPage-1)}><ChevronLeft size={15}/> Previous</button>
          {app.vnPage}<button class="btn sm" disabled={!data.more} onclick={()=>page(app.vnPage+1)}>Next <ChevronRight size={15}/></button></footer>
      {/if}
    {/if}
  {:catch error}
    <p>{String(error)}</p><button class="btn" onclick={()=>retry++}>Try again</button>
  {/await}
{/if}
<style>
  .tools,form,.actions,.numbers,.numbers span,.linker,footer { display:flex; gap:8px; align-items:center }
  .tools { justify-content:space-between; margin:16px 0 22px }
  form { width:min(58%,400px) }
  .tools select { width:155px }
  .novels { display:grid; grid-template-columns:repeat(auto-fit,minmax(min(100%,435px),1fr)); gap:18px }
  article { padding:16px; display:grid; grid-template-columns:clamp(110px,10vw,152px) minmax(0,1fr); gap:18px; align-items:start }
  .art { width:100%; aspect-ratio:2/3; position:relative; overflow:hidden; background:linear-gradient(140deg,#614050,#332948); border:none; border-radius:9px; font:650 48px var(--display); color:#ffdebc; cursor:pointer }
  img { position:absolute; inset:0; width:100%; height:100%; object-fit:cover }
  .info { display:grid; gap:6px }
  .studio,p,.numbers { color:var(--text-2); font-size:13px }
  small,.numbers span:first-child { color:var(--accent); font-weight:600 }
  h3 { font-size:21px; line-height:1.2 }
  p { margin:1px 0; display:-webkit-box; line-clamp:3; -webkit-line-clamp:3; -webkit-box-orient:vertical; overflow:hidden }
  .numbers,.actions { flex-wrap:wrap }
  .numbers span { gap:4px }
  .actions { gap:5px; margin-top:7px }
  .linker { grid-column:1/-1 }
  footer { justify-content:center; gap:18px; margin:24px 0 }
</style>
