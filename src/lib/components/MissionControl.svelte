<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import MapPanel from "./MapPanel.svelte";
  import { type HeardReport, type HeardStatus, type LogView, type Spot } from "$lib/api";
  import { rates } from "$lib/contestinfo";
  import { logIndex } from "$lib/logindex";

  let {
    view,
    spots,
    heard,
    heardStatus,
    ownSpots,
    onspot,
  }: {
    view: LogView;
    spots: Spot[];
    heard: HeardReport[];
    heardStatus: HeardStatus | null;
    ownSpots: Spot[];
    onspot: (s: Spot) => void;
  } = $props();

  const HOUR = 3_600_000;
  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });

  let general = $derived(view.contest.general);
  let start = $derived(new Date(view.setup.start).getTime());
  let minutes = $derived(view.contest.duration_minutes);
  let end = $derived(start + minutes * 60_000);
  let timed = $derived(!general && minutes > 0);

  /** The contacts that count here: a contest's, or a general log's today (UTC). */
  let todayStart = $derived(Date.UTC(new Date(now).getUTCFullYear(), new Date(now).getUTCMonth(), new Date(now).getUTCDate()));
  let rows = $derived(view.qsos.filter((q) => !q.qtc && (general ? Date.parse(q.time) >= todayStart : true)));
  let times = $derived(rows.map((q) => Date.parse(q.time)).sort((a, b) => a - b));
  let r = $derived(rates(times, now));
  /** The best 60 minutes so far (a sliding hour). */
  let best = $derived.by(() => {
    let b = 0;
    let j = 0;
    for (let i = 0; i < times.length; i++) {
      while (times[i] - times[j] >= HOUR) j++;
      b = Math.max(b, i - j + 1);
    }
    return b;
  });
  /** Countries worked today, and how many of them for the first time ever. */
  let today = $derived.by(() => {
    const before = logIndex(view.qsos.filter((q) => Date.parse(q.time) < todayStart)).dxcc;
    const worked = new Set<number>();
    for (const q of rows) if (q.dxcc != null) worked.add(q.dxcc);
    return { countries: worked.size, fresh: [...worked].filter((d) => !before.has(d)).length };
  });

  /** The gauge: the 10-minute rate, against a scale that grows with your best. */
  let gaugeMax = $derived(Math.max(60, Math.ceil((Math.max(best, r.last10) * 1.2) / 30) * 30));
  let needle = $derived(-90 + Math.min(1, r.last10 / gaugeMax) * 180);

  /** Contacts on each band in the last hour. */
  let bandHour = $derived.by(() => {
    const m = new Map<string, number>();
    for (const q of rows) if (now - Date.parse(q.time) < HOUR) m.set(q.band, (m.get(q.band) ?? 0) + 1);
    return view.contest.bands.filter((b) => m.has(b)).map((b) => [b, m.get(b)!] as const);
  });
  let bandMax = $derived(Math.max(1, ...bandHour.map(([, n]) => n)));

  let recent = $derived(view.qsos.filter((q) => !q.qtc).slice(-9).reverse());

  const hhmmss = (t: number) => new Date(t).toISOString().slice(11, 19);
  const span = (ms: number) => {
    const m = Math.max(0, Math.round(ms / 60_000));
    return `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, "0")}m`;
  };

  let full = $state(false);
  async function toggleFull() {
    const w = getCurrentWindow();
    full = !(await w.isFullscreen());
    await w.setFullscreen(full);
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape" && full) {
      e.preventDefault();
      void toggleFull();
    } else if (e.key === "F11") {
      e.preventDefault();
      void toggleFull();
    }
  }
</script>

<svelte:window {onkeydown} />

<div class="mc">
  <header>
    <div class="who">
      <span class="call">{view.setup.station.callsign}</span>
      <span class="log">{view.name}</span>
    </div>
    <div class="clock">
      <span class="utc">{hhmmss(now)}<small>UTC</small></span>
      <span class="local">{new Date(now).toLocaleTimeString("en-AU", { hour: "2-digit", minute: "2-digit" })} local</span>
    </div>
    <div class="period">
      {#if timed}
        {#if now < start}
          <span>Starts in <b>{span(start - now)}</b></span>
        {:else if now < end}
          <span>On for <b>{span(now - start)}</b> · <b>{span(end - now)}</b> to go</span>
          <i class="bar"><i style:width="{((now - start) / (end - start)) * 100}%"></i></i>
        {:else}
          <span>Finished</span>
        {/if}
      {:else}
        <span>Today, UTC</span>
      {/if}
    </div>
    <button class="fs" onclick={toggleFull} title="Full screen (F11); Esc leaves it">{full ? "Leave full screen" : "⛶ Full screen"}</button>
  </header>

  <section class="map">
    <MapPanel {spots} qsos={view.qsos} {general} locator={view.setup.station.locator} fill call={view.setup.station.callsign} {ownSpots} {heard} {heardStatus} place={null} {onspot} />
  </section>

  <aside>
    <div class="tile score">
      {#if general}
        <span class="big">{rows.length.toLocaleString()}</span>
        <span class="lbl">contacts today</span>
        <span class="sub"><b>{today.countries}</b> countries{today.fresh ? ` · ${today.fresh} new ever` : ""}</span>
      {:else}
        <span class="big">{view.score.total.toLocaleString()}</span>
        <span class="lbl">score</span>
        <span class="sub"><b>{rows.length.toLocaleString()}</b> contacts</span>
      {/if}
    </div>

    <div class="tile gauge">
      <svg viewBox="0 0 220 130" aria-label="Rate: {r.last10} an hour over the last 10 minutes">
        <path d="M20,115 A90,90 0 0 1 200,115" class="track" />
        <path d="M20,115 A90,90 0 0 1 200,115" class="fill" style:stroke-dasharray="{(r.last10 / gaugeMax) * 283} 283" />
        {#each [0, 0.25, 0.5, 0.75, 1] as f (f)}
          {@const a = Math.PI * (1 - f)}
          <text x={110 + Math.cos(a) * 104} y={118 - Math.sin(a) * 104} class="tick">{Math.round(gaugeMax * f)}</text>
        {/each}
        <g class="needle" style:transform="rotate({needle}deg)">
          <line x1="110" y1="115" x2="110" y2="38" />
          <circle cx="110" cy="115" r="7" />
        </g>
      </svg>
      <div class="rate"><b>{r.last10}</b> an hour <span>(last 10 min)</span></div>
      <div class="pair">
        <span><b>{r.last60}</b> last hour</span>
        <span><b>{best}</b> best hour</span>
      </div>
    </div>

    <div class="tile bands">
      <h3>Last hour, by band</h3>
      {#each bandHour as [b, n] (b)}
        <div class="brow"><span>{b}</span><i style:width="{(n / bandMax) * 100}%"></i><b>{n}</b></div>
      {:else}
        <p class="quiet">No contacts in the last hour.</p>
      {/each}
    </div>

    <div class="tile recent">
      <h3>Latest</h3>
      {#each recent as q (q.id)}
        <div class="qrow">
          <span class="t">{q.time.slice(11, 16)}</span>
          <b>{q.call}</b>
          <span class="m">{q.band} {q.mode}</span>
          <span class="c">{q.country ?? ""}</span>
        </div>
      {/each}
    </div>
  </aside>
</div>

<style>
  .mc {
    position: fixed;
    inset: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 380px;
    grid-template-rows: auto minmax(0, 1fr);
    gap: 12px;
    padding: 12px;
    background: radial-gradient(ellipse at 30% 0%, color-mix(in srgb, var(--accent) 10%, var(--bg)), var(--bg) 60%);
    color: var(--fg);
  }
  header {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 24px;
    padding: 8px 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--panel);
  }
  .who {
    display: flex;
    flex-direction: column;
  }
  .call {
    font: 800 1.9rem ui-monospace, Consolas, monospace;
    color: var(--accent);
    letter-spacing: 0.04em;
  }
  .log {
    color: var(--muted);
    font-size: 0.85rem;
  }
  .clock {
    display: flex;
    flex-direction: column;
    align-items: center;
    margin-left: auto;
  }
  .utc {
    font: 700 2.4rem ui-monospace, Consolas, monospace;
    color: var(--readout-fg);
    text-shadow: var(--glow);
  }
  .utc small {
    font-size: 0.9rem;
    margin-left: 6px;
    color: var(--muted);
  }
  .local {
    color: var(--muted);
    font-size: 0.85rem;
  }
  .period {
    margin-left: auto;
    min-width: 260px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 1rem;
  }
  .period b {
    color: var(--accent);
  }
  .period .bar {
    display: block;
    height: 6px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    overflow: hidden;
  }
  .period .bar i {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .fs {
    margin-left: 12px;
  }
  .map {
    min-height: 0;
    display: flex;
  }
  .map :global(section) {
    flex: 1;
  }
  aside {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    overflow: hidden;
  }
  .tile {
    padding: 12px 16px;
    border: 1px solid var(--border);
    border-top: 2px solid color-mix(in srgb, var(--accent) 55%, var(--border));
    border-radius: var(--radius);
    background: var(--panel);
  }
  .tile h3 {
    margin: 0 0 8px;
    font-size: 0.75rem;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--label);
  }
  .score {
    display: flex;
    flex-direction: column;
    align-items: center;
  }
  .big {
    font: 900 3.6rem ui-monospace, Consolas, monospace;
    line-height: 1;
    color: var(--readout-fg);
    text-shadow: var(--glow);
  }
  .lbl {
    text-transform: uppercase;
    letter-spacing: 0.1em;
    font-size: 0.8rem;
    color: var(--muted);
  }
  .sub {
    margin-top: 6px;
    font-size: 0.95rem;
  }
  .sub b {
    color: var(--accent);
  }
  .gauge svg {
    display: block;
    width: 100%;
    max-width: 300px;
    margin: 0 auto;
  }
  .track,
  .fill {
    fill: none;
    stroke-width: 14;
    stroke-linecap: round;
  }
  .track {
    stroke: color-mix(in srgb, var(--accent) 15%, transparent);
  }
  .fill {
    stroke: var(--accent);
    filter: drop-shadow(0 0 6px color-mix(in srgb, var(--accent) 70%, transparent));
    transition: stroke-dasharray 0.8s ease-out;
  }
  .tick {
    fill: var(--muted);
    font-size: 10px;
    text-anchor: middle;
  }
  .needle {
    transform-origin: 110px 115px;
    transition: transform 1.2s cubic-bezier(0.2, 1.3, 0.4, 1);
  }
  .needle line {
    stroke: var(--fg);
    stroke-width: 3;
    stroke-linecap: round;
  }
  .needle circle {
    fill: var(--fg);
  }
  .rate {
    text-align: center;
    font-size: 1rem;
  }
  .rate b {
    font-size: 1.8rem;
    color: var(--accent);
  }
  .rate span {
    color: var(--muted);
    font-size: 0.8rem;
  }
  .pair {
    display: flex;
    justify-content: space-around;
    margin-top: 6px;
    color: var(--muted);
  }
  .pair b {
    color: var(--fg);
    font-size: 1.2rem;
  }
  .brow {
    display: grid;
    grid-template-columns: 3.4rem 1fr 2.4rem;
    align-items: center;
    gap: 8px;
    margin: 4px 0;
    font-size: 0.9rem;
  }
  .brow i {
    display: block;
    height: 12px;
    border-radius: 6px;
    background: var(--accent);
    transition: width 0.6s ease-out;
  }
  .brow b {
    text-align: right;
  }
  .quiet {
    margin: 0;
    color: var(--muted);
    font-size: 0.85rem;
  }
  .recent {
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .qrow {
    display: grid;
    grid-template-columns: 3rem 6.5rem 4.6rem 1fr;
    gap: 6px;
    padding: 4px 0;
    border-bottom: 1px solid var(--border);
    font-size: 0.9rem;
    animation: slidein 0.5s ease-out;
  }
  .qrow b {
    font-family: ui-monospace, Consolas, monospace;
    color: var(--accent);
  }
  .qrow .t,
  .qrow .m {
    color: var(--muted);
    font-family: ui-monospace, Consolas, monospace;
  }
  .qrow .c {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  @keyframes slidein {
    from {
      transform: translateX(30px);
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .qrow {
      animation: none;
    }
    .needle,
    .fill,
    .brow i {
      transition: none;
    }
  }
</style>
