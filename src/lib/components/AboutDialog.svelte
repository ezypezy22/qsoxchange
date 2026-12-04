<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Brand from "./Brand.svelte";
  import Modal from "./Modal.svelte";
  import { checkForUpdate, installUpdate, updates } from "$lib/updates.svelte";

  let {
    version,
    checkUpdates = true,
    oncheckupdates,
    openDatabase = true,
    onopendatabase,
    onsetup,
    onresetlayout,
    onclose,
  }: {
    version: string;
    /** Look for a new version at startup. */
    checkUpdates?: boolean;
    oncheckupdates?: (on: boolean) => void;
    /** Open the last database at startup. */
    openDatabase?: boolean;
    onopendatabase?: (on: boolean) => void;
    /** Run the setup guide again. */
    onsetup?: () => void;
    /** Put the panels back in their first order and size. */
    onresetlayout?: () => void;
    onclose: () => void;
  } = $props();

  /** A release's notes as plain text: what's new (not how to install), without the markdown. */
  function plainNotes(body: string): string {
    const text = body.replace(/\r\n/g, "\n");
    const start = text.search(/^#+ What's new\s*$/m);
    const end = text.search(/^The full list of changes/m);
    return (start >= 0 ? text.slice(text.indexOf("\n", start) + 1, end > start ? end : undefined) : text)
      .replace(/^#+\s*/gm, "")
      .replace(/\*\*|`/g, "")
      .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
      .replace(/\n{3,}/g, "\n\n")
      .trim();
  }

  const github = "https://github.com/ezypezy22/qsoxchange";
  const openvkcl = "https://github.com/zl2brg/openvkcl";
  const gpl = "https://www.gnu.org/licenses/gpl-3.0.html";
</script>

<Modal title="About QSOXchange" {onclose}>
  <div class="about">
    <h3><Brand size={30} /></h3>
    <p class="muted">Version {version}</p>
    <p>A contest and DX logger for amateur radio.</p>
    <div class="updates">
      {#if updates.available}
        <button class="primary" onclick={installUpdate} disabled={updates.installing}>
          {updates.installing ? "Updating…" : `Install ${updates.available.version} and restart`}
        </button>
      {:else}
        <button onclick={() => checkForUpdate(false)} disabled={updates.checking}>
          {updates.checking ? "Looking…" : "Check for updates"}
        </button>
      {/if}
      {#if updates.message}<span class:bad={updates.error}>{updates.message}</span>{/if}
    </div>
    {#if updates.available?.body}<p class="notes small">{plainNotes(updates.available.body)}</p>{/if}
    {#if oncheckupdates}
      <label class="check small">
        <input type="checkbox" checked={checkUpdates} onchange={(e) => oncheckupdates(e.currentTarget.checked)} />
        Look for a new version when QSOXchange starts
      </label>
    {/if}
    {#if onopendatabase}
      <label class="check small">
        <input type="checkbox" checked={openDatabase} onchange={(e) => onopendatabase(e.currentTarget.checked)} />
        Open my database (and its last log) when QSOXchange starts
      </label>
    {/if}
    {#if onsetup || onresetlayout}
      <p class="actions">
        {#if onsetup}<button onclick={onsetup}>Run the setup guide…</button>{/if}
        {#if onresetlayout}
          <button onclick={onresetlayout} title="The tiles and the spectrum, entry line and log back in their first order, and the side panel its first width">
            Reset panel layout
          </button>
        {/if}
      </p>
    {/if}
    <dl>
      <dt>Maintainer</dt>
      <dd>VK2YI</dd>
      <dt>Project</dt>
      <dd><a href={github} onclick={(e) => (e.preventDefault(), openUrl(github))}>{github}</a></dd>
      <dt>Based on</dt>
      <dd>
        <a href={openvkcl} onclick={(e) => (e.preventDefault(), openUrl(openvkcl))}>OpenVKCL</a>, by Simon Eatough (ZL2BRG)
      </dd>
      <dt>Licence</dt>
      <dd><a href={gpl} onclick={(e) => (e.preventDefault(), openUrl(gpl))}>GNU GPL version 3 or later</a></dd>
    </dl>
    <p class="muted small">
      © 2026 VK2YI and contributors. Based on OpenVKCL, by Simon Eatough (ZL2BRG). QSOXchange is free software: you can
      redistribute and modify it under the terms of the GNU General Public License. It comes with ABSOLUTELY NO
      WARRANTY.
    </p>
    <p class="muted small">Radio control uses <a href="https://hamlib.github.io" onclick={(e) => (e.preventDefault(), openUrl("https://hamlib.github.io"))}>Hamlib</a>.</p>
  </div>

  {#snippet footer()}
    <button class="primary" onclick={onclose}>Close</button>
  {/snippet}
</Modal>

<style>
  .about {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  h3 {
    margin: 0;
    font-size: 1.3rem;
  }
  p {
    margin: 0;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 4px 16px;
    margin: 10px 0;
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
  }
  a {
    color: var(--accent);
  }
  .muted {
    color: var(--muted);
  }
  .small {
    font-size: 0.8rem;
  }
  .updates {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    margin-top: 6px;
    font-size: 0.85rem;
  }
  .bad {
    color: var(--bad);
  }
  .notes {
    white-space: pre-line;
    max-height: 8em;
    overflow: auto;
    color: var(--muted);
  }
  label.check {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
</style>
