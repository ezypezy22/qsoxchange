<script lang="ts">
  let { onclick }: { onclick: () => void } = $props();
</script>

<button class="pop" {onclick} title="Pop out into its own window" aria-label="Pop out into its own window">
  <svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true">
    <path d="M9 2h5v5M14 2 7.5 8.5M12 9.5V14H2V4h4.5" fill="none" stroke="currentColor" stroke-width="1.5" />
  </svg>
</button>

<style>
  .pop {
    all: unset;
    display: inline-grid;
    place-items: center;
    width: 20px;
    height: 20px;
    margin-left: 4px;
    border-radius: 3px;
    color: var(--muted);
    cursor: pointer;
  }
  .pop:hover,
  .pop:focus-visible {
    color: var(--accent);
    background: var(--hover);
  }
</style>
