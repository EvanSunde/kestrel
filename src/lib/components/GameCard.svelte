<script lang="ts">
  import { Play, Star } from "@lucide/svelte";
  import type { Game } from "../api";
  import { app } from "../state.svelte";
  import { duration } from "../format";
  import Cover from "./Cover.svelte";

  let { game, oncontext }: { game: Game; oncontext?: (e: MouseEvent, g: Game) => void } = $props();
  const status = $derived(app.status(game));
  const running = $derived(!!app.running[game.id]);
</script>

<div class="card" class:running class:gone={!game.installed}>
  <button
    class="art"
    data-nav-default
    onclick={() => app.go({ name: "game", id: game.id })}
    ondblclick={() => app.play(game.id)}
    oncontextmenu={(e) => { e.preventDefault(); oncontext?.(e, game); }}
    aria-label={game.title}
  >
    <Cover {game} />
    <span class="shade"></span>
    {#if game.favorite}<span class="fav"><Star size={14} fill="currentColor" /></span>{/if}
    {#if running}<span class="live">Playing</span>{/if}
    {#if !game.installed}<span class="gone-tag">Not installed</span>{/if}
  </button>
  <button class="play" tabindex="-1" hidden={!game.installed} aria-label="Play {game.title}" onclick={() => app.play(game.id)}><Play size={18} fill="currentColor" /></button>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="meta" onclick={() => app.go({ name: "game", id: game.id })}>
    <span class="title" title={game.title}>{game.title}</span>
    <span class="sub num">
      <button class="status" data-status={status} onclick={(e) => { e.stopPropagation(); app.library(status); }}>{status}</button>
      {game.playtime ? duration(game.playtime, true) : !game.installed ? "Not installed" : game.kind === "steam" ? "Steam" : "New"}</span>
  </div>
</div>

<style>
  .card { position: relative; display: grid; gap: 9px; min-width: 0; }
  .art { position: relative; aspect-ratio: 2 / 3; border-radius: 12px; overflow: hidden; border: 0; padding: 0; background: var(--surface); cursor: pointer; font-size: calc(var(--card, 190px) / 10);
    box-shadow: 0 1px 0 rgb(255 255 255 / 0.04) inset, 0 10px 24px -14px rgb(0 0 0 / 0.8);
    transition: transform 0.22s var(--ease), box-shadow 0.22s var(--ease); }
  .art:hover, .art:focus-visible { transform: translateY(-4px); box-shadow: 0 22px 40px -18px rgb(0 0 0 / 0.9); }
  :global(body.pad) .art:focus { transform: translateY(-4px) scale(1.03); outline-offset: 4px; }
  .shade { position: absolute; inset: 0; background: linear-gradient(180deg, transparent 55%, rgb(0 0 0 / 0.55)); opacity: 0; transition: opacity 0.2s; }
  .card:hover .shade { opacity: 1; }
  .fav { position: absolute; top: 8px; right: 8px; color: var(--accent); filter: drop-shadow(0 1px 3px rgb(0 0 0 / 0.7)); }
  .live { position: absolute; top: 8px; left: 8px; font-size: 11.5px; font-weight: 700; padding: 3px 8px; border-radius: 6px; background: var(--ok); color: #06251a; }
  .running .art { box-shadow: 0 0 0 2px var(--ok), 0 18px 40px -18px rgb(0 0 0 / 0.9); }
  .play { position: absolute; left: 10px; top: calc(var(--card, 190px) * 1.5 - 54px); width: 44px; height: 44px; border-radius: 50%; border: 0; display: grid; place-items: center; background: var(--accent); color: var(--accent-ink); cursor: pointer; opacity: 0; transform: translateY(6px); transition: opacity 0.18s, transform 0.18s var(--ease); box-shadow: 0 8px 20px rgb(0 0 0 / 0.5); }
  .card:hover .play { opacity: 1; transform: none; }
  .play :global(svg) { margin-left: 2px; }
  .gone .art :global(img), .gone .art :global(.fallback) { filter: grayscale(0.85) brightness(0.55); }
  .gone .title { color: var(--text-2); }
  .gone-tag { position: absolute; left: 8px; bottom: 8px; font-size: 11.5px; font-weight: 650; padding: 3px 8px; border-radius: 6px; background: rgb(10 13 21 / 0.8); color: var(--text-2); }
  .meta { display: grid; gap: 1px; padding: 0 2px; min-width: 0; cursor: pointer; }
  .title { font-weight: 600; font-size: 13.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .status { cursor:pointer; padding:0; background:none; border:none; color:var(--accent); text-transform:capitalize; margin-right:6px }
  .status::before { content:""; display:inline-block; width:6px; height:6px; border-radius:100%; margin:0 5px 2px 0; background:currentColor }
  .status[data-status="backlog"] { color:var(--slate) }
  .status[data-status="completed"] { color:var(--ok) }
  .status[data-status="dropped"] { color:var(--muted) }
  .status:hover { text-decoration:underline }
  .sub { font-size: 12.5px; color: var(--muted); }
</style>
