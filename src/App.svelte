<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { app, viewKey } from "./lib/state.svelte";
  import { initNav, pushHandler } from "./lib/nav";
  import TitleBar from "./lib/components/TitleBar.svelte";
  import Sidebar from "./lib/components/Sidebar.svelte";
  import Toasts from "./lib/components/Toasts.svelte";
  import Library from "./lib/views/Library.svelte";
  import GameDetail from "./lib/views/GameDetail.svelte";
  import Discover from "./lib/views/Discover.svelte";
  import Stats from "./lib/views/Stats.svelte";
  import Runners from "./lib/views/Runners.svelte";
  import Settings from "./lib/views/Settings.svelte";
  import BigPicture from "./lib/views/BigPicture.svelte";
  import Sessions from "./lib/dialogs/Sessions.svelte";
  import AddGame from "./lib/dialogs/AddGame.svelte";
  import Match from "./lib/dialogs/Match.svelte";
  import Confirm from "./lib/dialogs/Confirm.svelte";

  const sections = ["library", "discover", "stats", "runners", "settings"] as const;
  let scroller = $state<HTMLElement>();

  onMount(() => {
    app.init();
    initNav();
    // App-wide buttons (lowest priority: views and dialogs push their own handlers on top).
    return pushHandler((b) => {
      if (b === "start" || b === "guide") { if (!app.dialog) app.bigPicture = !app.bigPicture; return true; }
      if (b === "b") { if (app.dialog) return false; app.back(); return true; }
      if ((b === "lb" || b === "rb") && app.view.name !== "game") {
        const i = sections.indexOf(app.view.name as (typeof sections)[number]);
        app.go({ name: sections[(i + (b === "rb" ? 1 : sections.length - 1)) % sections.length] });
        return true;
      }
    });
  });

  // Restore each section's scroll position when coming back to it.
  $effect(() => {
    const key = viewKey(app.view);
    const el = scroller;
    if (!el) return;
    app.scroller = el;
    const top = untrack(() => app.ui.scroll[key] ?? 0);
    tick().then(() => requestAnimationFrame(() => {
      if (viewKey(app.view) !== key) return;
      el.scrollTo({ top, behavior: "instant" });
      if (app.returnGame && key === "library") {
        el.querySelector<HTMLElement>(`[data-game="${app.returnGame}"] button.art`)?.focus({ preventScroll: true });
        app.returnGame = null;
      } else if (document.body.classList.contains("pad")) {
        const preferred = el.querySelector<HTMLElement>("[data-nav-default]") ?? el.querySelector<HTMLElement>("button:not(:disabled)");
        preferred?.focus({ preventScroll: true });
        preferred?.scrollIntoView({ block:"nearest", behavior:"instant" });
      }
    }));
  });
</script>

{#if app.ready}
  <div class="shell" class:hidden={app.bigPicture}>
    <Sidebar />
    <div class="content">
      <TitleBar />
      <main bind:this={scroller}>
        {#if app.view.name === "library"}<Library />
        {:else if app.view.name === "game"}<GameDetail id={app.view.id} tab={app.view.tab} />
        {:else if app.view.name === "discover"}<Discover />
        {:else if app.view.name === "stats"}<Stats />
        {:else if app.view.name === "runners"}<Runners />
        {:else if app.view.name === "settings"}<Settings />{/if}
      </main>
    </div>
  </div>
  {#if app.bigPicture}<BigPicture />{/if}

  {#if app.dialog?.kind === "sessions"}<Sessions query={app.dialog.query} />
  {:else if app.dialog?.kind === "add"}<AddGame />
  {:else if app.dialog?.kind === "match"}<Match id={app.dialog.id} />
  {:else if app.dialog?.kind === "confirm"}<Confirm opts={app.dialog.opts} resolve={app.dialog.resolve} />{/if}
{/if}
<Toasts />

<style>
  .shell { display: flex; height: 100vh; }
  .shell.hidden { visibility: hidden; }
  .content { flex: 1; display: flex; flex-direction: column; min-width: 0; position: relative; }
  .content > :global(.titlebar) { position: absolute; top: 0; left: 0; right: 0; }
  main { flex: 1; overflow-y: auto; overflow-x: hidden; padding-top: var(--titlebar); }
  main > :global(div) { animation: arrive 170ms var(--ease); }
  @keyframes arrive { from { opacity: 0; transform: translateY(5px); } }
</style>
