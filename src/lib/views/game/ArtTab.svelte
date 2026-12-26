<script lang="ts">
  import { ImageUp, Search, RefreshCw } from "@lucide/svelte";
  import { api, img, pickFile, type Game } from "../../api";
  import { app } from "../../state.svelte";
  import Cover from "../../components/Cover.svelte";

  let { game }: { game: Game } = $props();
  let busy = $state(false);

  async function custom(kind: string) {
    const f = await pickFile([{ name: "Images", extensions: ["png", "jpg", "jpeg", "webp"] }], `Choose a ${kind} image`);
    if (!f) return;
    try { await api.setCustomArt(game.id, kind, f); app.toast("Artwork updated", "success"); } catch (e) { app.toast(String(e), "error"); }
  }

  async function refresh() {
    busy = true;
    await api.refreshMetadata([game.id]);
    busy = false;
  }
</script>

<div class="art">
  <div class="actions">
    <button class="btn primary" onclick={() => (app.dialog = { kind: "match", id: game.id })}><Search size={16} /> Find the right game</button>
    <button class="btn" onclick={refresh} disabled={busy || game.metadata_source === "none"}><RefreshCw size={16} class={busy ? "spin" : ""} /> Refresh info & art</button>
    <span class="hint">{game.metadata_source.startsWith("openvgdb:") ? "Info from OpenVGDB" : ({ libretro:"Cover from Libretro", steam: `Info from Steam (app ${game.steam_appid})`, gog: `Info from GOG (product ${game.gog_id})`, vndb: `Info from VNDB (${game.vndb_id})`, steamgriddb: "Art from SteamGridDB", gamelist: "Info from local gamelist.xml" } as Record<string, string>)[game.metadata_source] ?? "Not matched to a store page"}{app.settings?.steamgriddb_key ? ". SteamGridDB fills in missing art." : ""}</span>
  </div>

  <div class="slots">
    <div class="slot cover">
      <div class="frame portrait"><Cover {game} /></div>
      <div class="slot-foot"><span>Cover</span><button class="btn sm" onclick={() => custom("cover")}><ImageUp size={14} /> Replace</button></div>
    </div>
    <div class="slot hero">
      <div class="frame wide">{#if game.hero}<img src={img(game.hero, app.artV[game.id])} alt="" />{:else}<span class="hint">No background art</span>{/if}</div>
      <div class="slot-foot"><span>Background</span><button class="btn sm" onclick={() => custom("hero")}><ImageUp size={14} /> Replace</button></div>
    </div>
    <div class="slot logo">
      <div class="frame wide checker">{#if game.logo}<img class="contain" src={img(game.logo, app.artV[game.id])} alt="" />{:else}<span class="hint">No logo, the title is shown instead</span>{/if}</div>
      <div class="slot-foot"><span>Logo</span><button class="btn sm" onclick={() => custom("logo")}><ImageUp size={14} /> Replace</button></div>
    </div>
  </div>
</div>

<style>
  .art { display: grid; gap: 24px; }
  .actions { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .slots { display: grid; grid-template-columns: 200px 1fr 1fr; gap: 20px; align-items: start; }
  .slot { display: grid; gap: 10px; }
  .frame { border-radius: 12px; overflow: hidden; background: var(--surface); border: 1px solid var(--line-soft); display: grid; place-items: center; font-size: 20px; }
  .portrait { aspect-ratio: 2 / 3; }
  .wide { aspect-ratio: 16 / 9; }
  .frame img { width: 100%; height: 100%; object-fit: cover; }
  .frame img.contain { object-fit: contain; padding: 18px; }
  .checker { background: repeating-conic-gradient(#1a2030 0 25%, #151a27 0 50%) 0 0 / 18px 18px; }
  .slot-foot { display: flex; justify-content: space-between; align-items: center; font-weight: 600; }
  @media (max-width: 1100px) { .slots { grid-template-columns: 160px 1fr; } .logo { grid-column: 2; } }
</style>
