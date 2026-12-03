<script lang="ts">
  import Modal from "./Modal.svelte";
  import type { CabrilloFinding } from "$lib/api";

  let {
    text,
    findings,
    onsave,
    onedit,
    onclose,
  }: {
    text: string;
    /** What the check found; empty when it found nothing. */
    findings: CabrilloFinding[];
    onsave: () => void;
    /** Open contact `qso` (from 1) to fix it. */
    onedit?: (qso: number, call: string) => void;
    onclose: () => void;
  } = $props();

  let errors = $derived(findings.filter((f) => f.level === "error").length);
  let warnings = $derived(findings.length - errors);
  const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
</script>

<Modal title="Cabrillo 3.0 log" {onclose} wide>
  <section class="check" class:bad={errors > 0} class:ok={!findings.length}>
    {#if !findings.length}
      <p><strong>✓ Checked: nothing to fix.</strong> The header is complete and every contact looks right.</p>
    {:else}
      <p>
        <strong>
          {#if errors}{plural(errors, "error")} to fix before sending{/if}{#if errors && warnings}, and {/if}{#if warnings}{plural(warnings, "warning")} worth a look{/if}.
        </strong>
        {#if onedit}Click a contact to edit it.{/if}
      </p>
      <ul>
        {#each findings as f, i (i)}
          <li class={f.level}>
            <span class="tag">{f.level === "error" ? "Error" : "Warning"}</span>
            {#if f.qso && onedit}
              <button class="link mono" onclick={() => onedit(f.qso!, f.call ?? "")} title="Edit this contact">
                #{f.qso} {f.call}
              </button>
            {:else if f.qso}
              <span class="mono">#{f.qso} {f.call}</span>
            {/if}
            <span>{f.text}</span>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <p class="hint">Check the header before saving. Upload the saved file at vklogchecker.com.</p>
  <pre>{text}</pre>

  {#snippet footer()}
    <button onclick={onclose}>Close</button>
    <button class="primary" onclick={onsave} title={errors ? "Save it as it is, errors and all" : ""}>
      {errors ? "Save anyway…" : "Save as…"}
    </button>
  {/snippet}
</Modal>

<style>
  .check {
    margin: 0 0 10px;
    padding: 8px 10px;
    border: 1px solid var(--border);
    border-left: 3px solid var(--warn);
    border-radius: 4px;
    background: var(--bg);
    font-size: 0.85rem;
  }
  .check.bad {
    border-left-color: var(--bad);
  }
  .check.ok {
    border-left-color: var(--ok);
  }
  .check p {
    margin: 0;
  }
  ul {
    list-style: none;
    margin: 6px 0 0;
    padding: 0;
    max-height: 14em;
    overflow: auto;
  }
  li {
    display: flex;
    gap: 8px;
    align-items: baseline;
    padding: 2px 0;
  }
  .tag {
    flex: none;
    width: 5.5em;
    font-size: 0.7rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  li.error .tag {
    color: var(--bad);
  }
  li.warning .tag {
    color: var(--warn);
  }
  .mono {
    flex: none;
    font-family: var(--mono, monospace);
  }
  .link {
    all: unset;
    flex: none;
    color: var(--accent);
    cursor: pointer;
    font-family: var(--mono, monospace);
  }
  .link:hover,
  .link:focus-visible {
    text-decoration: underline;
  }
  pre {
    margin: 0;
    padding: 10px;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 4px;
    font-size: 0.8rem;
    max-height: 50vh;
    overflow: auto;
  }
  .hint {
    margin: 0 0 8px;
    font-size: 0.85rem;
    color: var(--muted);
  }
</style>
