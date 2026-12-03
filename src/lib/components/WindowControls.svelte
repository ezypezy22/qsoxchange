<script lang="ts">
  // Minimise, maximise and close for the main window, which has no frame of its own.
  import { onMount } from "svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  const win = getCurrentWindow();
  let maximized = $state(false);

  onMount(() => {
    const update = () => win.isMaximized().then((m) => (maximized = m)).catch(() => {});
    update();
    const unlisten = win.onResized(update);
    return () => {
      unlisten.then((f) => f());
    };
  });
</script>

<div class="controls">
  <button onclick={() => win.minimize()} title="Minimise" aria-label="Minimise" tabindex="-1">
    <svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true"><path d="M1 5.5h8" /></svg>
  </button>
  <button
    onclick={() => win.toggleMaximize()}
    title={maximized ? "Restore" : "Maximise"}
    aria-label={maximized ? "Restore" : "Maximise"}
    tabindex="-1"
  >
    <svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true">
      {#if maximized}
        <path d="M3 1.5h5.5V7M1.5 3h5.5v5.5H1.5z" />
      {:else}
        <path d="M1.5 1.5h7v7h-7z" />
      {/if}
    </svg>
  </button>
  <button class="close" onclick={() => win.close()} title="Close" aria-label="Close" tabindex="-1">
    <svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true"><path d="M1.5 1.5l7 7M8.5 1.5l-7 7" /></svg>
  </button>
</div>

<style>
  .controls {
    display: flex;
    align-self: stretch;
    margin: -8px -14px -8px 0;
  }
  button {
    all: unset;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 46px;
    color: var(--muted);
    cursor: default;
  }
  button:hover {
    background: color-mix(in srgb, var(--fg) 12%, transparent);
    color: var(--fg);
  }
  button.close:hover {
    background: #c42b1c;
    color: #fff;
  }
  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1;
  }
</style>
