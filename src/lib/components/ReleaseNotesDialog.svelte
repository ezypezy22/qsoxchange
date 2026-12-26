<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Modal from "./Modal.svelte";
  import { installUpdate, ON_WINDOWS, restartNow, skipUpdate, updates } from "$lib/updates.svelte";
  import { releaseNotes, type Inline } from "$lib/releasenotes";

  /** The new version's notes, shown before it's installed: Install, Not now, or Skip this version. Once it's installed
   * (not on Windows, whose installer restarts QSOXchange itself): Restart now, or Later. */
  let update = $derived(updates.available);
  let blocks = $derived(releaseNotes(update?.body));
  let released = $derived.by(() => {
    const d = update?.date ? new Date(update.date.replace(" ", "T").replace(/ .*$/, "")) : null;
    return d && !Number.isNaN(d.getTime()) ? d.toLocaleDateString(undefined, { day: "numeric", month: "long", year: "numeric" }) : "";
  });

  // Not while it's downloading: the window shows how far it's got, then QSOXchange restarts.
  const close = () => {
    if (!updates.installing) updates.reviewing = false;
  };
</script>

{#snippet parts(list: Inline[])}
  {#each list as p, i (i)}
    {#if p.kind === "bold"}<b>{p.text}</b>{:else if p.kind === "code"}<code>{p.text}</code>{:else if p.kind === "link"}<a
        href={p.href}
        onclick={(e) => {
          e.preventDefault();
          openUrl(p.href);
        }}>{p.text}</a
      >{:else}{p.text}{/if}
  {/each}
{/snippet}

{#if update}
  <Modal title="What's new in QSOXchange {update.version}" onclose={close} wide>
    <p class="muted">
      You have {update.currentVersion}{released ? `; ${update.version} came out on ${released}` : ""}.
      {#if ON_WINDOWS}
        Install downloads it, closes QSOXchange to install it, and opens it again: your logs and settings are kept.
      {:else}
        Install downloads and installs it; then restart QSOXchange to start it. Your logs and settings are kept.
      {/if}
    </p>
    <div class="notes">
      {#each blocks as b, i (i)}
        {#if b.kind === "heading"}
          {#if b.level <= 3}<h3>{@render parts(b.parts)}</h3>{:else}<h4>{@render parts(b.parts)}</h4>{/if}
        {:else if b.kind === "item"}
          <p class="item">{@render parts(b.parts)}</p>
        {:else}
          <p>{@render parts(b.parts)}</p>
        {/if}
      {:else}
        <p class="muted">This version came without notes: the changelog on GitHub has them.</p>
      {/each}
    </div>

    {#if updates.installing}
      <div class="bar" role="progressbar" aria-valuenow={updates.progress != null ? Math.round(updates.progress * 100) : undefined}>
        <div class:busy={updates.progress == null} style:width="{updates.progress != null ? updates.progress * 100 : 30}%"></div>
      </div>
      <p class="status">{updates.message}{updates.progress != null ? ` ${Math.round(updates.progress * 100)}%` : ""}</p>
    {:else if updates.installed && !updates.error}
      <p class="status ok">{updates.message}</p>
    {:else if updates.error && updates.message}
      <p class="status bad">{updates.message}</p>
    {/if}

    {#snippet footer()}
      {#if updates.installed}
        <button onclick={close} title="The new version starts the next time QSOXchange opens">Later</button>
        <button class="primary" onclick={restartNow}>Restart now</button>
      {:else}
        <button
          class="skip"
          onclick={skipUpdate}
          disabled={updates.installing}
          title="Don't offer {update.version} again. The next version is offered as usual, and About › Check for updates still shows this one."
          >Skip this version</button
        >
        <button onclick={close} disabled={updates.installing}>Not now</button>
        <button
          class="primary"
          onclick={installUpdate}
          disabled={updates.installing}
          title={ON_WINDOWS ? "QSOXchange closes to install it, and opens again" : "Then restart QSOXchange to start it"}
        >
          {updates.installing ? "Installing…" : updates.error ? "Try again" : "Install"}
        </button>
      {/if}
    {/snippet}
  </Modal>
{/if}

<style>
  .notes {
    max-height: 55vh;
    overflow: auto;
    padding: 4px 12px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--panel-2);
    font-size: 0.88rem;
    line-height: 1.45;
  }
  h3 {
    margin: 12px 0 4px;
    font-size: 1rem;
    color: var(--accent);
  }
  h4 {
    margin: 10px 0 2px;
    font-size: 0.78rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--label);
  }
  p {
    margin: 4px 0;
  }
  .item {
    position: relative;
    padding-left: 14px;
  }
  .item::before {
    content: "•";
    position: absolute;
    left: 2px;
    color: var(--accent);
  }
  code {
    font-family: var(--mono, ui-monospace, monospace);
    font-size: 0.85em;
    padding: 0 3px;
    border-radius: 3px;
    background: var(--panel);
  }
  .muted {
    color: var(--muted);
    font-size: 0.85rem;
    margin: 0 0 8px;
  }
  .bar {
    margin-top: 10px;
    height: 8px;
    border-radius: 4px;
    background: var(--panel-2);
    border: 1px solid var(--border);
    overflow: hidden;
  }
  .bar div {
    height: 100%;
    background: var(--accent);
    transition: width 0.2s;
  }
  /* The size isn't known: a stripe going back and forth. */
  .bar .busy {
    animation: sweep 1.2s ease-in-out infinite alternate;
  }
  @keyframes sweep {
    from {
      margin-left: 0;
    }
    to {
      margin-left: 70%;
    }
  }
  .status {
    margin: 6px 0 0;
    font-size: 0.85rem;
  }
  .bad {
    color: var(--bad);
  }
  .ok {
    color: var(--ok);
  }
  /* Apart from Not now and Install, on the left: it's for good. */
  .skip {
    margin-right: auto;
  }
</style>
