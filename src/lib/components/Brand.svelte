<script lang="ts">
  let { size = 22, wordmark = true }: { size?: number; wordmark?: boolean } = $props();
</script>

<span class="brand" style="--size: {size}px">
  <svg viewBox="0 0 32 32" width={size} height={size} aria-hidden="true">
    <rect x="1" y="1" width="30" height="30" rx="6" class="plate" />
    <path d="M8 13 20 25M20 13 8 25" class="x" />
    <path d="M20 5.5a7 7 0 0 1 6.5 6.5M20 1.8a10.5 10.5 0 0 1 10.2 10.2" class="waves" />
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
  .waves {
    stroke: var(--readout-fg);
    stroke-width: 1.8;
    stroke-linecap: round;
    fill: none;
    opacity: 0.75;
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
