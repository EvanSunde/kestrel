<script lang="ts">
  import VndbAccount from "./VndbAccount.svelte";
  import { app } from "../state.svelte";
  import { call, pickFolder, pickFile } from "../api";


  let folder = $state(""), emulator = $state(""), args = $state("");
  let busy = $state(false), result = $state("");
  async function importRoms() {
    busy = true;
    try {
      const n = await call<number>("import_roms", { folder, emulator, args });
      result = n ? "Added " + n + (n === 1 ? " game." : " games.") : "No new ROMs found.";
    } catch (e) { result = String(e); }
    finally { busy = false; await app.refresh(); }
  }

</script>

<h2>ROMs</h2>
<p class="hint">Choose one system folder. Kestrel reads local artwork and descriptions from EmulationStation’s gamelist.xml, or uses filenames. Existing games are skipped.</p>
<div class="row"><input class="input" aria-label="ROM folder" placeholder="ROM folder" bind:value={folder} /><button class="btn" onclick={async () => folder = await pickFolder() ?? folder}>Browse</button></div>
<div class="row"><input class="input" aria-label="Emulator" placeholder="Emulator executable" bind:value={emulator} /><button class="btn" onclick={async () => emulator = await pickFile() ?? emulator}>Browse</button></div>
<div class="row"><input class="input" aria-label="Emulator arguments" placeholder="Optional arguments before the ROM path" bind:value={args} /><button class="btn primary" disabled={busy || !folder || !emulator} onclick={importRoms}>{busy ? "Importing…" : "Import ROMs"}</button></div>
{#if result}<p>{result} <button class="btn sm" onclick={() => app.library("rom")}>View ROMs</button></p>{/if}

<h2>VNDB</h2>
<VndbAccount />
<style>
  .row { display:flex; gap:10px; align-items:center; margin:6px 0 }
  input { flex:1; min-width:0 }
  h2 { font-size:18px; margin:12px 0 0 }
</style>
