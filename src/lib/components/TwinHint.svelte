<script lang="ts">
  import { api, type ParkInfo } from "$lib/api";
  import { isWwff, parkRefs, PARK_REF } from "$lib/exchange";

  /** Two-fers: for park references typed, the same park in the other program that isn't there yet (a POTA park's
   * VKFF reference, or the other way), from the downloaded lists, offline. Add puts it in. */
  let { value, onadd }: { value: string; onadd: (reference: string) => void } = $props();

  let twins = $state<ParkInfo[]>([]);
  $effect(() => {
    const refs = parkRefs(value).filter((r) => PARK_REF.test(r));
    // Only for a program not already there: a POTA park and a WWFF reference typed are a two-fer already.
    const wanted = refs.filter((r) => !refs.some((o) => isWwff(o) !== isWwff(r)));
    let current = true;
    Promise.all(wanted.map((r) => api.parkTwins(r).catch(() => [])))
      .then((all) => {
        if (!current) return;
        const seen = new Set(refs);
        twins = all.flat().filter((t) => !seen.has(t.reference) && (seen.add(t.reference), true));
      })
      .catch(() => {});
    return () => (current = false);
  });
</script>

{#if twins.length}
  <span class="twin">
    Two-fer?
    {#each twins as t (t.reference)}
      <button type="button" onclick={() => onadd(t.reference)} title="Add {t.reference}: {t.name}, the same park in {t.program === 'WWFF' ? 'WWFF (VKFF)' : 'POTA'}"
        >+ {t.reference}{t.name ? ` ${t.name}` : ""}</button
      >
    {/each}
  </span>
{/if}

<style>
  .twin {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    font-size: 0.75rem;
    color: var(--muted);
  }
  button {
    font-size: 0.72rem;
    padding: 0 6px;
    color: var(--ok);
    border-color: color-mix(in srgb, var(--ok) 50%, var(--border));
  }
</style>
