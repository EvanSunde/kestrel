<script lang="ts">
  import { img, type Game } from "../api";
  import { app } from "../state.svelte";

  let { game, kind = "cover", mini = false }: { game: Game; kind?: "cover" | "hero"; mini?: boolean } = $props();
  let failed = $state(false);
  const src = $derived(img(kind === "hero" ? game.hero || game.cover : game.cover, app.artV[game.id] ?? 0));

  // Deterministic two-tone fallback derived from the title.
  function hue(s: string) { let h = 0; for (const c of s) h = (h * 31 + c.charCodeAt(0)) >>> 0; return h % 360; }
  const h = $derived(hue(game.title));
  $effect(() => { src; failed = false; });
</script>

{#if src && !failed}
  <img {src} alt="" loading="lazy" decoding="async" draggable="false" onerror={() => (failed = true)} />
{:else}
  <div class="fallback" style="--h:{h}">
    {#if !mini}<span>{game.title}</span>{/if}
  </div>
{/if}

<style>
  img { width: 100%; height: 100%; object-fit: cover; }
  .fallback {
    width: 100%; height: 100%; display: flex; align-items: flex-end; padding: 14% 12%;
    background:
      radial-gradient(120% 80% at 20% 10%, hsl(var(--h) 45% 32%) 0%, transparent 60%),
      linear-gradient(160deg, hsl(calc(var(--h) + 40) 30% 20%), hsl(var(--h) 25% 12%));
  }
  .fallback span {
    font-family: var(--display); font-weight: 700; font-size: clamp(14px, 1.35em, 26px); line-height: 1.05;
    letter-spacing: -0.02em; color: hsl(var(--h) 60% 88%); text-wrap: balance; overflow-wrap: anywhere;
  }
</style>
