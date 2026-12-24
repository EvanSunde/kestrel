<script lang="ts">
  import { onMount } from "svelte";
  import { Download, Trash2, Check, CircleAlert, Copy, RefreshCw, FolderOpen, ExternalLink } from "@lucide/svelte";
  import { api, openPath, openUrl, type Check as Chk, type ReleaseInfo, type Runner } from "../api";
  import { app } from "../state.svelte";
  import { bytes, clock } from "../format";

  let runners = $state<Runner[]>([]);
  let sources = $state<[string, string][]>([]);
  const source = $derived(app.ui.runnersSource);
  let releases = $state<ReleaseInfo[]>([]);
  let relError = $state("");
  let loadingRel = $state(false);
  let showAll = $state(false);
  let checks = $state<Chk[]>([]);

  let request = 0;
  async function loadReleases(force = false) {
    const current = ++request;
    loadingRel = true; relError = "";
    try {
      const data = await api.releases(source, force);
      if (current === request) releases = data;
    } catch (e) {
      if (current === request) { relError = String(e); releases = []; }
    } finally {
      if (current === request) loadingRel = false;
    }
  }
  onMount(async () => {
    sources = await api.runnerSources();
    checks = await api.checks();
  });
  $effect(() => { source; showAll = false; releases = []; });
  $effect(() => {
    app.runnerRevision;
    api.runners().then((data) => (runners = data));
    loadReleases();
  });

  const usable = $derived(runners.filter((r) => r.compatible));
  const defaultId = $derived(usable.find((r) => r.id === app.settings?.default_runner)?.id
    ?? usable.find((r) => r.name.startsWith("GE-Proton"))?.id ?? usable[0]?.id);

  async function setDefault(id: string) {
    if (!app.settings) return;
    await app.saveSettings({ ...app.settings, default_runner: id });
    app.toast("Default Proton updated", "success");
  }

  async function install(r: ReleaseInfo) {
    try {
      const makeDefault = usable.length === 0 || runners.some((x) => x.id === app.settings?.default_runner && !x.compatible);
      const id = await api.installRunner(r, makeDefault);
      if (id === null) return;
      if (makeDefault) app.toast(`${r.tag} installed and set as default`, "success");
      else app.toast(`${r.tag} installed`, "success", { label: "Make default", run: () => setDefault(id) });
      if (app.update?.tag === r.tag) app.update = null;
    } catch (e) { app.toast(String(e), "error"); }
  }

  async function remove(r: Runner) {
    const res = await app.confirm({ title: `Remove ${r.name}?`, body: "Games set to this version fall back to your default.", confirm: "Remove", danger: true });
    if (!res.ok) return;
    try { await api.removeRunner(r.id); } catch (e) { app.toast(String(e), "error"); }
  }

  const label: Record<string, string> = { managed: "Kestrel", steam: "Steam", system: "System" };
  const kindLabel = (r: Runner) => (r.kind === "wine" ? "Wine" : "Proton");
  const stage: Record<string, string> = { download: "Downloading", retry: "Retrying", verify: "Verifying", extract: "Unpacking", done: "Done" };
</script>

<div class="runners">
  <header>
    <h1>Wine & Proton</h1>
    <p class="lead">Windows games run through Proton by default. Each Proton build bundles Wine, DXVK and VKD3D-Proton and sets up a game's prefix on first launch. Your distro's Wine appears here as System Wine if you want to use it instead.</p>
  </header>

  {#if app.update}
    <div class="banner">
      <span><b>{app.update.tag}</b> is out. New builds bring game fixes and newer DXVK.</span>
      <button class="btn primary sm" disabled={!!app.progress[app.update.tag]} onclick={() => app.installUpdate()}><Download size={15} /> Install and make default</button>
    </div>
  {/if}

  <section>
    <h2>Installed</h2>
    {#if usable.length === 0}
      <p class="empty">No compatible Proton or Wine found. Install the latest GE-Proton below. It's the usual choice for non-Steam games.</p>
    {/if}
    {#if runners.length}
      <ul class="list">
        {#each runners as r (r.id)}
          <li class:def={r.id === defaultId}>
            <div class="main">
              <span class="name">{r.name}</span>
              <span class="hint path">{r.path}</span>
            </div>
            <span class="src">{kindLabel(r)}, {label[r.source]}</span>
            {#if !r.compatible}
              <span class="mismatch"><CircleAlert size={15} /> Wrong CPU architecture</span>
            {:else if r.id === defaultId}
              <span class="is-def"><Check size={15} /> Default</span>
            {:else}
              <button class="btn sm" onclick={() => setDefault(r.id)}>Make default</button>
            {/if}
            <button class="btn sm icon ghost" onclick={() => openPath(r.path)} aria-label="Open folder"><FolderOpen size={15} /></button>
            {#if r.removable}<button class="btn sm icon ghost" onclick={() => remove(r)} aria-label="Remove {r.name}"><Trash2 size={15} /></button>{/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section>
    <div class="row-head">
      <h2>Download</h2>
      <div class="seg">
        {#each sources as [id, name]}<button class:on={source === id} onclick={() => (app.ui.runnersSource = id)}>{name}</button>{/each}
      </div>
      <button class="btn sm ghost" onclick={() => loadReleases(true)} disabled={loadingRel}><RefreshCw size={14} class={loadingRel ? "spin" : ""} /> Check again</button>
    </div>
    <p class="hint">
      {#if source === "ge"}GloriousEggroll's build: the newest Wine and DXVK, plus fixes for games that aren't on Steam.
      {:else if source === "cachyos"}CachyOS's build: GE-style fixes, tuned for performance. Works on any distro.
      {:else}The Proton used by umu-launcher, closest to Valve's own.{/if}
    </p>
    {#if relError}
      <p class="empty error"><CircleAlert size={16} /> {relError}</p>
    {:else if !releases.length}
      <p class="empty">{loadingRel ? "Checking releases…" : "No compatible downloads found for this system."}</p>
    {:else}
      <ul class="list rel">
        {#each showAll ? releases : releases.slice(0, 5) as r, i (r.tag)}
          {@const p = app.progress[r.tag]}
          <li>
            <div class="main">
              <span class="name">{r.name}{#if i === 0}<span class="latest">Latest</span>{/if}</span>
              <span class="hint path" title={r.asset_name}>{r.asset_name}</span>
              <span class="hint">{new Date(r.published_at).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" })}, {bytes(r.size)}</span>
            </div>
            {#if p}
              <div class="prog">
                <span class="hint">{stage[p.stage]}{p.stage === "download" ? ` ${Math.floor(p.done / p.total * 100)}%` : "…"}</span>
                {#if p.stage === "download" || p.stage === "retry"}
                  <span class="hint">{bytes(p.done)} of {bytes(p.total)}</span>
                  {#if p.speed}
                    <span class="hint">{bytes(Math.round(p.speed))}/s · {clock(Math.ceil((p.total - p.done) / p.speed))} left</span>
                  {/if}
                {/if}
                <span class="bar"><span style="width:{p.stage === 'download' ? (p.done / Math.max(1, p.total)) * 100 : 100}%" class:indet={p.stage !== "download"}></span></span>
              </div>
              {#if p.stage === "download" || p.stage === "retry"}
                <button class="btn sm" onclick={() => api.pauseDownload(r.tag)}>Pause</button>
              {/if}
            {:else if r.installed}
              <span class="is-def muted"><Check size={15} /> Installed</span>
            {:else}
              <button class="btn sm" class:primary={i === 0} onclick={() => install(r)}><Download size={15} /> {r.partial_size ? (r.partial_size === r.size ? "Verify" : `Resume (${bytes(r.partial_size)})`) : "Install"}</button>
            {/if}
            <button class="btn sm icon ghost" onclick={() => openUrl(r.notes_url)} aria-label="Release notes"><ExternalLink size={15} /></button>
          </li>
        {/each}
      </ul>
      {#if releases.length > 5 && !showAll}<button class="btn sm ghost" onclick={() => (showAll = true)}>Show {releases.length - 5} older versions</button>{/if}
    {/if}
  </section>

  <section>
    <h2>System check</h2>
    <p class="hint">What your system has for gaming. Commands are for Arch Linux.</p>
    <ul class="checks">
      {#each checks as c (c.id)}
        <li class:bad={!c.ok}>
          <span class="ic">{#if c.ok}<Check size={16} />{:else}<CircleAlert size={16} />{/if}</span>
          <div class="main">
            <span class="name">{c.label}{#if !c.ok && c.required}<span class="req">Needed</span>{/if}</span>
            <span class="hint">{c.detail}</span>
            {#if !c.ok}
              <div class="fix"><code>{c.fix}</code><button class="btn sm icon ghost" onclick={async () => { await navigator.clipboard.writeText(c.fix.split("  (")[0]); app.toast("Command copied"); }} aria-label="Copy command"><Copy size={14} /></button></div>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
  </section>
</div>

<style>
  .runners { padding: 8px 36px 60px; display: grid; gap: 34px; max-width: 1000px; align-content: start; }
  header { display: grid; gap: 10px; }
  .lead { color: var(--text-2); max-width: 68ch; font-size: 15px; line-height: 1.6; }
  section { display: grid; gap: 12px; }
  h2 { font-size: 19px; }
  .banner { display: flex; align-items: center; gap: 16px; justify-content: space-between; padding: 14px 16px; border-radius: 14px; background: color-mix(in srgb, var(--accent) 12%, var(--surface)); border: 1px solid color-mix(in srgb, var(--accent) 35%, var(--line)); }
  .list { list-style: none; margin: 0; padding: 0; display: grid; gap: 6px; }
  .list li { display: flex; align-items: center; gap: 12px; padding: 12px 14px; border-radius: 12px; background: var(--surface); border: 1px solid var(--line-soft); }
  .list li.def { border-color: color-mix(in srgb, var(--accent) 40%, var(--line)); }
  .main { flex: 1; display: grid; gap: 2px; min-width: 0; }
  .name { font-weight: 600; display: flex; align-items: center; gap: 8px; }
  .path { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .src { font-size: 12px; color: var(--muted); padding: 2px 8px; border-radius: 6px; background: var(--raised); }
  .is-def { display: flex; align-items: center; gap: 6px; font-size: 13px; font-weight: 600; color: var(--accent); }
  .mismatch { color: var(--danger); font-size: 13px; display: flex; align-items: center; gap: 6px; }
  .is-def.muted { color: var(--muted); }
  .latest { font-size: 11.5px; font-weight: 650; color: var(--accent-ink); background: var(--accent); padding: 1px 7px; border-radius: 5px; }
  .row-head { display: flex; align-items: center; gap: 14px; }
  .row-head h2 { margin-right: auto; }
  .seg { display: flex; background: var(--surface); border: 1px solid var(--line); border-radius: 10px; padding: 3px; }
  .seg button { border: 0; background: transparent; color: var(--muted); height: 28px; padding: 0 12px; border-radius: 7px; cursor: pointer; font-weight: 600; font-size: 13px; }
  .seg button.on { background: var(--raised-2); color: var(--text); }
  .prog { width: 200px; display: grid; gap: 5px; }
  .bar { height: 6px; border-radius: 4px; background: var(--raised-2); overflow: hidden; }
  .bar span { display: block; height: 100%; background: var(--accent); transition: width 0.2s; }
  .bar span.indet { animation: ind 1.1s ease-in-out infinite; width: 40% !important; }
  @keyframes ind { from { transform: translateX(-100%); } to { transform: translateX(250%); } }
  .empty { padding: 16px; border: 1px dashed var(--line); border-radius: 12px; color: var(--text-2); display: flex; gap: 8px; align-items: center; }
  .empty.error { color: var(--danger); }
  .checks { list-style: none; margin: 0; padding: 0; display: grid; border-top: 1px solid var(--line-soft); }
  .checks li { display: flex; gap: 12px; padding: 12px 2px; border-bottom: 1px solid var(--line-soft); }
  .ic { color: var(--ok); padding-top: 2px; }
  .bad .ic { color: var(--accent); }
  .req { font-size: 11.5px; font-weight: 650; color: #2a0b08; background: var(--danger); padding: 1px 7px; border-radius: 5px; }
  .fix { display: flex; align-items: center; gap: 6px; margin-top: 6px; padding: 6px 6px 6px 10px; background: var(--bg-2); border: 1px solid var(--line-soft); border-radius: 8px; }
  .fix code { flex: 1; font-size: 12px; color: var(--text-2); user-select: text; -webkit-user-select: text; }
</style>
