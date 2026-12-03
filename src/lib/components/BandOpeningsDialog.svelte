<script lang="ts">
  import Modal from "./Modal.svelte";
  import { modeClass, type QsoRow } from "$lib/api";

  let { qsos, onclose }: { qsos: QsoRow[]; onclose: () => void } = $props();

  /** The bands the chart can show, in order; only those in the log are drawn. */
  const BANDS = ["160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m", "4m", "2m"];
  const HOURS = Array.from({ length: 24 }, (_, h) => h);
  const CONTINENTS: [string, string][] = [
    ["", "All continents"],
    ["EU", "Europe"],
    ["NA", "North America"],
    ["SA", "South America"],
    ["AS", "Asia"],
    ["AF", "Africa"],
    ["OC", "Oceania"],
    ["AN", "Antarctica"],
  ];
  const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  /** Colour steps: 1 (a few) to 6 (the busiest hour). */
  const STEPS = 6;

  let cont = $state("");
  let mode = $state<"" | "PH" | "CW" | "DG">("");
  /** "" every month, or 0-11 for that month in any year (the season). */
  let month = $state("");
  /** Each band against its own busiest hour, or every cell against the busiest one. */
  let scale = $state<"band" | "all">("band");
  let numbers = $state(false);

  /** Contacts by band and UTC hour, for the contacts the filters keep. */
  let grid = $derived.by(() => {
    const counts = new Map<string, number[]>();
    const countries = new Map<string, Map<string, number>>();
    let kept = 0;
    for (const r of qsos) {
      if (r.qtc || !BANDS.includes(r.band)) continue;
      if (cont && r.cont !== cont) continue;
      if (mode && modeClass(r.mode) !== mode) continue;
      const t = new Date(r.time);
      if (month !== "" && t.getUTCMonth() !== Number(month)) continue;
      const h = t.getUTCHours();
      let row = counts.get(r.band);
      if (!row) counts.set(r.band, (row = Array(24).fill(0)));
      row[h]++;
      kept++;
      if (r.country) {
        const k = `${r.band}|${h}`;
        let c = countries.get(k);
        if (!c) countries.set(k, (c = new Map()));
        c.set(r.country, (c.get(r.country) ?? 0) + 1);
      }
    }
    const bands = BANDS.filter((b) => counts.has(b));
    const all = Math.max(1, ...bands.flatMap((b) => counts.get(b)!));
    return { bands, counts, countries, kept, all };
  });

  function step(band: string, n: number): number {
    if (!n) return 0;
    const max = scale === "all" ? grid.all : Math.max(...grid.counts.get(band)!);
    return Math.max(1, Math.ceil((n / max) * STEPS));
  }

  const total = (band: string) => grid.counts.get(band)!.reduce((a, b) => a + b, 0);

  // ---- The tooltip: what's under the pointer. ----
  let tip = $state<{ x: number; y: number; band: string; hour: number } | null>(null);
  let tipText = $derived.by(() => {
    if (!tip) return null;
    const n = grid.counts.get(tip.band)![tip.hour];
    const top = [...(grid.countries.get(`${tip.band}|${tip.hour}`) ?? new Map<string, number>())]
      .sort((a, b) => b[1] - a[1])
      .slice(0, 3)
      .map(([c, k]) => `${c} ${k}`);
    const hh = (h: number) => String(h).padStart(2, "0");
    const share = total(tip.band) ? Math.round((n / total(tip.band)) * 100) : 0;
    return {
      head: `${tip.band}, ${hh(tip.hour)}:00–${hh((tip.hour + 1) % 24)}:00 UTC`,
      body: `${n.toLocaleString()} ${n === 1 ? "contact" : "contacts"}${n ? ` · ${share}% of ${tip.band}` : ""}`,
      top: top.join(" · "),
    };
  });
</script>

<Modal title="When bands open" {onclose} wide>
  <div class="filters">
    <select bind:value={cont} aria-label="Continent">
      {#each CONTINENTS as [k, name] (k)}<option value={k}>{name}</option>{/each}
    </select>
    <select bind:value={mode} aria-label="Mode">
      <option value="">All modes</option>
      <option value="PH">Phone</option>
      <option value="CW">CW</option>
      <option value="DG">Data</option>
    </select>
    <select bind:value={month} aria-label="Month">
      <option value="">Every month</option>
      {#each MONTHS as m, i (m)}<option value={String(i)}>{m}, any year</option>{/each}
    </select>
    <select bind:value={scale} aria-label="Shading">
      <option value="band">Shade each band by its busiest hour</option>
      <option value="all">Shade by the busiest hour overall</option>
    </select>
    <label class="check"><input type="checkbox" bind:checked={numbers} /> Show numbers</label>
  </div>

  {#if !grid.bands.length}
    <p class="muted">No contacts match.</p>
  {:else}
    <div class="viz-root" role="figure" aria-label="Contacts by band and UTC hour">
      <div class="grid" style:grid-template-columns="3.4rem repeat(24, minmax(0, 1fr)) 4.2rem">
        <span></span>
        {#each HOURS as h (h)}<span class="hour">{h % 3 === 0 ? String(h).padStart(2, "0") : ""}</span>{/each}
        <span class="hour right">Total</span>
        {#each grid.bands as b (b)}
          <span class="band">{b}</span>
          {#each HOURS as h (h)}
            {@const n = grid.counts.get(b)![h]}
            <span
              class="cell s{step(b, n)}"
              class:num={numbers}
              role="gridcell"
              tabindex="-1"
              aria-label="{b} {h}:00 UTC: {n} contacts"
              onpointerenter={(e) => (tip = { x: e.clientX, y: e.clientY, band: b, hour: h })}
              onpointermove={(e) => (tip = { x: e.clientX, y: e.clientY, band: b, hour: h })}
              onpointerleave={() => (tip = null)}
            >{numbers && n ? n : ""}</span>
          {/each}
          <span class="total">{total(b).toLocaleString()}</span>
        {/each}
        <span></span>
        <span class="axis">UTC hour</span>
      </div>
      <div class="legend" aria-hidden="true">
        <span>Fewer</span>
        {#each Array.from({ length: STEPS }, (_, i) => i + 1) as s (s)}<i class="cell s{s}"></i>{/each}
        <span>More contacts{scale === "band" ? ", against each band's busiest hour" : ""}</span>
      </div>
    </div>
    <p class="muted small">
      {grid.kept.toLocaleString()} contacts from this log, by the hour they were made (UTC). Your own log says when the bands
      have opened from your station, with your antennas and your hours on the air: an empty hour can also be one you're
      rarely on.
    </p>
  {/if}
</Modal>

{#if tip && tipText}
  <div
    class="tip"
    style:left="{tip.x + 300 > window.innerWidth ? tip.x - 294 : tip.x + 14}px"
    style:top="{tip.y + 14}px"
    role="tooltip"
  >
    <b>{tipText.head}</b>
    <span>{tipText.body}</span>
    {#if tipText.top}<span class="muted">{tipText.top}</span>{/if}
  </div>
{/if}

<style>
  /* The sequential ramp (one hue, blue), as the app's dark theme has it: few is near the
     surface, more is brighter. The light theme flips the anchor: more is darker. */
  .viz-root {
    --s1: #104281;
    --s2: #1c5cab;
    --s3: #2a78d6;
    --s4: #5598e7;
    --s5: #86b6ef;
    --s6: #b7d3f6;
    --empty: color-mix(in srgb, var(--fg) 4%, transparent);
  }
  :global(:root[data-theme="light"]) .viz-root {
    --s1: #b7d3f6;
    --s2: #86b6ef;
    --s3: #5598e7;
    --s4: #2a78d6;
    --s5: #1c5cab;
    --s6: #104281;
    --empty: color-mix(in srgb, var(--fg) 5%, transparent);
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-bottom: 12px;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 0.8rem;
  }
  .grid {
    display: grid;
    gap: 2px;
    align-items: center;
  }
  .hour {
    font-size: 0.68rem;
    color: var(--muted);
    text-align: left;
  }
  .right {
    text-align: right;
  }
  .band {
    font-size: 0.78rem;
    color: var(--fg);
  }
  .total {
    font-size: 0.75rem;
    color: var(--muted);
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .axis {
    grid-column: 2 / span 24;
    font-size: 0.68rem;
    color: var(--muted);
    text-align: center;
  }
  .cell {
    display: block;
    height: 22px;
    border-radius: 3px;
    background: var(--empty);
  }
  .cell.num {
    font-size: 0.62rem;
    line-height: 22px;
    text-align: center;
    color: var(--fg);
    font-variant-numeric: tabular-nums;
    overflow: hidden;
  }
  .cell.s1 { background: var(--s1); }
  .cell.s2 { background: var(--s2); }
  .cell.s3 { background: var(--s3); }
  .cell.s4 { background: var(--s4); }
  .cell.s5 { background: var(--s5); }
  .cell.s6 { background: var(--s6); }
  /* Numbers on the brightest steps (or darkest, on light) read in the surface's ink. */
  .viz-root .cell.num.s5,
  .viz-root .cell.num.s6 {
    color: var(--bg);
  }
  :global(:root[data-theme="light"]) .viz-root .cell.num.s5,
  :global(:root[data-theme="light"]) .viz-root .cell.num.s6 {
    color: #fff;
  }
  .cell:hover {
    outline: 2px solid var(--fg);
    outline-offset: -1px;
  }
  .legend {
    display: flex;
    align-items: center;
    gap: 3px;
    margin-top: 10px;
    font-size: 0.72rem;
    color: var(--muted);
  }
  .legend i {
    width: 18px;
    height: 10px;
  }
  .legend span:first-child {
    margin-right: 4px;
  }
  .legend span:last-child {
    margin-left: 4px;
  }
  .small {
    font-size: 0.78rem;
    margin: 10px 0 0;
  }
  .tip {
    position: fixed;
    z-index: 30;
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-width: 280px;
    padding: 6px 9px;
    font-size: 0.78rem;
    color: var(--fg);
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: 0 4px 16px rgb(0 0 0 / 0.35);
    pointer-events: none;
  }
</style>
