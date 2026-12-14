<script lang="ts" module>
  // One shared chart tooltip: call tip.show(e, title, value) on hover and tip.hide() on leave.
  export const tip = $state({ on: false, x: 0, y: 0, title: "", value: "" });
  export function show(e: MouseEvent | FocusEvent, title: string, value: string) {
    const r = (e.currentTarget as Element).getBoundingClientRect();
    tip.on = true; tip.title = title; tip.value = value;
    tip.x = r.left + r.width / 2; tip.y = r.top;
  }
  export function hide() { tip.on = false; }
</script>

{#if tip.on}
  <div class="tip" style="left:{tip.x}px; top:{tip.y}px" role="tooltip">
    <span class="v num">{tip.value}</span>
    <span class="t">{tip.title}</span>
  </div>
{/if}

<style>
  .tip { position: fixed; z-index: 90; transform: translate(-50%, calc(-100% - 10px)); pointer-events: none; padding: 7px 10px; border-radius: 8px; background: var(--raised-2); border: 1px solid #3a4560; box-shadow: 0 10px 26px rgb(0 0 0 / 0.45); display: grid; gap: 1px; white-space: nowrap; }
  .v { font-weight: 650; font-size: 13.5px; }
  .t { font-size: 12px; color: var(--muted); }
</style>
