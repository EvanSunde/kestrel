<script lang="ts">
  import { onMount } from "svelte";
  import { Archive, RotateCcw, Trash2, FolderOpen, Plus, RefreshCw } from "@lucide/svelte";
  import { api, openPath, type Backup, type Game, type SaveInfo } from "../../api";
  import { app } from "../../state.svelte";
  import { bytes, date } from "../../format";

  let { game }: { game: Game } = $props();
  let info = $state<SaveInfo | null>(null);
  let backups = $state<Backup[]>([]);
  let busy = $state(false);
  let newPath = $state("");
  let loading = $state(true);

  async function load() {
    loading = true;
    try {
      [info, backups] = await Promise.all([api.saveInfo(game.id), api.backups(game.id)]);
    } catch (e) { app.toast(String(e), "error"); }
    loading = false;
  }
  onMount(load);

  async function backupNow() {
    busy = true;
    try {
      const b = await api.backup(game.id);
      if (b) app.toast(`Backed up ${b.files} files (${bytes(b.size)})`, "success");
      backups = await api.backups(game.id);
    } catch (e) { app.toast(String(e), "error"); }
    busy = false;
  }

  async function restore(b: Backup) {
    const r = await app.confirm({ title: "Restore this backup?", body: `Your current saves are replaced with the ones from ${date(b.created_at)}. Kestrel backs up the current state first, so you can undo this.`, confirm: "Restore" });
    if (!r.ok) return;
    try {
      const n = await api.restore(game.id, b.file);
      app.toast(`Restored ${n} files`, "success");
      load();
    } catch (e) { app.toast(String(e), "error"); }
  }

  async function del(b: Backup) {
    const r = await app.confirm({ title: "Delete this backup?", confirm: "Delete", danger: true });
    if (!r.ok) return;
    await api.deleteBackup(game.id, b.file);
    backups = await api.backups(game.id);
  }

  async function addPath() {
    if (!newPath.trim()) return;
    await app.save({ ...game, save_paths: [...game.save_paths, newPath.trim()] });
    newPath = "";
    load();
  }

  async function removePath(p: string) {
    await app.save({ ...game, save_paths: game.save_paths.filter((x) => x !== p) });
    load();
  }

  async function updateManifest() {
    busy = true;
    try { const n = await api.updateManifest(); app.toast(`Save database updated: ${n.toLocaleString()} games`, "success"); load(); }
    catch (e) { app.toast(String(e), "error"); }
    busy = false;
  }

  const labels: Record<string, string> = { auto: "After playing", manual: "Manual", "before-restore": "Before restore" };
  const found = $derived(info?.locations.filter((l) => l.files > 0) ?? []);
  const empty = $derived(info?.locations.filter((l) => l.files === 0) ?? []);
</script>

<div class="saves">
  <div class="col">
    <div class="head">
      <div>
        <h2>Save locations</h2>
        <p class="hint">
          {#if loading}Looking for saves…
          {:else if info?.manifest_entry}Matched “{info.manifest_entry}” in the Ludusavi database. {info.total_files} files, {bytes(info.total_size)}.
          {:else if info && !info.manifest_loaded}The save database hasn't been downloaded yet.
          {:else}Not in the Ludusavi database. Add a save folder below.{/if}
        </p>
      </div>
      <button class="btn sm ghost" onclick={updateManifest} disabled={busy} title="Download the latest Ludusavi manifest"><RefreshCw size={15} /> Update database</button>
    </div>

    {#if found.length}
      <ul class="locs">
        {#each found as l}
          <li>
            <div class="loc-main">
              <code>{l.paths.length === 1 ? l.paths[0] : l.resolved}</code>
              <span class="hint">{l.files} files, {bytes(l.size)}{l.custom ? ", added by you" : ""}</span>
            </div>
            <button class="btn sm icon ghost" onclick={() => openPath(l.paths[0])} aria-label="Open folder"><FolderOpen size={15} /></button>
          </li>
        {/each}
      </ul>
    {:else if !loading}
      <p class="none">No save files on disk yet. Play the game once, or add the folder yourself.</p>
    {/if}

    {#if empty.length}
      <details>
        <summary>{empty.length} other known location{empty.length > 1 ? "s" : ""} with nothing in them</summary>
        <ul class="locs dim">
          {#each empty as l}<li><code>{l.resolved}</code>{#if l.custom}<button class="btn sm ghost" onclick={() => removePath(l.pattern)}>Remove</button>{/if}</li>{/each}
        </ul>
      </details>
    {/if}
    {#if info?.has_registry}<p class="hint">This game also keeps some settings in the Windows registry. Those stay in the prefix and aren't backed up here.</p>{/if}

    <div class="add">
      <input class="input mono" bind:value={newPath} placeholder="<winDocuments>/My Games/Example or /home/you/.local/share/Example" spellcheck="false" />
      <button class="btn" onclick={addPath}><Plus size={15} /> Add folder</button>
    </div>
    <p class="hint">Use Ludusavi placeholders like &lt;base&gt;, &lt;winAppData&gt; or &lt;winDocuments&gt;. They resolve inside this game's prefix.</p>
  </div>

  <div class="col">
    <div class="head">
      <div>
        <h2>Backups</h2>
        <p class="hint">{app.settings?.auto_backup_on_exit ? `Saves are backed up automatically after each session. The last ${app.settings.backups_to_keep} are kept.` : "Automatic backups are off in Settings."}</p>
      </div>
      <button class="btn primary sm" onclick={backupNow} disabled={busy || !found.length}><Archive size={15} /> Back up now</button>
    </div>
    {#if backups.length}
      <ul class="backups">
        {#each backups as b (b.file)}
          <li>
            <div class="b-main">
              <span>{date(b.created_at)}</span>
              <span class="hint">{labels[b.label] ?? b.label}, {bytes(b.size)}</span>
            </div>
            <button class="btn sm" onclick={() => restore(b)}><RotateCcw size={14} /> Restore</button>
            <button class="btn sm icon ghost" onclick={() => del(b)} aria-label="Delete backup"><Trash2 size={15} /></button>
          </li>
        {/each}
      </ul>
      <button class="btn sm ghost" onclick={() => openPath(backups[0].file.substring(0, backups[0].file.lastIndexOf("/")))}><FolderOpen size={15} /> Open backups folder</button>
    {:else}
      <p class="none">No backups yet.</p>
    {/if}
  </div>
</div>

<style>
  .saves { display: grid; grid-template-columns: 1.3fr 1fr; gap: 40px; align-items: start; max-width: 1200px; }
  .col { display: grid; gap: 14px; }
  .head { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
  .head h2 { font-size: 18px; margin-bottom: 4px; }
  .locs, .backups { list-style: none; margin: 0; padding: 0; display: grid; gap: 8px; }
  .locs li, .backups li { display: flex; align-items: center; gap: 10px; padding: 10px 12px; background: var(--surface); border: 1px solid var(--line-soft); border-radius: 10px; }
  .loc-main, .b-main { flex: 1; display: grid; gap: 2px; min-width: 0; }
  code { font-size: 12px; color: var(--text); word-break: break-all; user-select: text; -webkit-user-select: text; }
  .dim li { background: transparent; }
  .dim code { color: var(--muted); }
  details summary { cursor: pointer; color: var(--muted); font-size: 13px; padding: 4px 0; }
  details ul { margin-top: 8px; }
  .add { display: flex; gap: 8px; }
  .mono { font-family: ui-monospace, monospace; font-size: 12.5px; }
  .none { color: var(--muted); padding: 18px; border: 1px dashed var(--line); border-radius: 12px; }
  @media (max-width: 1100px) { .saves { grid-template-columns: 1fr; } }
</style>
