<script lang="ts">
  import "../app.css";
  // Apply the saved appearance before the first paint of the main page.
  import "$lib/theme.svelte";
  import PanelWindow from "$lib/components/PanelWindow.svelte";
  import type { PanelId } from "$lib/components/ScorePanel.svelte";

  let { children } = $props();
  // A popped-out panel's window opens the app with ?panel=<id>.
  const panel = new URLSearchParams(location.search).get("panel") as PanelId | null;
</script>

{#if panel}
  <PanelWindow id={panel} />
{:else}
  {@render children()}
{/if}
