<script lang="ts">
  import { clockZ } from "$lib/contestinfo";
  import type { Spot } from "$lib/api";

  let {
    spot,
    count,
    ondismiss,
    onspot,
  }: {
    spot: Spot;
    /** How many times you've been spotted in the last 10 minutes. */
    count: number;
    ondismiss: () => void;
    /** Go to the spotted frequency, so you can see who's calling. */
    onspot?: (spot: Spot) => void;
  } = $props();
</script>

<div class="spotted" role="alert" aria-live="assertive">
  <div class="icon" aria-hidden="true">📡</div>
  <div class="text">
    <div class="big">YOU'RE BEING SPOTTED!</div>
    <div class="detail">
      <b class="mono">{spot.call}</b> on <b class="mono">{spot.freq_khz.toFixed(1)}</b>{spot.band ? ` (${spot.band})` : ""}
      {" · by "}<b>{spot.spotter}</b>{" at "}{clockZ(new Date(spot.time))}{spot.comment ? ` · “${spot.comment}”` : ""}
      {#if count > 1}<span class="count">{count}× in 10 minutes</span>{/if}
    </div>
  </div>
  {#if onspot}
    <button class="go" onclick={() => onspot(spot)} title="Tune to the frequency you were spotted on">Go to {spot.freq_khz.toFixed(1)}</button>
  {/if}
  <button class="x" onclick={ondismiss} aria-label="Dismiss the spotted alert" title="Dismiss">✕</button>
</div>

<style>
  .spotted {
    position: fixed;
    top: 10px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 1000;
    width: min(860px, 96vw);
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 12px 16px;
    border: 3px solid #fff;
    border-radius: 10px;
    background: linear-gradient(180deg, #e23a1f, #a81c0a);
    color: #fff;
    box-shadow: 0 0 0 4px rgb(226 58 31 / 0.55), 0 10px 40px rgb(0 0 0 / 0.65);
    animation: flash 0.9s ease-in-out infinite;
  }
  @keyframes flash {
    50% {
      box-shadow: 0 0 0 10px rgb(255 214 0 / 0.75), 0 10px 40px rgb(0 0 0 / 0.65);
      border-color: #ffd600;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .spotted {
      animation: none;
    }
  }
  .icon {
    font-size: 2.2rem;
    line-height: 1;
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  .big {
    font-size: 1.7rem;
    font-weight: 900;
    letter-spacing: 0.04em;
    line-height: 1.1;
    text-shadow: 0 2px 0 rgb(0 0 0 / 0.35);
  }
  .detail {
    margin-top: 3px;
    font-size: 1.05rem;
    overflow-wrap: anywhere;
  }
  .count {
    margin-left: 8px;
    padding: 1px 8px;
    border-radius: 10px;
    background: #fff;
    color: #a81c0a;
    font-weight: 800;
    font-size: 0.9rem;
  }
  button {
    all: unset;
    cursor: pointer;
    flex: none;
    padding: 7px 14px;
    border-radius: 6px;
    font-weight: 800;
  }
  .go {
    background: #fff;
    color: #a81c0a;
  }
  .go:hover,
  .go:focus-visible {
    background: #ffd600;
  }
  .x {
    font-size: 1.2rem;
    padding: 4px 10px;
    background: rgb(0 0 0 / 0.3);
  }
  .x:hover,
  .x:focus-visible {
    background: rgb(0 0 0 / 0.55);
  }
</style>
