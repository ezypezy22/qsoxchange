<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Modal from "./Modal.svelte";
  import { installUpdate, updates } from "$lib/updates.svelte";
  import { releaseNotes, type Inline } from "$lib/releasenotes";

  /** The new version's notes, shown before it's installed: Update now, or Not now. */
  let update = $derived(updates.available);
  let blocks = $derived(releaseNotes(update?.body));
  let released = $derived.by(() => {
    const d = update?.date ? new Date(update.date.replace(" ", "T").replace(/ .*$/, "")) : null;
    return d && !Number.isNaN(d.getTime()) ? d.toLocaleDateString(undefined, { day: "numeric", month: "long", year: "numeric" }) : "";
  });

  const close = () => (updates.reviewing = false);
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
      You have {update.currentVersion}{released ? `; ${update.version} came out on ${released}` : ""}. Updating downloads it, installs
      it and restarts QSOXchange: your logs and settings are kept.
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

    {#snippet footer()}
      <button onclick={close}>Not now</button>
      <button class="primary" onclick={installUpdate} disabled={updates.installing}>Update now</button>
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
</style>
