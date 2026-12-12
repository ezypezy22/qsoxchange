<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    title,
    onclose,
    children,
    footer,
    wide = false,
    huge = false,
    inline = false,
  }: {
    title: string;
    onclose: () => void;
    children: Snippet;
    footer?: Snippet;
    wide?: boolean;
    /** Nearly the whole window: for a picture (the log time-lapse). */
    huge?: boolean;
    /** Shown in place, inside another window (a tab of Settings): no frame, title or backdrop, and Escape is left to
     * the window it's in. */
    inline?: boolean;
  } = $props();

  function onkeydown(e: KeyboardEvent) {
    if (inline) return;
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onclose();
    }
  }
</script>

<svelte:window {onkeydown} />

{#if inline}
  <div class="inline" role="group" aria-label={title}>
    {@render children()}
    {#if footer}
      <footer>{@render footer()}</footer>
    {/if}
  </div>
{:else}
  <div class="backdrop">
    <div class="modal" class:wide class:huge role="dialog" aria-modal="true" aria-label={title}>
      <header>
        <h2>{title}</h2>
        <button class="icon" onclick={onclose} aria-label="Close">×</button>
      </header>
      <div class="body">
        {@render children()}
      </div>
      {#if footer}
        <footer>{@render footer()}</footer>
      {/if}
    </div>
  </div>
{/if}

<style>
  .inline footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.55);
    display: grid;
    place-items: center;
    z-index: 10;
  }
  .modal {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    width: min(560px, 94vw);
    max-height: 90vh;
    display: flex;
    flex-direction: column;
    box-shadow: 0 10px 40px rgb(0 0 0 / 0.5);
  }
  .modal.wide {
    width: min(900px, 94vw);
  }
  .modal.huge {
    width: min(1340px, 96vw);
    max-height: 96vh;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 16px;
    background: var(--panel-2);
    border-bottom: 2px solid color-mix(in srgb, var(--accent) 55%, var(--border));
  }
  h2 {
    margin: 0;
    font-size: 0.95rem;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--label);
  }
  .body {
    padding: 16px;
    overflow: auto;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 10px 16px;
    border-top: 1px solid var(--border);
  }
</style>
