<script lang="ts">
  let { size = 22, wordmark = true }: { size?: number; wordmark?: boolean } = $props();
</script>

<span class="brand" style="--size: {size}px">
  <svg viewBox="0 0 32 32" width={size} height={size} aria-hidden="true">
    <rect x="1" y="1" width="30" height="30" rx="6" class="plate" />
    <path d="M11 6.5 21 16.5M21 6.5 11 16.5" class="x" />
    <!-- X in Morse code: dash dot dot dash -->
    <path d="M7.5 24H11M21 24H24.5" class="dash" />
    <circle cx="14.2" cy="24" r="1.4" class="dot" />
    <circle cx="17.8" cy="24" r="1.4" class="dot" />
  </svg>
  {#if wordmark}
    <span class="word">QSO<span class="x-letter">X</span>change</span>
  {/if}
</span>

<style>
  .brand {
    display: inline-flex;
    align-items: center;
    gap: calc(var(--size) * 0.4);
  }
  svg {
    flex: none;
    filter: drop-shadow(0 0 4px rgb(255 166 48 / 0.35));
  }
  .plate {
    fill: var(--readout-bg);
    stroke: var(--accent);
    stroke-width: 1.5;
  }
  .x {
    stroke: var(--readout-fg);
    stroke-width: 3.2;
    stroke-linecap: round;
    fill: none;
  }
  .dash {
    stroke: var(--readout-fg);
    stroke-width: 2.6;
    stroke-linecap: round;
    fill: none;
  }
  .dot {
    fill: var(--readout-fg);
  }
  .word {
    font-size: calc(var(--size) * 0.8);
    font-weight: 800;
    letter-spacing: 0.02em;
  }
  .x-letter {
    color: var(--accent);
  }
</style>
