<script lang="ts">
  import type { QsoRow } from "$lib/api";

  let {
    qsos,
    current,
    counts,
    confirmedOf,
    label,
  }: {
    qsos: QsoRow[];
    /** The current DXCC entities: only these count. */
    current: Set<number>;
    /** Whether a contact counts, for the mode shown. */
    counts: (r: QsoRow) => boolean;
    /** Whether a contact is confirmed, as the award counts it. */
    confirmedOf: (r: QsoRow) => boolean;
    /** The mode shown, for the chart's name. */
    label: string;
  } = $props();

  const W = 820;
  const H = 260;
  const PAD = { l: 40, r: 108, t: 14, b: 26 };

  /** Month by month: countries worked, and confirmed (by the date of the contact that confirms them). */
  let series = $derived.by(() => {
    const firstWorked = new Map<number, number>();
    const firstConfirmed = new Map<number, number>();
    for (const r of qsos) {
      if (r.dxcc == null || r.qtc || !current.has(r.dxcc) || !counts(r)) continue;
      const t = Date.parse(r.time);
      if ((firstWorked.get(r.dxcc) ?? Infinity) > t) firstWorked.set(r.dxcc, t);
      if (confirmedOf(r) && (firstConfirmed.get(r.dxcc) ?? Infinity) > t) firstConfirmed.set(r.dxcc, t);
    }
    if (!firstWorked.size) return null;
    const start = new Date(Math.min(...firstWorked.values()));
    const now = new Date();
    const months: { at: Date; worked: number; confirmed: number }[] = [];
    const w = [...firstWorked.values()].sort((a, b) => a - b);
    const c = [...firstConfirmed.values()].sort((a, b) => a - b);
    let wi = 0;
    let ci = 0;
    for (let y = start.getUTCFullYear(), m = start.getUTCMonth(); ; m++) {
      if (m === 12) {
        m = 0;
        y++;
      }
      const end = Date.UTC(y, m + 1, 1);
      while (wi < w.length && w[wi] < end) wi++;
      while (ci < c.length && c[ci] < end) ci++;
      months.push({ at: new Date(Date.UTC(y, m, 1)), worked: wi, confirmed: ci });
      if (end > now.getTime()) break;
    }
    return months;
  });

  let max = $derived(series ? niceMax(series.at(-1)!.worked) : 100);
  function niceMax(n: number) {
    const step = n > 200 ? 50 : n > 80 ? 25 : 10;
    return Math.max(step, Math.ceil((n + 1) / step) * step);
  }
  let ticks = $derived.by(() => {
    const step = max > 200 ? 50 : max > 80 ? 25 : 10;
    return Array.from({ length: Math.floor(max / step) + 1 }, (_, i) => i * step);
  });

  const x = (i: number) => PAD.l + (series && series.length > 1 ? (i / (series.length - 1)) * (W - PAD.l - PAD.r) : 0);
  const y = (v: number) => PAD.t + (1 - v / max) * (H - PAD.t - PAD.b);
  const path = (key: "worked" | "confirmed") =>
    series ? series.map((p, i) => `${i ? "L" : "M"}${x(i).toFixed(1)},${y(p[key]).toFixed(1)}`).join("") : "";

  /** January of each year along the bottom (every other year when there are many). */
  let years = $derived.by(() => {
    if (!series) return [];
    const jan = series.map((p, i) => ({ i, year: p.at.getUTCFullYear(), m: p.at.getUTCMonth() })).filter((p) => p.m === 0);
    const every = jan.length > 12 ? 2 : 1;
    return jan.filter((_, k) => k % every === 0);
  });

  // ---- The crosshair: the month under the pointer. ----
  let svg = $state<SVGSVGElement>();
  let hover = $state<number | null>(null);
  function move(e: PointerEvent) {
    if (!series || !svg) return;
    const box = svg.getBoundingClientRect();
    const px = ((e.clientX - box.left) / box.width) * W;
    const i = Math.round(((px - PAD.l) / (W - PAD.l - PAD.r)) * (series.length - 1));
    hover = Math.max(0, Math.min(series.length - 1, i));
  }
  const monthName = (d: Date) => d.toLocaleDateString("en-AU", { month: "short", year: "numeric", timeZone: "UTC" });
</script>

{#if !series}
  <p class="muted">No countries worked{label === "Mixed" ? "" : ` on ${label}`} yet.</p>
{:else}
  {@const last = series.at(-1)!}
  <div class="viz-root">
    <div class="legend">
      <span><i class="key worked"></i>Worked</span>
      <span><i class="key confirmed"></i>Confirmed</span>
      <span class="muted">{label}, current entities, by month</span>
    </div>
    <svg
      bind:this={svg}
      viewBox="0 0 {W} {H}"
      role="img"
      aria-label="{label} DXCC countries over time: {last.worked} worked and {last.confirmed} confirmed now"
      onpointermove={move}
      onpointerleave={() => (hover = null)}
    >
      {#each ticks as t (t)}
        <line class="grid" x1={PAD.l} x2={W - PAD.r} y1={y(t)} y2={y(t)} />
        <text class="tick" x={PAD.l - 6} y={y(t) + 3} text-anchor="end">{t}</text>
      {/each}
      {#if max >= 100}
        <line class="goal" x1={PAD.l} x2={W - PAD.r} y1={y(100)} y2={y(100)} />
        <text class="goaltext" x={PAD.l + 4} y={y(100) - 4}>DXCC 100</text>
      {/if}
      {#each years as yr (yr.i)}
        <text class="tick" x={x(yr.i)} y={H - 8} text-anchor="middle">{yr.year}</text>
      {/each}
      <path class="line worked" d={path("worked")} />
      <path class="line confirmed" d={path("confirmed")} />
      <!-- Direct labels at the ends. -->
      <text class="end" x={x(series.length - 1) + 8} y={y(last.worked) + 4}>{last.worked} worked</text>
      <text class="end" x={x(series.length - 1) + 8} y={Math.max(y(last.confirmed) + 4, y(last.worked) + 18)}
        >{last.confirmed} confirmed</text
      >
      {#if hover !== null}
        {@const p = series[hover]}
        <line class="cross" x1={x(hover)} x2={x(hover)} y1={PAD.t} y2={H - PAD.b} />
        <circle class="dot worked" cx={x(hover)} cy={y(p.worked)} r="4.5" />
        <circle class="dot confirmed" cx={x(hover)} cy={y(p.confirmed)} r="4.5" />
      {/if}
      <!-- The whole plot catches the pointer, not just the lines. -->
      <rect x={PAD.l} y={PAD.t} width={W - PAD.l - PAD.r} height={H - PAD.t - PAD.b} fill="transparent" />
    </svg>
    {#if hover !== null}
      {@const p = series[hover]}
      <div class="tip" style:left="{(x(hover) / W) * 100}%" class:flip={hover > series.length * 0.6}>
        <b>{monthName(p.at)}</b>
        <span><i class="key worked"></i>{p.worked} worked</span>
        <span><i class="key confirmed"></i>{p.confirmed} confirmed</span>
      </div>
    {/if}
  </div>
  <p class="muted small">
    Confirmed counts a country from the date of the contact that confirms it, not the day the confirmation came in, which
    the log doesn't keep for every contact.
  </p>
{/if}

<style>
  /* Categorical slots 1 and 2 (blue, orange), validated on the app's dark and light panels. */
  .viz-root {
    --worked: #3987e5;
    --confirmed: #d95926;
    position: relative;
  }
  :global(:root[data-theme="light"]) .viz-root {
    --worked: #2a78d6;
    --confirmed: #eb6834;
  }
  svg {
    display: block;
    width: 100%;
    height: auto;
    overflow: visible;
  }
  .legend {
    display: flex;
    gap: 14px;
    align-items: center;
    font-size: 0.78rem;
    margin-bottom: 4px;
  }
  .key {
    display: inline-block;
    width: 14px;
    height: 3px;
    border-radius: 2px;
    margin-right: 5px;
    vertical-align: middle;
  }
  .key.worked {
    background: var(--worked);
  }
  .key.confirmed {
    background: var(--confirmed);
  }
  .grid {
    stroke: var(--border);
    stroke-width: 1;
  }
  .tick {
    fill: var(--muted);
    font-size: 11px;
  }
  .goal {
    stroke: var(--muted);
    stroke-width: 1;
    stroke-dasharray: 4 4;
  }
  .goaltext {
    fill: var(--muted);
    font-size: 10px;
  }
  .line {
    fill: none;
    stroke-width: 2;
    stroke-linejoin: round;
  }
  .line.worked {
    stroke: var(--worked);
  }
  .line.confirmed {
    stroke: var(--confirmed);
  }
  .end {
    fill: var(--fg);
    font-size: 11.5px;
  }
  .cross {
    stroke: var(--muted);
    stroke-width: 1;
  }
  .dot {
    stroke: var(--panel);
    stroke-width: 2;
  }
  .dot.worked {
    fill: var(--worked);
  }
  .dot.confirmed {
    fill: var(--confirmed);
  }
  .tip {
    position: absolute;
    top: 30px;
    transform: translateX(10px);
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 6px 9px;
    font-size: 0.78rem;
    background: var(--panel-2);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: 0 4px 16px rgb(0 0 0 / 0.35);
    pointer-events: none;
    white-space: nowrap;
  }
  .tip.flip {
    transform: translateX(calc(-100% - 10px));
  }
  .small {
    font-size: 0.78rem;
    margin: 8px 0 0;
  }
</style>
