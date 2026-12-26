<script lang="ts">
  import { onMount, tick } from "svelte";
  import { Play, Square, Star, Archive, X as XIcon } from "@lucide/svelte";
  import { app } from "../state.svelte";
  import { api, img, isTauri, type Game } from "../api";
  import { ago, duration, hours, clock } from "../format";
  import { ambient } from "../color";
  import { pushHandler, focusFirst, scrollToTarget } from "../nav";
  import { sfx } from "../sound";
  import Cover from "../components/Cover.svelte";

  const tabs = [
    { id: "recent", label: "Recent" },
    { id: "all", label: "All games" },
    { id: "favorites", label: "Favorites" },
    { id: "unplayed", label: "Not played yet" },
  ] as const;
  type Tab = (typeof tabs)[number]["id"];
  let tab = $state<Tab>((!app.recent.length && app.ui.bpTab === "recent" ? "all" : tabs.some((t) => t.id === app.ui.bpTab) ? app.ui.bpTab : "recent") as Tab);
  let index = $state(0);
  let restored = false;
  let sheet = $state(false);
  let glow = $state("#F2B544");
  let row: HTMLDivElement;
  let sheetEl = $state<HTMLDivElement>();
  let time = $state(new Date());

  const list = $derived.by(() => {
    if (tab === "recent") return app.recent;
    let gs = app.games.filter((g) => !g.hidden && (app.settings?.show_uninstalled || g.installed));
    if (tab === "favorites") gs = gs.filter((g) => g.favorite);
    if (tab === "unplayed") gs = gs.filter((g) => !g.playtime);
    return [...gs].sort((a, b) => a.title.localeCompare(b.title, undefined, { numeric: true }));
  });
  const cur = $derived<Game | undefined>(list[Math.min(index, list.length - 1)]);
  const running = $derived(cur ? app.running[cur.id] : undefined);
  const sound = (k: keyof typeof sfx) => app.settings?.big_picture_sounds && sfx[k]();

  // Come back to the same tab and game as last time.
  $effect(() => {
    if (restored || !list.length) return;
    restored = true;
    const i = list.findIndex((g) => g.id === app.ui.bpGameId);
    if (i >= 0) index = i;
  });
  $effect(() => { app.ui.bpTab = tab; });
  $effect(() => { const id = cur?.id ?? null; if (restored) app.ui.bpGameId = id; });
  $effect(() => {
    const g = cur;
    let active = true;
    if (g) ambient(img(g.cover || g.hero, app.artV[g.id])).then((c) => { if (active) glow = c; });
    return () => { active = false; };
  });
  $effect(() => {
    if (index >= list.length && index) { index = Math.max(0, list.length - 1); return; }
    const el = row?.children[index] as HTMLElement | undefined;
    if (!el) return;

    const target = Math.max(0, Math.min(row.scrollWidth - row.clientWidth, el.offsetLeft + (el.offsetWidth - row.clientWidth) / 2));
    return scrollToTarget(row,"scrollLeft",target);
  });

  let wheel = 0, lastStep = -Infinity, lastWheel = -Infinity;
  function onWheel(e: WheelEvent) {
    if (sheet || !list.length || e.ctrlKey) return;
    e.preventDefault();
    const delta = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
    if (e.timeStamp - lastStep < 135) return;
    if (Math.sign(delta) !== Math.sign(wheel) || e.timeStamp - lastWheel > 250) wheel = 0;
    lastWheel = e.timeStamp;
    wheel += delta * (e.deltaMode === 0 ? 1 : 40);
    if (Math.abs(wheel) < 35) return;
    index = Math.max(0, Math.min(list.length - 1,index + Math.sign(wheel)));
    wheel = 0;
    lastStep = e.timeStamp;
  }

  function setTab(dir: number) {
    const i = tabs.findIndex((t) => t.id === tab);
    tab = tabs[(i + dir + tabs.length) % tabs.length].id;
    index = 0;
    sound("move");
  }

  async function openSheet() { sheet = true; sound("select"); await tick(); focusFirst(sheetEl); }

  async function exit() {
    app.bigPicture = false;
    if (isTauri) { const { getCurrentWindow } = await import("@tauri-apps/api/window"); getCurrentWindow().setFullscreen(false); }
  }

  async function backupNow(g: Game) {
    try { const b = await api.backup(g.id); app.toast(b ? `Saves backed up (${b.files} files)` : "Nothing new to back up", "success"); }
    catch (e) { app.toast(String(e), "error"); }
  }

  onMount(() => {
    if (isTauri) import("@tauri-apps/api/window").then(({ getCurrentWindow }) => getCurrentWindow().setFullscreen(true));
    row.addEventListener("wheel", onWheel, {passive:false});
    const t = setInterval(() => (time = new Date()), 10_000);
    const off = pushHandler((b) => {
      if (sheet) {
        if (b === "b") { sheet = false; sound("back"); return true; }
        return false; // spatial nav inside the sheet
      }
      switch (b) {
        case "left": if (index > 0) { index--; sound("move"); } return true;
        case "right": if (index < list.length - 1) { index++; sound("move"); } return true;
        case "up": case "down": return true;
        case "lb": setTab(-1); return true;
        case "rb": setTab(1); return true;
        case "a": if (cur) { sound("select"); running || !cur.installed ? openSheet() : app.play(cur.id); } return true;
        case "x": if (cur) openSheet(); return true;
        case "y": if (cur) { app.save({ ...cur, favorite: !cur.favorite }); sound("select"); } return true;
        case "b": case "start": sound("back"); exit(); return true;
        case "select": return true;
      }
      return true;
    });
    return () => { off(); clearInterval(t); row?.removeEventListener("wheel",onWheel); };
  });
</script>

<div class="bp" style="--glow:{glow}" data-nav-skip>
  {#key cur?.id}
    {#if cur && (cur.hero || cur.cover)}
      <img class="bg" class:blur={!cur.hero} src={img(cur.hero || cur.cover, app.artV[cur.id])} alt="" />
    {/if}
  {/key}
  <div class="scrim"></div>

  <header>
    <div class="tabs">
      <span class="kbd">LB</span>
      {#each tabs as t}<button class:on={tab === t.id} onclick={() => { tab = t.id; index = 0; }}>{t.label}</button>{/each}
      <span class="kbd">RB</span>
    </div>
    <div class="right">
      <span class="time num">{time.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" })}</span>
      <button class="close" onclick={exit} aria-label="Leave Big Picture"><XIcon size={22} /></button>
    </div>
  </header>

  <main>
    {#if cur}
      <div class="info">
        {#if cur.logo}
          <img class="logo" src={img(cur.logo, app.artV[cur.id])} alt={cur.title} />
        {:else}
          <h1>{cur.title}</h1>
        {/if}
        <div class="meta">
          {#if !cur.installed}
            <span>Not installed</span>
          {:else if running}
            <span class="live">Playing for {clock(app.now - running.started_at)}</span>
          {:else}
            <span><b class="num">{hours(cur.playtime)}</b> hours</span>
            <span>Last played {ago(cur.last_played).toLowerCase()}</span>
          {/if}
          {#if cur.genres.length}<span>{cur.genres.slice(0, 3).join(", ")}</span>{/if}
        </div>
      </div>
    {:else}
      <div class="info"><h1>Nothing here</h1><div class="meta"><span>Switch tabs with LB and RB.</span></div></div>
    {/if}

    <div class="row" bind:this={row}>
      {#each list as g, i (g.id)}
        <button class="card" class:on={i === index} class:gone={!g.installed} class:running={!!app.running[g.id]} onclick={() => { if (i === index) app.play(g.id); else { index = i; sound("move"); } }} tabindex="-1" aria-label={g.title}>
          <Cover game={g} />
          {#if g.favorite}<span class="fav"><Star size={16} fill="currentColor" /></span>{/if}
        </button>
      {/each}
    </div>
  </main>

  <footer>
    <span class="hint-btn"><i class="a">A</i>{running ? "Options" : "Play"}</span>
    <span class="hint-btn"><i class="x">X</i>Details</span>
    <span class="hint-btn"><i class="y">Y</i>{cur?.favorite ? "Unfavorite" : "Favorite"}</span>
    <span class="hint-btn"><i class="b">B</i>Exit Big Picture</span>
  </footer>

  {#if sheet && cur}
    <div class="sheet-bg" role="presentation" onclick={() => (sheet = false)}></div>
    <div class="sheet" bind:this={sheetEl} data-nav-scope>
      <h2>{cur.title}</h2>
      <div class="sheet-actions">
        {#if !cur.installed}
          <button class="big" onclick={() => { sheet = false; exit(); app.go({ name: "game", id: cur.id }); }} data-nav-default>Not installed: open in desktop mode to locate it</button>
        {:else if running}
          <button class="big danger" onclick={() => { app.stop(cur.id); sheet = false; }} data-nav-default><Square size={20} fill="currentColor" /> Stop game</button>
        {:else}
          <button class="big primary" onclick={() => { app.play(cur.id); sheet = false; }} data-nav-default><Play size={22} fill="currentColor" /> Play</button>
        {/if}
        <button class="big" onclick={() => app.save({ ...cur, favorite: !cur.favorite })}><Star size={20} fill={cur.favorite ? "currentColor" : "none"} /> {cur.favorite ? "Remove favorite" : "Favorite"}</button>
        {#if cur.kind !== "steam"}<button class="big" onclick={() => backupNow(cur)}><Archive size={20} /> Back up saves</button>{/if}
        <button class="big" onclick={() => { sheet = false; exit(); app.go({ name: "game", id: cur.id }); }}>Open in desktop mode</button>
      </div>
      <dl>
        <div><dt>Played</dt><dd class="num">{duration(cur.playtime)}</dd></div>
        <div><dt>Sessions</dt><dd class="num">{cur.play_count}</dd></div>
        <div><dt>Last played</dt><dd>{ago(cur.last_played)}</dd></div>
        {#if cur.developer}<div><dt>Developer</dt><dd>{cur.developer}</dd></div>{/if}
      </dl>
      {#if cur.description}<p class="desc">{cur.description}</p>{/if}
      <p class="back-hint"><i class="b">B</i> Back</p>
    </div>
  {/if}
</div>

<style>
  .bp { position: fixed; inset: 0; z-index: 60; background: #0a0d15; overflow: hidden; display: grid; grid-template-rows: auto 1fr auto; animation: enter 0.35s var(--ease); }
  @keyframes enter { from { opacity: 0; transform: scale(1.02); } }
  .bg { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; animation: fade 0.6s ease; }
  .bg.blur { filter: blur(40px) saturate(1.4); transform: scale(1.2); opacity: 0.6; }
  @keyframes fade { from { opacity: 0; } }
  .scrim { position: absolute; inset: 0; background:
    radial-gradient(60% 50% at 20% 85%, color-mix(in srgb, var(--glow) 28%, transparent), transparent 70%),
    linear-gradient(180deg, rgb(10 13 21 / 0.55) 0%, rgb(10 13 21 / 0.1) 30%, rgb(10 13 21 / 0.75) 62%, #0a0d15 100%),
    linear-gradient(90deg, rgb(10 13 21 / 0.7), transparent 55%); }
  header, main, footer { position: relative; z-index: 1; }
  header { display: flex; justify-content: space-between; align-items: center; padding: 28px 56px; }
  .tabs { display: flex; align-items: center; gap: 6px; }
  .tabs button { border: 0; background: transparent; color: rgb(232 235 243 / 0.6); font-family: var(--display); font-size: 22px; font-weight: 650; padding: 6px 14px; border-radius: 10px; cursor: pointer; letter-spacing: -0.01em; }
  .tabs button.on { color: var(--text); background: rgb(255 255 255 / 0.1); }
  .tabs .kbd { background: rgb(255 255 255 / 0.12); }
  .right { display: flex; align-items: center; gap: 22px; }
  .time { font-family: var(--display); font-size: 24px; font-weight: 600; }
  .close { border: 0; background: rgb(255 255 255 / 0.1); color: var(--text); width: 44px; height: 44px; border-radius: 50%; display: grid; place-items: center; cursor: pointer; }
  main { display: grid; grid-template-rows: minmax(0,1fr) auto; gap: min(3vh,34px); padding-bottom: 12px; min-height: 0; }
  .info { align-self:end; padding: 0 56px; display: grid; gap: 16px; justify-items: start; }
  .logo { max-width: min(560px, 50vw); max-height: min(17vh, 170px); object-fit: contain; object-position: left bottom; filter: drop-shadow(0 8px 30px rgb(0 0 0 / 0.7)); }
  h1 { font-size: clamp(44px, 6vw, 88px); font-weight: 750; letter-spacing: -0.035em; font-variation-settings: "wdth" 85; max-width: 14ch; text-wrap: balance; text-shadow: 0 6px 40px rgb(0 0 0 / 0.6); }
  .meta { display: flex; gap: 28px; font-size: 19px; color: rgb(232 235 243 / 0.8); }
  .meta b { color: var(--text); font-weight: 700; }
  .live { color: var(--ok); font-weight: 600; }
  .row { --poster: clamp(130px, min(17vw, 24vh), 275px); position: relative; display: flex; gap: 28px; overflow-x: auto; padding: 30px 56px 34px; scroll-padding: 0 40vw; scrollbar-width: none; }
  .row::-webkit-scrollbar { display: none; }
  .card { flex: 0 0 auto; width: var(--poster); height: calc(var(--poster) * 1.5); border-radius: 14px; overflow: hidden; border: 0; padding: 0; position: relative; cursor: pointer; opacity: 0.55; transform: scale(0.94); transition: transform 0.28s var(--ease), opacity 0.28s, box-shadow 0.28s; background: var(--surface); font-size: 20px; }
  .card.on { opacity: 1; transform: scale(1.1); box-shadow: 0 0 0 4px var(--text), 0 30px 60px -10px rgb(0 0 0 / 0.8), 0 0 80px -10px color-mix(in srgb, var(--glow) 60%, transparent); z-index: 2; }
  .card.running::after { content: ""; position: absolute; top: 10px; left: 10px; width: 12px; height: 12px; border-radius: 50%; background: var(--ok); }
  .card.gone :global(img), .card.gone :global(.fallback) { filter: grayscale(0.9) brightness(0.5); }
  .fav { position: absolute; top: 10px; right: 10px; color: var(--accent); filter: drop-shadow(0 1px 3px rgb(0 0 0 / 0.8)); }
  footer { display: flex; gap: 34px; justify-content: flex-end; padding: 18px 56px 30px; font-size: 16px; color: rgb(232 235 243 / 0.85); }
  .hint-btn { display: flex; align-items: center; gap: 10px; }
  i { font-style: normal; display: inline-grid; place-items: center; width: 30px; height: 30px; border-radius: 50%; font-weight: 800; font-size: 14px; color: #0a0d15; }
  i.a { background: #6fd3a0; } i.b { background: #f2766b; } i.x { background: #7cc4f8; } i.y { background: #f2c94c; }
  .sheet-bg { position: fixed; inset: 0; background: rgb(5 7 12 / 0.55); z-index: 3; animation: fade 0.2s; }
  .sheet { position: fixed; top: 0; right: 0; bottom: 0; width: min(520px, 90vw); z-index: 4; background: rgb(20 25 38 / 0.96); backdrop-filter: blur(20px); border-left: 1px solid var(--line); padding: 48px 40px; display: flex; flex-direction: column; gap: 26px; overflow-y: auto; animation: slide 0.3s var(--ease); }
  @keyframes slide { from { transform: translateX(40px); opacity: 0; } }
  .sheet h2 { font-size: 34px; letter-spacing: -0.02em; }
  .sheet-actions { display: grid; gap: 10px; }
  .big { display: flex; align-items: center; gap: 14px; height: 60px; padding: 0 22px; border-radius: 14px; border: 0; background: var(--raised); color: var(--text); font-size: 18px; font-weight: 600; cursor: pointer; text-align: left; }
  .big.primary { background: var(--accent); color: var(--accent-ink); }
  .big.danger { background: var(--danger); color: #2a0b08; }
  .big:focus { outline: 4px solid var(--text) !important; outline-offset: 3px; }
  dl { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; margin: 0; }
  dt { color: var(--muted); font-size: 14px; }
  dd { margin: 2px 0 0; font-size: 18px; font-weight: 600; }
  .desc { color: var(--text-2); font-size: 16px; line-height: 1.6; }
  .back-hint { display: flex; align-items: center; gap: 10px; color: var(--muted); margin-top: auto; }
  @media (max-height: 740px), (max-width: 1030px) {
    header { padding: 16px 36px }
    .tabs button,.time { font-size: 18px }
    .info { gap: 10px; padding: 0 36px }
    .meta { font-size: 16px; gap: 18px }
    h1 { font-size: min(6vh,44px); max-width: 28ch; display:-webkit-box; -webkit-line-clamp:2; line-clamp:2; -webkit-box-orient:vertical; overflow:hidden }
    .row { padding:24px 36px; gap:22px }
    footer { padding: 10px 36px 20px; gap: 24px }
  }
</style>
