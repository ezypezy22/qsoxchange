<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import Modal from "./Modal.svelte";
  import { api, errorText, SHARED_ONLINE_EVENT, type ShareStatus } from "$lib/api";

  let { onclose }: { onclose: () => void } = $props();

  let status = $state<ShareStatus>({ running: false, port: 0, addresses: [], operators: [] });
  let port = $state(7373);
  let pass = $state("");
  let error = $state("");
  let busy = $state(false);

  onMount(() => {
    api.shareStatus().then((s) => {
      status = s;
      if (s.running) port = s.port;
    });
    const unlisten = listen<string[]>(SHARED_ONLINE_EVENT, (e) => (status = { ...status, operators: e.payload }));
    return () => unlisten.then((f) => f());
  });

  async function start() {
    busy = true;
    error = "";
    try {
      status = await api.shareStart(port, pass);
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  async function stop() {
    busy = true;
    try {
      status = await api.shareStop();
    } finally {
      busy = false;
    }
  }
</script>

<Modal title="Share this log" {onclose}>
  <div class="share">
    {#if status.running}
      <p class="ok">Sharing this log. Others join with <strong>Join shared log…</strong> and the passphrase you chose.</p>
      <p class="muted">Their address:</p>
      <ul class="addr mono">
        {#each status.addresses as a (a)}<li>{a}</li>{:else}<li>port {status.port} on this computer</li>{/each}
      </ul>
      <p class="muted">Joined now:</p>
      <ul class="ops mono">
        {#each status.operators as o (o)}<li>{o}</li>{:else}<li class="muted">nobody yet</li>{/each}
      </ul>
    {:else}
      <p>
        Let other computers log into this log with you, as in a multi-operator station. This computer keeps the log: they send it their
        contacts, it scores them and gives out the serial numbers, and everyone sees the same log as it changes. Each computer keeps its own
        radio.
      </p>
      <label>
        Passphrase the others will need
        <input type="password" bind:value={pass} autocomplete="off" placeholder="at least 4 characters" />
      </label>
      <label>
        Port
        <input class="mono port" type="number" min="1024" max="65535" bind:value={port} />
      </label>
    {/if}
    {#if error}<p class="bad">{error}</p>{/if}
    <p class="muted small">
      The connection isn't encrypted, so use it on a network you trust (the shack's, or a VPN such as Tailscale), not across the open
      internet.
    </p>
  </div>
  {#snippet footer()}
    <button onclick={onclose}>Close</button>
    {#if status.running}
      <button class="danger" onclick={stop} disabled={busy}>Stop sharing</button>
    {:else}
      <button class="primary" onclick={start} disabled={busy || pass.trim().length < 4}>Start sharing</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .share {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: min(460px, 85vw);
  }
  p {
    margin: 2px 0;
    font-size: 0.9rem;
  }
  .muted {
    color: var(--muted);
  }
  .small {
    font-size: 0.78rem;
  }
  .ok {
    color: var(--ok);
    font-weight: 600;
  }
  .bad {
    color: var(--bad);
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.8rem;
    color: var(--label);
  }
  .port {
    width: 8ch;
  }
  ul {
    margin: 0;
    padding-left: 18px;
    font-size: 1rem;
  }
</style>
