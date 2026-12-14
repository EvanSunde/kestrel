<script lang="ts">
  import { gamescopeFlags, type GamescopeOpts } from "../api";
  import Toggle from "./Toggle.svelte";

  let { opts = $bindable() }: { opts: GamescopeOpts } = $props();

  const presets: [string, number, number][] = [["1280×720", 1280, 720], ["1920×1080", 1920, 1080], ["2560×1440", 2560, 1440], ["3840×2160", 3840, 2160]];
  const num = (e: Event) => Math.max(0, parseInt((e.currentTarget as HTMLInputElement).value) || 0);
</script>

<div class="gs">
  <div class="row">
    <div class="field">
      <span class="lbl">Output resolution</span>
      <div class="res">
        <input class="input" type="number" min="0" value={opts.output_w || ""} oninput={(e) => (opts.output_w = num(e))} placeholder="Auto" aria-label="Output width" />
        <span>×</span>
        <input class="input" type="number" min="0" value={opts.output_h || ""} oninput={(e) => (opts.output_h = num(e))} placeholder="Auto" aria-label="Output height" />
      </div>
      <small>Your screen or window size. Empty uses the display's.</small>
    </div>
    <div class="field">
      <span class="lbl">Game renders at</span>
      <div class="res">
        <input class="input" type="number" min="0" value={opts.game_w || ""} oninput={(e) => (opts.game_w = num(e))} placeholder="Same" aria-label="Game width" />
        <span>×</span>
        <input class="input" type="number" min="0" value={opts.game_h || ""} oninput={(e) => (opts.game_h = num(e))} placeholder="Same" aria-label="Game height" />
      </div>
      <div class="presets">{#each presets as [l, w, h]}<button class="chip" class:on={opts.game_w === w && opts.game_h === h} onclick={() => { opts.game_w = w; opts.game_h = h; }}>{l}</button>{/each}</div>
    </div>
  </div>

  <div class="row three">
    <label class="field"><span>Refresh rate</span><input class="input" type="number" min="0" value={opts.refresh || ""} oninput={(e) => (opts.refresh = num(e))} placeholder="Auto" /></label>
    <label class="field"><span>FPS limit</span><input class="input" type="number" min="0" value={opts.fps_limit || ""} oninput={(e) => (opts.fps_limit = num(e))} placeholder="None" /></label>
    <label class="field">
      <span>Display mode</span>
      <select class="input" bind:value={opts.mode}>
        <option value="fullscreen">Fullscreen</option>
        <option value="borderless">Borderless window</option>
        <option value="windowed">Window</option>
      </select>
    </label>
  </div>

  <div class="row three">
    <label class="field">
      <span>Upscaling</span>
      <select class="input" bind:value={opts.filter}>
        <option value="">Gamescope default</option>
        <option value="fsr">AMD FSR</option>
        <option value="nis">NVIDIA NIS</option>
        <option value="linear">Linear (smooth)</option>
        <option value="nearest">Nearest (sharp pixels)</option>
        <option value="pixel">Pixel art</option>
      </select>
    </label>
    <label class="field">
      <span>Scaling</span>
      <select class="input" bind:value={opts.scaler}>
        <option value="">Gamescope default</option>
        <option value="fit">Fit, keep aspect</option>
        <option value="fill">Fill, crop edges</option>
        <option value="stretch">Stretch</option>
        <option value="integer">Integer steps only</option>
      </select>
    </label>
    {#if opts.filter === "fsr" || opts.filter === "nis"}
      <label class="field">
        <span>Sharpness: {opts.sharpness ?? 2} (0 is sharpest)</span>
        <input type="range" min="0" max="20" value={opts.sharpness ?? 2} oninput={(e) => (opts.sharpness = num(e))} />
      </label>
    {/if}
  </div>

  <div class="toggles">
    <Toggle bind:checked={opts.grab_cursor} label="Lock the mouse to the game" hint="Fixes cameras that spin or cursors that escape" />
    <Toggle bind:checked={opts.adaptive_sync} label="Variable refresh rate (VRR)" hint="FreeSync / G-Sync when your display supports it" />
  </div>

  <label class="field">
    <span>Extra gamescope arguments</span>
    <input class="input mono" bind:value={opts.extra_args} placeholder="--expose-wayland --hdr-itm-enable" spellcheck="false" />
  </label>
  <div class="preview"><span class="hint">Runs as</span> <code>gamescope {gamescopeFlags(opts) || "(defaults)"} -- …</code></div>
</div>

<style>
  .gs { display: grid; gap: 16px; }
  .row { display: grid; grid-template-columns: 1fr 1fr; gap: 16px; }
  .row.three { grid-template-columns: repeat(3, 1fr); }
  .field { display: grid; gap: 6px; align-content: start; }
  .field > span, .lbl { font-size: 12.5px; color: var(--text-2); font-weight: 550; }
  .res { display: flex; align-items: center; gap: 8px; color: var(--muted); }
  .res .input { width: 110px; }
  .presets { display: flex; gap: 6px; flex-wrap: wrap; }
  .presets .chip { height: 26px; font-size: 12px; padding: 0 9px; }
  .toggles { border-top: 1px solid var(--line-soft); }
  .toggles > :global(*) { border-bottom: 1px solid var(--line-soft); }
  .mono { font-family: ui-monospace, monospace; font-size: 12.5px; }
  input[type="range"] { accent-color: var(--accent); }
  .preview { padding: 10px 12px; background: var(--bg-2); border: 1px solid var(--line-soft); border-radius: 9px; font-size: 12px; }
  .preview code { color: var(--text-2); user-select: text; -webkit-user-select: text; }
  @media (max-width: 1100px) { .row, .row.three { grid-template-columns: 1fr; } }
</style>
