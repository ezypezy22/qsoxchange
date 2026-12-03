<script lang="ts">
  import Modal from "./Modal.svelte";
  import type { HeardReport } from "$lib/api";

  let {
    heard,
    home,
    call,
    onclose,
  }: {
    heard: HeardReport[];
    /** Your station, from the log's locator. */
    home: { lat: number; lon: number } | null;
    call: string;
    onclose: () => void;
  } = $props();

  const D2R = Math.PI / 180;
  const MAX_KM = 20_000;
  const WINDOWS: [number, string][] = [
    [15, "Last 15 minutes"],
    [60, "Last hour"],
    [360, "Last 6 hours"],
    [0, "All kept"],
  ];
  const POINTS = ["N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW"];

  let windowMin = $state(60);
  let band = $state("");
  let source = $state<"" | "rbn" | "psk">("");

  // Ticks over so "the last 15 minutes" moves on while the window is open.
  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 30_000);
    return () => clearInterval(t);
  });

  /** Heading (degrees, short path) and distance (km) from you to a place. */
  function way(lat: number, lon: number) {
    const p1 = home!.lat * D2R;
    const p2 = lat * D2R;
    const dl = (lon - home!.lon) * D2R;
    const a = Math.sin((p2 - p1) / 2) ** 2 + Math.cos(p1) * Math.cos(p2) * Math.sin(dl / 2) ** 2;
    const km = 2 * 6371 * Math.asin(Math.min(1, Math.sqrt(a)));
    const deg = ((Math.atan2(Math.sin(dl) * Math.cos(p2), Math.cos(p1) * Math.sin(p2) - Math.sin(p1) * Math.cos(p2) * Math.cos(dl)) / D2R) + 360) % 360;
    return { deg, km };
  }

  let bands = $derived([...new Set(heard.map((h) => h.band).filter((b): b is string => !!b))].sort((a, b) => parseFloat(b) - parseFloat(a)));

  /** The reports kept by the filters, each with where it is from you; the latest per station and band. */
  let shown = $derived.by(() => {
    if (!home) return [];
    const cut = windowMin ? now - windowMin * 60_000 : 0;
    const latest = new Map<string, HeardReport>();
    for (const h of heard) {
      const t = Date.parse(h.time);
      if (t < cut || (band && h.band !== band) || (source && h.source !== source)) continue;
      const k = `${h.call}|${h.band}`;
      const was = latest.get(k);
      if (!was || was.time < h.time) latest.set(k, h);
    }
    return [...latest.values()].map((h) => ({ h, ...way(h.lat, h.lon) }));
  });

  /** Signal strength in four steps, for the dots' shade (unknown is the faintest). */
  const level = (snr: number | null) => (snr == null ? 0 : snr >= 20 ? 3 : snr >= 10 ? 2 : snr >= 0 ? 1 : 0);

  /** The busiest directions: reports in each sixteenth of the compass. */
  let sectors = $derived.by(() => {
    const out = POINTS.map((name, i) => ({ name, deg: i * 22.5, n: 0, far: 0 }));
    for (const s of shown) {
      const k = Math.round(s.deg / 22.5) % 16;
      out[k].n++;
      out[k].far = Math.max(out[k].far, s.km);
    }
    return out;
  });
  let busiest = $derived(
    sectors
      .filter((s) => s.n)
      .sort((a, b) => b.n - a.n)
      .slice(0, 3),
  );

  const SIZE = 420;
  const R = SIZE / 2 - 26;
  const C = SIZE / 2;
  const at = (deg: number, km: number): [number, number] => {
    const r = (Math.min(km, MAX_KM) / MAX_KM) * R;
    return [C + r * Math.sin(deg * D2R), C - r * Math.cos(deg * D2R)];
  };

  let hover = $state<(typeof shown)[number] | null>(null);
  const ago = (t: string) => {
    const m = Math.max(0, Math.round((now - Date.parse(t)) / 60_000));
    return m < 1 ? "just now" : m < 60 ? `${m} min ago` : `${Math.floor(m / 60)} h ${m % 60} min ago`;
  };
</script>

<Modal title="Where you're heard" {onclose} wide>
  <div class="filters">
    <select bind:value={windowMin} aria-label="How far back">
      {#each WINDOWS as [m, name] (m)}<option value={m}>{name}</option>{/each}
    </select>
    <select bind:value={band} aria-label="Band">
      <option value="">All bands</option>
      {#each bands as b (b)}<option value={b}>{b}</option>{/each}
    </select>
    <select bind:value={source} aria-label="Source">
      <option value="">RBN and PSK Reporter</option>
      <option value="rbn">Reverse Beacon Network</option>
      <option value="psk">PSK Reporter</option>
    </select>
  </div>

  {#if !home}
    <p class="muted">Set your grid locator in the log's setup to see where you're heard from.</p>
  {:else}
    <div class="layout">
      <div class="viz-root">
        <svg viewBox="0 0 {SIZE} {SIZE}" role="img" aria-label="Stations that heard {call}, by beam heading and distance: {shown.length} reports">
          {#each [5000, 10000, 15000, 20000] as km (km)}
            {@const r = (km / MAX_KM) * R}
            <circle class="ring" cx={C} cy={C} {r} />
            <text class="ringtext" x={C + 3} y={C - r + 11}>{km / 1000}k km</text>
          {/each}
          {#each [0, 45, 90, 135] as d (d)}
            {@const a = at(d, MAX_KM)}
            {@const b = at(d + 180, MAX_KM)}
            <line class="spoke" x1={a[0]} y1={a[1]} x2={b[0]} y2={b[1]} />
          {/each}
          {#each ["N", "E", "S", "W"] as p, i (p)}
            {@const q = at(i * 90, MAX_KM * 1.075)}
            <text class="compass" x={q[0]} y={q[1] + 4} text-anchor="middle">{p}</text>
          {/each}
          {#each shown as s (s.h.call + s.h.band)}
            {@const [x, y] = at(s.deg, s.km)}
            <circle
              class="dot l{level(s.h.snr)}"
              cx={x}
              cy={y}
              r={hover === s ? 6 : 4.5}
              role="presentation"
              onpointerenter={() => (hover = s)}
              onpointerleave={() => (hover = null)}
            />
          {/each}
          <circle class="me" cx={C} cy={C} r="4" />
        </svg>
        {#if hover}
          {@const [x, y] = at(hover.deg, hover.km)}
          <div class="tip" style:left="{(x / SIZE) * 100}%" style:top="{(y / SIZE) * 100}%" class:flip={x > SIZE * 0.6}>
            <b>{hover.h.call}</b>
            <span>{hover.h.band ?? "?"} · {hover.h.mode}{hover.h.snr != null ? ` · ${hover.h.snr} dB` : ""}</span>
            <span>{Math.round(hover.deg)}° · {Math.round(hover.km).toLocaleString()} km</span>
            <span class="muted">{hover.h.source === "rbn" ? "Reverse Beacon Network" : "PSK Reporter"}, {ago(hover.h.time)}</span>
          </div>
        {/if}
      </div>
      <div class="side">
        <p class="big"><b>{shown.length}</b> {shown.length === 1 ? "station" : "stations"} heard {call || "you"}</p>
        {#if busiest.length}
          <h4>Busiest directions</h4>
          <ul>
            {#each busiest as s (s.name)}
              <li><b>{s.name}</b> ({s.deg}°): {s.n}, out to {Math.round(s.far).toLocaleString()} km</li>
            {/each}
          </ul>
        {/if}
        <h4>Signal</h4>
        <div class="legend">
          <span><i class="dot l0"></i>below 0 dB or unknown</span>
          <span><i class="dot l1"></i>0–9 dB</span>
          <span><i class="dot l2"></i>10–19 dB</span>
          <span><i class="dot l3"></i>20 dB or more</span>
        </div>
        <p class="muted small">
          Each dot is a station that heard you (its latest report on each band), placed at its beam heading and distance
          from you: north is up, and the rings are 5,000 km apart. From the Reverse Beacon Network and PSK Reporter, as
          they come in.
        </p>
      </div>
    </div>
  {/if}
</Modal>

<style>
  /* Signal strength: one hue (blue) in four steps; stronger is brighter on the dark theme, darker on the light. */
  .viz-root,
  .legend {
    --l0: #1c5cab;
    --l1: #2a78d6;
    --l2: #5598e7;
    --l3: #9ec5f4;
  }
  :global(:root[data-theme="light"]) .viz-root,
  :global(:root[data-theme="light"]) .legend {
    --l0: #9ec5f4;
    --l1: #5598e7;
    --l2: #2a78d6;
    --l3: #104281;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 10px;
  }
  .layout {
    display: grid;
    grid-template-columns: minmax(0, 420px) 1fr;
    gap: 18px;
    align-items: start;
  }
  .viz-root {
    position: relative;
  }
  svg {
    display: block;
    width: 100%;
    height: auto;
  }
  .ring {
    fill: none;
    stroke: var(--border);
  }
  .spoke {
    stroke: var(--border);
    stroke-dasharray: 2 4;
  }
  .ringtext {
    fill: var(--muted);
    font-size: 10px;
  }
  .compass {
    fill: var(--fg);
    font-size: 12px;
    font-weight: 600;
  }
  .dot {
    stroke: var(--panel);
    stroke-width: 2;
  }
  .dot.l0 {
    fill: var(--l0);
  }
  .dot.l1 {
    fill: var(--l1);
  }
  .dot.l2 {
    fill: var(--l2);
  }
  .dot.l3 {
    fill: var(--l3);
  }
  .me {
    fill: var(--accent);
    stroke: var(--panel);
    stroke-width: 2;
  }
  .side h4 {
    margin: 12px 0 4px;
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--label);
  }
  .big {
    margin: 0;
    font-size: 0.9rem;
  }
  .big b {
    font-size: 1.6rem;
  }
  ul {
    margin: 0;
    padding-left: 1.1em;
    font-size: 0.82rem;
  }
  .legend {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.78rem;
  }
  .legend i {
    display: inline-block;
    width: 9px;
    height: 9px;
    border-radius: 50%;
    margin-right: 6px;
    vertical-align: -1px;
  }
  .legend i.l0 {
    background: var(--l0);
  }
  .legend i.l1 {
    background: var(--l1);
  }
  .legend i.l2 {
    background: var(--l2);
  }
  .legend i.l3 {
    background: var(--l3);
  }
  .small {
    font-size: 0.76rem;
    margin-top: 12px;
  }
  .tip {
    position: absolute;
    transform: translate(10px, -50%);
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
    transform: translate(calc(-100% - 10px), -50%);
  }
</style>
