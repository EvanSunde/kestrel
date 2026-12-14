<script lang="ts">
  import { FileSearch, PackagePlus } from "@lucide/svelte";
  import { api, pickFile } from "../api";
  import { app } from "../state.svelte";
  import Modal from "../components/Modal.svelte";

  let mode = $state<"exe" | "setup">("exe");
  let path = $state("");
  let title = $state("");
  let busy = $state(false);

  async function browse() {
    const f = await pickFile(
      mode === "setup" ? [{ name: "Installers", extensions: ["exe", "msi"] }] : undefined,
      mode === "setup" ? "Choose the game's installer" : "Choose the game's executable"
    );
    if (!f) return;
    path = f;
    if (!title) {
      const parts = f.split("/");
      const name = mode === "setup" ? parts[parts.length - 1].replace(/\.(exe|msi)$/i, "").replace(/^setup_?/i, "").replace(/_/g, " ").replace(/\s*\(\d+\)\s*$/, "").replace(/\s+\d+(\.\d+)+.*$/, "") : parts[parts.length - 2];
      title = name.replace(/[_.]+/g, " ").trim();
    }
  }

  async function submit() {
    if (!path) return;
    busy = true;
    try {
      if (mode === "exe") {
        const g = await api.addGame(path, title || undefined);
        await app.refresh();
        app.dialog = null;
        app.go({ name: "game", id: g.id });
        app.toast(`Added ${g.title}`, "success");
      } else {
        if (!title.trim()) { app.toast("Give the game a name first", "error"); busy = false; return; }
        await api.installFromSetup(path, title);
        app.dialog = null;
        app.toast("Installer started. Follow its steps; Kestrel finds the game when it's done.");
      }
    } catch (e) { app.toast(String(e), "error"); }
    busy = false;
  }
</script>

<Modal title="Add a game" onclose={() => (app.dialog = null)}>
  <div class="modes">
    <button class:on={mode === "exe"} onclick={() => { mode = "exe"; path = ""; }}>
      <FileSearch size={20} />
      <span><b>It's already installed</b><small>Point to the game's .exe, AppImage or Linux binary</small></span>
    </button>
    <button class:on={mode === "setup"} onclick={() => { mode = "setup"; path = ""; }}>
      <PackagePlus size={20} />
      <span><b>Run an installer</b><small>A GOG or other setup.exe, installed into its own Proton prefix</small></span>
    </button>
  </div>
  <div class="form">
    <label class="field">
      <span>{mode === "exe" ? "Executable" : "Installer"}</span>
      <div class="with-btn"><input class="input mono" bind:value={path} placeholder="/home/you/Games/…" spellcheck="false" /><button class="btn" onclick={browse}>Browse</button></div>
    </label>
    <label class="field">
      <span>Name</span>
      <input class="input" bind:value={title} placeholder={mode === "exe" ? "Taken from the folder name if empty" : "e.g. The Witcher 3"} />
      {#if mode === "setup"}<small>Install to the suggested location (inside C:). When the installer closes, Kestrel finds the game's executable.</small>{/if}
    </label>
  </div>
  {#snippet footer()}
    <button class="btn ghost" onclick={() => (app.dialog = null)}>Cancel</button>
    <button class="btn primary" onclick={submit} disabled={!path || busy}>{mode === "exe" ? "Add game" : "Start installer"}</button>
  {/snippet}
</Modal>

<style>
  .modes { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; margin-bottom: 18px; }
  .modes button { display: flex; gap: 12px; align-items: flex-start; text-align: left; padding: 14px; border-radius: 12px; border: 1px solid var(--line); background: var(--bg-2); color: var(--text-2); cursor: pointer; }
  .modes button.on { border-color: var(--accent); color: var(--text); background: color-mix(in srgb, var(--accent) 8%, var(--bg-2)); }
  .modes span { display: grid; gap: 3px; }
  .modes small { color: var(--muted); font-size: 12.5px; line-height: 1.4; }
  .form { display: grid; gap: 14px; }
  .with-btn { display: flex; gap: 8px; }
  .mono { font-family: ui-monospace, monospace; font-size: 12.5px; }
</style>
