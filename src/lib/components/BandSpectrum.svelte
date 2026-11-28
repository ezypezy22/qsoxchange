<script lang="ts" module>
  /** Band edges and where CW, digital and phone sit (kHz), roughly the IARU plans. */
  type Plan = { lo: number; hi: number; cw: number; dig: number; step: number };
  const PLANS: Record<string, Plan> = {
    "160m": { lo: 1800, hi: 2000, cw: 1838, dig: 1843, step: 25 },
    "80m": { lo: 3500, hi: 3800, cw: 3570, dig: 3600, step: 50 },
    "60m": { lo: 5351.5, hi: 5366.5, cw: 5354, dig: 5357, step: 5 },
    "40m": { lo: 7000, hi: 7300, cw: 7040, dig: 7080, step: 50 },
    "30m": { lo: 10100, hi: 10150, cw: 10130, dig: 10150, step: 10 },
    "20m": { lo: 14000, hi: 14350, cw: 14070, dig: 14100, step: 50 },
    "17m": { lo: 18068, hi: 18168, cw: 18095, dig: 18110, step: 20 },
    "15m": { lo: 21000, hi: 21450, cw: 21070, dig: 21150, step: 50 },
    "12m": { lo: 24890, hi: 24990, cw: 24915, dig: 24930, step: 20 },
    "10m": { lo: 28000, hi: 29700, cw: 28070, dig: 28300, step: 200 },
    "6m": { lo: 50000, hi: 54000, cw: 50100, dig: 50320, step: 500 },
    "2m": { lo: 144000, hi: 148000, cw: 144100, dig: 144150, step: 500 },
  };

  export function hasSpectrum(band: string): boolean {
    return band in PLANS;
  }
</script>

<script lang="ts">
  import { hhmm, type QsoRow, type Spot } from "$lib/api";

  let {
    band,
    freqKhz,
    spots,
    qsos,
    onspot,
  }: {
    band: string;
    /** The radio's frequency, when it's connected. */
    freqKhz: number | null;
    /** Recent cluster spots, oldest first. */
    spots: Spot[];
    /** The whole log, to tell which spots are needed. */
    qsos: QsoRow[];
    onspot: (spot: Spot) => void;
  } = $props();

  /** How long a spot stays on the strip. */
  const SHOW_MS = 30 * 60_000;
  /** Points across the trace. */
  const N = 300;

  let width = $state(800);
  let plan = $derived(PLANS[band]);

  // Ages spots off the strip without waiting for a new one.
  let now = $state(Date.now());
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(timer);
  });

  let worked = $derived(new Set(qsos.flatMap((q) => (q.dxcc != null ? [q.dxcc] : []))));
  let workedBand = $derived(new Set(qsos.flatMap((q) => (q.dxcc != null ? [`${q.dxcc}|${q.band}`] : []))));

  type Kind = "new" | "band" | "worked";
  function kindOf(s: Spot): Kind {
    if (s.dxcc == null) return "worked";
    if (!worked.has(s.dxcc)) return "new";
    return workedBand.has(`${s.dxcc}|${s.band}`) ? "worked" : "band";
  }

  /** This band's spots in the last half hour, the latest of each call, low to high. */
  let onBand = $derived.by(() => {
    if (!plan) return [];
    const latest = new Map<string, Spot>();
    for (const s of spots) {
      if (s.band !== band || now - new Date(s.time).getTime() > SHOW_MS) continue;
      if (s.freq_khz < plan.lo || s.freq_khz > plan.hi) continue;
      latest.set(s.call, s);
    }
    return [...latest.values()].sort((a, b) => a.freq_khz - b.freq_khz).map((s) => ({ s, kind: kindOf(s) }));
  });

  const frac = (khz: number) => (khz - plan.lo) / (plan.hi - plan.lo);

  /** A gentle noise floor with a peak at each spot, wider for phone than CW. */
  let trace = $derived.by(() => {
    if (!plan) return { line: "", fill: "", ys: [] as number[] };
    let seed = Math.round(plan.lo) + 17;
    const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
    const ys: number[] = [];
    for (let i = 0; i <= N; i++) {
      const f = i / N;
      let level = 8 + rnd() * 7 + Math.sin(i / 7) * 1.5;
      for (const { s, kind } of onBand) {
        const w = (s.freq_khz < plan.cw ? 0.0025 : s.freq_khz < plan.dig ? 0.004 : 0.009) * (450 / (plan.hi - plan.lo)) ** 0.3;
        const h = kind === "worked" ? 26 : 44;
        level += h * Math.exp(-((f - frac(s.freq_khz)) ** 2) / (2 * w * w));
      }
      ys.push(60 - Math.min(level, 56));
    }
    const pts = ys.map((y, i) => `${((i / N) * 1000).toFixed(1)},${y.toFixed(1)}`);
    return { line: `M${pts.join("L")}`, fill: `M0,60L${pts.join("L")}L1000,60Z`, ys };
  });

  /** Labels in two rows, so close spots don't overlap. */
  let marks = $derived.by(() => {
    const ends = [-1e9, -1e9];
    return onBand.map(({ s, kind }) => {
      const x = frac(s.freq_khz) * width;
      let row = ends.findIndex((e) => x - e > s.call.length * 7.5 + 10);
      if (row < 0) row = ends[0] <= ends[1] ? 0 : 1;
      ends[row] = x;
      const y = trace.ys[Math.round(frac(s.freq_khz) * N)] ?? 60;
      return { s, kind, x, row, y };
    });
  });

  let ticks = $derived.by(() => {
    if (!plan) return [];
    const out: { f: number; label: string }[] = [];
    for (let f = Math.ceil(plan.lo / plan.step) * plan.step; f < plan.hi; f += plan.step) {
      if (f > plan.lo) out.push({ f, label: plan.lo >= 28000 ? (f / 1000).toFixed(1) : String(f) });
    }
    return out;
  });

  let segments = $derived.by(() => {
    if (!plan) return [];
    const span = plan.hi - plan.lo;
    return [
      { from: plan.lo, to: plan.cw, label: "CW", cls: "cw" },
      { from: plan.cw, to: plan.dig, label: "DIGITAL", cls: "dig" },
      { from: plan.dig, to: plan.hi, label: "PHONE", cls: "ph" },
    ]
      .filter((g) => g.to > g.from)
      .map((g) => ({ ...g, w: ((g.to - g.from) / span) * 100, show: (g.to - g.from) / span > 0.08 }));
  });

  let needed = $derived(onBand.filter((m) => m.kind !== "worked").length);

  function describe(s: Spot, kind: Kind): string {
    const need = kind === "new" ? "new country" : kind === "band" ? `new on ${band}` : "worked";
    const parts = [s.call, s.country ?? "", `${s.freq_khz.toFixed(1)} kHz`, need];
    if (s.dxpedition) parts.push(`DXpedition to ${s.dxpedition.entity}`);
    if (s.comment) parts.push(s.comment);
    parts.push(`spotted by ${s.spotter} at ${hhmm(s.time)}`);
    return parts.filter(Boolean).join(" · ");
  }
</script>

{#if plan}
  <div class="strip" bind:clientWidth={width} aria-label="{band} spectrum: cluster spots">
    <div class="plan" aria-hidden="true">
      {#each segments as g (g.cls)}
        <span class={g.cls} style:width="{g.w}%">{g.show ? g.label : ""}</span>
      {/each}
    </div>
    <div class="labels">
      {#each marks as m (m.s.call)}
        <button
          class="chip {m.kind}"
          class:dxp={!!m.s.dxpedition}
          style:left="{m.x}px"
          style:top="{m.row * 17}px"
          title="{describe(m.s, m.kind)}. Click to tune and fill the call."
          onclick={() => onspot(m.s)}
        >
          {m.s.call}{#if m.s.dxpedition}<i>DXP</i>{/if}
        </button>
      {/each}
    </div>
    <div class="scope">
      <svg viewBox="0 0 1000 60" preserveAspectRatio="none" aria-hidden="true">
        <defs>
          <linearGradient id="spectrum-fill" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stop-color="var(--accent)" stop-opacity="0.35" />
            <stop offset="1" stop-color="var(--accent)" stop-opacity="0" />
          </linearGradient>
        </defs>
        {#each ticks as t (t.f)}
          <line x1={frac(t.f) * 1000} x2={frac(t.f) * 1000} y1="0" y2="60" class="grid" vector-effect="non-scaling-stroke" />
        {/each}
        <path d={trace.fill} fill="url(#spectrum-fill)" />
        <path d={trace.line} class="line" vector-effect="non-scaling-stroke" />
      </svg>
      {#each marks as m (m.s.call)}
        <span class="lead {m.kind}" style:left="{m.x}px" style:height="{(m.y / 60) * 100}%"></span>
        <span class="dot {m.kind}" style:left="{m.x}px" style:top="{(m.y / 60) * 100}%">
          {#if m.s.dxpedition}<span class="ring"></span>{/if}
        </span>
      {/each}
      {#if freqKhz != null && freqKhz >= plan.lo && freqKhz <= plan.hi}
        <span class="vfo" style:left="{frac(freqKhz) * 100}%" title="The radio: {freqKhz.toFixed(2)} kHz"></span>
      {/if}
    </div>
    <div class="scale" aria-hidden="true">
      {#each ticks as t (t.f)}
        <span style:left="{frac(t.f) * 100}%">{t.label}</span>
      {/each}
      <span class="summary">
        {onBand.length ? `${onBand.length} spots · ${needed} needed` : `No spots on ${band} in the last 30 minutes`}
      </span>
    </div>
  </div>
{/if}

<style>
  .strip {
    position: relative;
    display: flex;
    flex-direction: column;
    background: var(--readout-bg);
    border: 1px solid var(--readout-border);
    border-radius: var(--radius);
    box-shadow: inset 0 2px 6px rgb(0 0 0 / 0.6);
    overflow: hidden;
    user-select: none;
  }
  .plan {
    display: flex;
    height: 11px;
    font-size: 0.55rem;
    font-weight: 700;
    letter-spacing: 0.08em;
    line-height: 11px;
    text-align: center;
  }
  .plan span {
    border-right: 1px solid var(--readout-bg);
    overflow: hidden;
  }
  .plan .cw {
    background: rgb(95 211 138 / 0.16);
    color: #5fd38a;
  }
  .plan .dig {
    background: rgb(120 170 255 / 0.16);
    color: #8fb4ff;
  }
  .plan .ph {
    background: rgb(255 166 48 / 0.13);
    color: #ffa630;
  }
  .labels {
    position: relative;
    height: 36px;
    margin-top: 3px;
  }
  .chip {
    all: unset;
    position: absolute;
    transform: translateX(-50%);
    padding: 0 4px;
    border: 1px solid #2d3137;
    border-radius: 3px;
    background: #16181b;
    font-family: ui-monospace, "Cascadia Mono", Menlo, Consolas, monospace;
    font-size: 0.68rem;
    font-weight: 700;
    line-height: 14px;
    white-space: nowrap;
    color: #8f877b;
    cursor: pointer;
  }
  .chip:hover,
  .chip:focus-visible {
    border-color: #ffa630;
    color: #ffd08a;
  }
  .chip.new {
    color: #ffa630;
    border-color: #ffa630;
    text-shadow: 0 0 6px rgb(255 166 48 / 0.8);
  }
  .chip.band {
    color: #f0d85a;
    border-color: #f0d85a;
    text-shadow: 0 0 6px rgb(240 216 90 / 0.7);
  }
  .chip i {
    margin-left: 3px;
    padding: 0 2px;
    border-radius: 2px;
    background: #ffa630;
    color: #16181b;
    font-size: 0.55rem;
    font-style: normal;
    text-shadow: none;
  }
  .scope {
    position: relative;
    height: 60px;
  }
  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .grid {
    stroke: rgb(255 166 48 / 0.08);
    stroke-width: 1;
  }
  .line {
    fill: none;
    stroke: #ffb347;
    stroke-width: 1.2;
    filter: drop-shadow(0 0 3px rgb(255 166 48 / 0.8));
  }
  .lead {
    position: absolute;
    top: -4px;
    border-left: 1px dashed #3a3a36;
  }
  .lead.new {
    border-color: rgb(255 166 48 / 0.5);
  }
  .lead.band {
    border-color: rgb(240 216 90 / 0.45);
  }
  .dot {
    position: absolute;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    transform: translate(-50%, -50%);
    background: #6f685e;
  }
  .dot.new {
    width: 8px;
    height: 8px;
    background: #ffa630;
    box-shadow: 0 0 6px #ffa630, 0 0 14px #ffa630;
  }
  .dot.band {
    width: 8px;
    height: 8px;
    background: #f0d85a;
    box-shadow: 0 0 6px #f0d85a, 0 0 14px #f0d85a;
  }
  .ring {
    position: absolute;
    left: 50%;
    top: 50%;
    width: 10px;
    height: 10px;
    border: 1.5px solid #ffa630;
    border-radius: 50%;
    animation: ring 1.6s ease-out infinite;
  }
  @keyframes ring {
    from {
      transform: translate(-50%, -50%) scale(1);
      opacity: 0.9;
    }
    to {
      transform: translate(-50%, -50%) scale(2.6);
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .ring {
      animation: none;
    }
  }
  .vfo {
    position: absolute;
    top: 0;
    bottom: 0;
    border-left: 1.5px solid #ff5c4d;
    box-shadow: 0 0 6px rgb(255 92 77 / 0.8);
  }
  .scale {
    position: relative;
    height: 14px;
    font-family: ui-monospace, "Cascadia Mono", Menlo, Consolas, monospace;
    font-size: 0.6rem;
    color: var(--readout-dim);
  }
  .scale span {
    position: absolute;
    top: 1px;
    transform: translateX(-50%);
  }
  .scale .summary {
    left: auto;
    right: 6px;
    transform: none;
    font-family: system-ui, sans-serif;
    color: #8a6a3e;
    background: var(--readout-bg);
    padding-left: 6px;
  }
</style>
