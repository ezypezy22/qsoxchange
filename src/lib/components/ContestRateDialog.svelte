<script lang="ts">
  import Modal from "./Modal.svelte";
  import type { QsoRow } from "$lib/api";

  let {
    qsos,
    start,
    minutes,
    onclose,
  }: {
    qsos: QsoRow[];
    /** When the contest starts (ms), and how long it runs; 0 minutes when it has no set length. */
    start: number;
    minutes: number;
    onclose: () => void;
  } = $props();

  const MIN = 60_000;
  const HOUR = 60 * MIN;

  /** The contacts' times, in order (a QTC isn't a contact). */
  let times = $derived(
    qsos
      .filter((q) => !q.qtc)
      .map((q) => Date.parse(q.time))
      .sort((a, b) => a - b),
  );
  /** From the start (or the first contact) to the end (or the last contact, or now if it's running). */
  let from = $derived(minutes > 0 ? start : (times[0] ?? start));
  let to = $derived.by(() => {
    const end = minutes > 0 ? start + minutes * MIN : (times.at(-1) ?? from) + 10 * MIN;
    return Math.max(from + HOUR, Math.min(end, Math.max(Date.now(), times.at(-1) ?? 0) + 10 * MIN, end));
  });
  /** 10-minute columns for a short contest, hours for a long one; the operator can switch. */
  let size = $state<10 | 60>(10);
  let chosen = false;
  $effect(() => {
    if (!chosen) size = to - from > 12 * HOUR ? 60 : 10;
  });

  let bins = $derived.by(() => {
    const step = size * MIN;
    const n = Math.max(1, Math.ceil((to - from) / step));
    const out = Array<number>(n).fill(0);
    for (const t of times) {
      const i = Math.floor((t - from) / step);
      if (i >= 0 && i < n) out[i]++;
    }
    return out;
  });

  /** The best 60 minutes anywhere in the contest (a sliding hour), and when. */
  let best = $derived.by(() => {
    let b = { n: 0, at: 0 };
    let j = 0;
    for (let i = 0; i < times.length; i++) {
      while (times[i] - times[j] >= HOUR) j++;
      if (i - j + 1 > b.n) b = { n: i - j + 1, at: times[j] };
    }
    return b.n ? b : null;
  });

  const W = 820;
  const H = 240;
  const PAD = { l: 36, r: 12, t: 30, b: 26 };
  let tallest = $derived(niceMax(Math.max(1, ...bins)));
  function niceMax(n: number) {
    const step = n > 100 ? 25 : n > 40 ? 10 : n > 10 ? 5 : 2;
    return Math.ceil(n / step) * step;
  }
  let ticks = $derived.by(() => {
    const step = tallest > 100 ? 25 : tallest > 40 ? 10 : tallest > 10 ? 5 : 2;
    return Array.from({ length: Math.floor(tallest / step) + 1 }, (_, i) => i * step);
  });
  let bw = $derived((W - PAD.l - PAD.r) / bins.length);
  const xOf = (t: number) => PAD.l + ((t - from) / (to - from)) * (W - PAD.l - PAD.r);
  const yOf = (v: number) => PAD.t + (1 - v / tallest) * (H - PAD.t - PAD.b);

  const hhmm = (t: number) => new Date(t).toISOString().slice(11, 16);
  /** Hour marks along the bottom: every hour, or every few for a long contest. */
  let hourMarks = $derived.by(() => {
    const every = to - from > 24 * HOUR ? 6 : to - from > 8 * HOUR ? 3 : 1;
    const first = Math.ceil(from / HOUR) * HOUR;
    const out: number[] = [];
    for (let t = first; t <= to; t += HOUR) if (Math.round((t - first) / HOUR) % every === 0) out.push(t);
    return out;
  });

  let hover = $state<number | null>(null);
  let svg = $state<SVGSVGElement>();
  function move(e: PointerEvent) {
    if (!svg) return;
    const box = svg.getBoundingClientRect();
    const px = ((e.clientX - box.left) / box.width) * W;
    const i = Math.floor((px - PAD.l) / bw);
    hover = i >= 0 && i < bins.length ? i : null;
  }
  let total = $derived(bins.reduce((a, b) => a + b, 0));
</script>

<Modal title="Contest rate" {onclose} wide>
  <div class="top">
    <div class="stat">
      <b>{best ? best.n : 0}</b>
      <span
        >best 60 minutes{best ? `, ${hhmm(best.at)}–${hhmm(best.at + HOUR)} UTC` : ""}</span
      >
    </div>
    <div class="stat">
      <b>{total.toLocaleString()}</b>
      <span>contacts</span>
    </div>
    <div class="size" role="group" aria-label="Column size">
      <button class:on={size === 10} onclick={() => ((chosen = true), (size = 10))}>10 min</button>
      <button class:on={size === 60} onclick={() => ((chosen = true), (size = 60))}>1 hour</button>
    </div>
  </div>

  <div class="viz-root">
    <svg
      bind:this={svg}
      viewBox="0 0 {W} {H}"
      role="img"
      aria-label="Contacts per {size === 10 ? '10 minutes' : 'hour'} through the contest; best 60 minutes {best?.n ?? 0}"
      onpointermove={move}
      onpointerleave={() => (hover = null)}
    >
      {#each ticks as t (t)}
        <line class="grid" x1={PAD.l} x2={W - PAD.r} y1={yOf(t)} y2={yOf(t)} />
        <text class="tick" x={PAD.l - 6} y={yOf(t) + 3} text-anchor="end">{t}</text>
      {/each}
      {#if best}
        {@const bx0 = xOf(best.at)}
        {@const bx1 = Math.max(bx0 + 2, xOf(best.at + HOUR))}
        <rect class="besthour" x={bx0} y={PAD.t - 6} width={bx1 - bx0} height={H - PAD.b - PAD.t + 6} />
        <path class="bracket" d="M{bx0},{PAD.t - 2}V{PAD.t - 8}H{bx1}V{PAD.t - 2}" />
        <text class="besttext" x={bx1 > W - 140 ? bx1 : bx0} y={PAD.t - 12} text-anchor={bx1 > W - 140 ? "end" : "start"}>Best hour: {best.n}</text>
      {/if}
      {#each bins as n, i (i)}
        {#if n}
          {@const x = PAD.l + i * bw + Math.min(1, bw * 0.15)}
          {@const w = Math.max(1, bw - Math.min(2, bw * 0.3))}
          {@const h = H - PAD.b - yOf(n)}
          <path
            class="bar"
            class:hot={hover === i}
            d="M{x},{H - PAD.b}V{H - PAD.b - h + Math.min(4, w / 2, h)}q0,-{Math.min(4, w / 2, h)} {Math.min(4, w / 2, h)},-{Math.min(4, w / 2, h)}H{x + w - Math.min(4, w / 2, h)}q{Math.min(4, w / 2, h)},0 {Math.min(4, w / 2, h)},{Math.min(4, w / 2, h)}V{H - PAD.b}Z"
          />
        {/if}
      {/each}
      <line class="axis" x1={PAD.l} x2={W - PAD.r} y1={H - PAD.b} y2={H - PAD.b} />
      {#each hourMarks as t (t)}
        <text class="tick" x={xOf(t)} y={H - 8} text-anchor={xOf(t) > W - PAD.r - 24 ? "end" : xOf(t) < PAD.l + 24 ? "start" : "middle"}>{hhmm(t)}</text>
      {/each}
      <rect x={PAD.l} y={PAD.t} width={W - PAD.l - PAD.r} height={H - PAD.t - PAD.b} fill="transparent" />
    </svg>
    {#if hover !== null}
      {@const t0 = from + hover * size * 60_000}
      <div class="tip" style:left="{((PAD.l + (hover + 0.5) * bw) / W) * 100}%" class:flip={hover > bins.length * 0.6}>
        <b>{hhmm(t0)}–{hhmm(t0 + size * 60_000)} UTC</b>
        <span>{bins[hover]} {bins[hover] === 1 ? "contact" : "contacts"}{size === 10 ? ` · ${bins[hover] * 6} an hour` : ""}</span>
      </div>
    {/if}
  </div>
  <p class="muted small">
    Contacts per {size === 10 ? "10 minutes" : "hour"}, UTC{minutes > 0 ? ", over the contest's period" : ""}. The best 60
    minutes is the busiest hour anywhere, not just on the hour.
  </p>
</Modal>

<style>
  .viz-root {
    --bar: #3987e5;
    position: relative;
  }
  :global(:root[data-theme="light"]) .viz-root {
    --bar: #2a78d6;
  }
  .top {
    display: flex;
    align-items: flex-end;
    gap: 24px;
    margin-bottom: 8px;
  }
  .stat {
    display: flex;
    flex-direction: column;
  }
  .stat b {
    font-size: 1.6rem;
    font-variant-numeric: tabular-nums;
    line-height: 1.1;
  }
  .stat span {
    font-size: 0.75rem;
    color: var(--muted);
  }
  .size {
    margin-left: auto;
    display: flex;
    gap: 4px;
  }
  .size button {
    font-size: 0.78rem;
    padding: 2px 10px;
  }
  .size button.on {
    border-color: var(--accent);
    color: var(--accent);
  }
  svg {
    display: block;
    width: 100%;
    height: auto;
  }
  .grid {
    stroke: var(--border);
    stroke-width: 1;
  }
  .axis {
    stroke: var(--muted);
    stroke-width: 1;
  }
  .tick {
    fill: var(--muted);
    font-size: 11px;
  }
  .bar {
    fill: var(--bar);
  }
  .bar.hot {
    fill: var(--fg);
  }
  .besthour {
    fill: color-mix(in srgb, var(--fg) 7%, transparent);
  }
  .bracket {
    fill: none;
    stroke: var(--fg);
    stroke-width: 1.5;
  }
  .besttext {
    fill: var(--fg);
    font-size: 11px;
  }
  .tip {
    position: absolute;
    top: 20px;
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
