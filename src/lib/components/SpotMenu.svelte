<script lang="ts">
  import type { Spot } from "$lib/api";
  import { rotator, turnToCall } from "$lib/rotator.svelte";

  let {
    spot,
    x,
    y,
    onlookup,
    onwork,
    onchat,
    onclose,
  }: {
    spot: Spot;
    /** Where it was right-clicked, in the window. */
    x: number;
    y: number;
    onlookup: (spot: Spot) => void;
    onwork: (spot: Spot) => void;
    /** Post the spot in the chat; none when the chat is off. */
    onchat?: (spot: Spot) => void;
    onclose: () => void;
  } = $props();

  let el = $state<HTMLElement>();
  /** Its size once drawn (it has two to four items): a guess until then. */
  let size = $state({ w: 210, h: 120 });
  $effect(() => {
    if (el) size = { w: el.offsetWidth, h: el.offsetHeight };
  });
  // Kept inside the window, whichever edge it was clicked near.
  let left = $derived(Math.max(4, Math.min(x, (typeof window === "undefined" ? x : window.innerWidth) - size.w - 4)));
  let top = $derived(Math.max(4, Math.min(y, (typeof window === "undefined" ? y : window.innerHeight) - size.h - 4)));

  $effect(() => {
    el?.querySelector<HTMLElement>("button")?.focus();
  });
</script>

<svelte:window
  onpointerdown={(e) => {
    if (el && !el.contains(e.target as Node)) onclose();
  }}
  onkeydown={(e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onclose();
    }
  }}
  onblur={onclose}
/>

<div class="menu" role="menu" aria-label="{spot.call}" bind:this={el} style:left="{left}px" style:top="{top}px">
  <button
    role="menuitem"
    onclick={() => {
      // Read before closing: closing clears what the spot is read from.
      const s = spot;
      onclose();
      onlookup(s);
    }}>Look up {spot.call}…</button
  >
  <button
    role="menuitem"
    onclick={() => {
      const s = spot;
      onclose();
      onwork(s);
    }}>Work {spot.call}</button
  >
  {#if onchat}
    <button
      role="menuitem"
      onclick={() => {
        const s = spot;
        onclose();
        onchat(s);
      }}>Post {spot.call} in chat</button
    >
  {/if}
  {#if rotator.status.set_up}
    <button
      role="menuitem"
      onclick={() => {
        const s = spot;
        onclose();
        turnToCall(s.call);
      }}>Turn rotator to {spot.call}</button
    >
  {/if}
</div>

<style>
  .menu {
    position: fixed;
    z-index: 900;
    min-width: 190px;
    padding: 4px;
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.5);
    display: flex;
    flex-direction: column;
  }
  button {
    all: unset;
    cursor: pointer;
    padding: 5px 10px;
    border-radius: 3px;
    font-size: 0.85rem;
    color: var(--fg);
  }
  button:hover,
  button:focus-visible {
    background: var(--hover);
    color: var(--accent);
  }
</style>
