<script lang="ts">
  import type { ConfirmOpts } from "../state.svelte";
  import { app } from "../state.svelte";
  import Modal from "../components/Modal.svelte";

  let { opts, resolve }: { opts: ConfirmOpts; resolve: (v: { ok: boolean; checked: boolean }) => void } = $props();
  let checked = $state(false);
  function done(ok: boolean) { app.dialog = null; resolve({ ok, checked }); }
</script>

<Modal title={opts.title} onclose={() => done(false)} width={460}>
  {#if opts.body}<p class="body">{opts.body}</p>{/if}
  {#if opts.check}<label class="check"><input type="checkbox" bind:checked /> {opts.check}</label>{/if}
  {#snippet footer()}
    <button class="btn ghost" onclick={() => done(false)}>Cancel</button>
    <button class="btn {opts.danger ? 'danger solid' : 'primary'}" onclick={() => done(true)} data-nav-default>{opts.confirm ?? "Continue"}</button>
  {/snippet}
</Modal>

<style>
  .body { color: var(--text-2); line-height: 1.6; }
  .check { display: flex; gap: 10px; align-items: flex-start; margin-top: 14px; color: var(--text-2); font-size: 13.5px; }
  .check input { margin-top: 3px; }
</style>
