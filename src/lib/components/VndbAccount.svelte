<script lang="ts">
  import { onMount } from "svelte";
  import { BookOpen, ExternalLink } from "@lucide/svelte";
  import { call, openUrl } from "../api";
  import { app } from "../state.svelte";
  let { user = $bindable<string | null>(null), inline = false } = $props();
  let token = $state(""), loading = $state(true), error = $state("");
  onMount(() => { call<string | null>("vndb_account", {disconnect:false})
    .then(name => user = name).catch(e => error = String(e)).finally(() => loading = false); });
  function library() {
    app.discoverTab = "vndb";
    app.go({name:"discover"});
  }
  function reset() { app.vnPage = 1; app.vnLabel = 0; app.vnTerm = ""; }
  async function connect() {
    loading = true; error = "";
    try {
      user = await call<string>("vndb_login", {token:token.trim()});
      reset();
      if (!inline) library();
    } catch(e) { error = String(e); }
    finally { loading = false; token = ""; }
  }
  async function disconnect() {
    loading = true;
    try { await call("vndb_account", {disconnect:true}); user = null; reset(); }
    catch (e) { error = String(e); }
    finally { loading = false; }
  }
</script>
{#if user}
  <div class="account">
    <BookOpen size={18}/><strong>{user}</strong>
    {#if !inline}<button class="btn sm primary" onclick={library}>Open visual novels</button>{/if}
    <button class="btn sm ghost" disabled={loading} onclick={disconnect}>Disconnect</button>
  </div>
{:else}
  <div class="login panel">
    <h3>Connect your VNDB collection</h3>
    <p>Browse your lists, link installed games, and bring ratings and completion into Kestrel.</p>
    <form onsubmit={e => { e.preventDefault(); if (!loading && token.trim()) connect(); }}>
      <input class="input" type="password" autocomplete="off" aria-label="VNDB token" placeholder="VNDB API token" bind:value={token} />
      <button class="btn primary" disabled={!token.trim() || loading}>Sign in</button>
      <button class="btn" type="button" onclick={() => openUrl("https://vndb.org/u/tokens")}>Get token <ExternalLink size={14}/></button>
    </form>
    <small>Choose only <b>listread</b>. Your token stays in memory until you disconnect or quit.</small>
  </div>
{/if}
{#if error}<p role="alert">{error}</p>{/if}
<style>
  .account,form { display:flex; align-items:center; gap:12px; flex-wrap:wrap }
  .account { color:var(--text-2) }
  .account strong { margin-right:auto }
  .login { padding:20px; background:var(--bg-2); display:grid; gap:12px }
  form { max-width:600px }
  p { color:var(--text-2); margin:0 }
  small { color:var(--muted) }
  input { flex:1; min-width:160px }
</style>
