<script lang="ts">
  import { untrack } from "svelte";
  import type { Place } from "$lib/api";
  import { compass } from "$lib/geo";
  import { locatorToLatLon } from "$lib/contestinfo";
  import { aimedAt, degText, headingsTo, rotator, rotatorPrefs, stopRotator, turnAround, turnTo } from "$lib/rotator.svelte";
  import { sunPosition } from "$lib/sun";

  let {
    call = "",
    locator = null,
    place = null,
    onopen,
  }: {
    /** The callsign on the entry line. */
    call?: string;
    /** Its grid square, if known. */
    locator?: string | null;
    /** Its country's middle, from the check. */
    place?: Place | null;
    /** Open the rotator settings. */
    onopen?: () => void;
  } = $props();

  let status = $derived(rotator.status);
  /** The needle's angle, kept continuous: turned by the CSS, 350° to 10° would swing back through the whole dial,
   * so each new heading is reached by the short way (a turn across north is 20°, not 340°). */
  let needle = $state<number | null>(null);
  $effect(() => {
    const az = status.azimuth;
    untrack(() => {
      if (az == null) needle = null;
      else if (needle == null) needle = az;
      else needle += ((((az - needle) % 360) + 540) % 360) - 180;
    });
  });
  let there = $derived((locator ? locatorToLatLon(locator) : null) ?? place);
  let to = $derived(call.trim() ? headingsTo(there) : null);
  let noHome = $derived(!locatorToLatLon(rotator.home));
  /** Which way round it was last sent to this call, to light up SP or LP. */
  let aimed = $derived(call.trim() ? aimedAt(call) : null);
  let C_ = $derived(call.trim().toUpperCase());

  let typed = $state("");

  // The sun, from the station's grid square: where it is now, refreshed twice a minute.
  let clock = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (clock = Date.now()), 30_000);
    return () => clearInterval(t);
  });
  let homeAt = $derived(locatorToLatLon(rotator.home));
  let sun = $derived(homeAt ? sunPosition(homeAt.lat, homeAt.lon, new Date(clock)) : null);
  let sunUp = $derived(!!sun && sun.elevation > 0);

  /** The antenna's lobe as a wedge pointing north, turned with the needle. */
  let lobe = $derived.by(() => {
    const width = rotatorPrefs.beamwidth;
    if (!(width > 0)) return "";
    const half = Math.min(width, 359) / 2;
    const a = at(-half, 50);
    const b = at(half, 50);
    return `M${C},${C} L${a.x},${a.y} A50,50 0 ${width > 180 ? 1 : 0} 1 ${b.x},${b.y} Z`;
  });

  const spin = (way: "cw" | "ccw") => (rotatorPrefs.spin = rotatorPrefs.spin === way ? "auto" : way);
  let roundTitle = $derived(
    rotatorPrefs.spin === "cw"
      ? "Turn round, 180° clockwise (↻ is on)"
      : rotatorPrefs.spin === "ccw"
        ? "Turn round, 180° anticlockwise (↺ is on)"
        : "Turn round, 180° from where it's pointing, whichever way its numbers lead (↻ or ↺ to choose the way)",
  );

  function typedTurn(e: SubmitEvent) {
    e.preventDefault();
    const az = Number(typed.trim().replace(/°$/, ""));
    if (typed.trim() && Number.isFinite(az)) {
      turnTo(az);
      typed = "";
    }
  }

  /** A click on the rose: turn to that heading. */
  function roseClick(e: MouseEvent) {
    const svg = e.currentTarget as SVGSVGElement;
    const r = svg.getBoundingClientRect();
    const x = e.clientX - (r.left + r.width / 2);
    const y = e.clientY - (r.top + r.height / 2);
    if (Math.hypot(x, y) < r.width * 0.08) return;
    const az = ((Math.atan2(x, -y) * 180) / Math.PI + 360) % 360;
    turnTo(Math.round(az));
  }

  const C = 60;
  /** A point `len` from the middle, on heading `az`. */
  const at = (az: number, len: number) => {
    const a = (az * Math.PI) / 180;
    return { x: C + Math.sin(a) * len, y: C - Math.cos(a) * len };
  };
</script>

<section>
  <div class="head">
    <h3>Rotator</h3>
    {#if onopen}<button class="link" onclick={onopen} title="Rotator settings">⚙</button>{/if}
  </div>
  <div class="body">
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
    <svg viewBox="0 0 120 120" class="rose" onclick={roseClick} role="img" aria-label="Click to turn the antenna to that heading">
      <title>Click to turn to that heading</title>
      <circle cx={C} cy={C} r="54" class="ring" />
      {#each Array.from({ length: 36 }, (_, i) => i * 10) as d (d)}
        {@const a = at(d, 54)}
        {@const b = at(d, d % 90 === 0 ? 46 : d % 30 === 0 ? 49 : 51)}
        <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} class="tick" />
      {/each}
      {#each [["N", 0], ["E", 90], ["S", 180], ["W", 270]] as [n, d] (n)}
        {@const p = at(+d, 38)}
        <text x={p.x} y={p.y} class="cardinal">{n}</text>
      {/each}
      {#if to}
        {@const sp = at(to.short, 54)}
        {@const lp = at(to.long, 54)}
        <circle cx={sp.x} cy={sp.y} r="3.5" class="sp"><title>{call} short path {degText(to.short)}</title></circle>
        <circle cx={lp.x} cy={lp.y} r="3" class="lp"><title>{call} long path {degText(to.long)}</title></circle>
      {/if}
      {#if status.target != null}
        {@const t = at(status.target, 52)}
        <line x1={C} y1={C} x2={t.x} y2={t.y} class="target" />
      {/if}
      {#if sunUp && sun}
        {@const p = at(sun.azimuth, 47)}
        <g class="sun">
          <circle cx={p.x} cy={p.y} r="3.8" />
          <title>Sun {degText(sun.azimuth)}, {Math.round(sun.elevation)}° up</title>
        </g>
      {/if}
      {#if status.azimuth != null && lobe}
        <g class="needle lobe" style:transform="rotate({needle ?? status.azimuth}deg)"><path d={lobe} /></g>
      {/if}
      {#if status.azimuth != null}
        <g class="needle" style:transform="rotate({needle ?? status.azimuth}deg)">
          <polygon points="{C},{C - 50} {C - 4},{C} {C + 4},{C}" />
          <polygon points="{C},{C + 12} {C - 4},{C} {C + 4},{C}" class="tail" />
        </g>
      {/if}
      <circle cx={C} cy={C} r="3" class="hub" />
    </svg>
    <div class="side">
      <div class="readout" class:dim={status.azimuth == null}>
        <!-- Not told where it points (PstRotator not answering): the heading last sent, marked so. -->
        {status.azimuth != null ? degText(status.azimuth) : status.target != null ? degText(status.target) : "---°"}
        {#if status.azimuth != null}<small>{compass(status.azimuth)}</small>{:else if status.target != null}<small
            title="Where it was last sent: the rotator isn't saying where it points">sent</small
          >{/if}
      </div>
      {#if status.target != null}
        <p class="muted">→ {degText(status.target)} {compass(status.target)}</p>
      {/if}
      {#if call.trim()}
        <div class="buttons">
          <button
            class:aimed={aimed === false}
            disabled={!to}
            onclick={() => to && turnTo(to.short, `${C_} short path`, { call: C_, long: false })}
            title="Turn to {C_}, short path (Alt+J, as in N1MM+; or Alt+T, which again switches to the long path)"
          >
            SP {to ? degText(to.short) : ""}
          </button>
          <button
            class:aimed={aimed === true}
            disabled={!to}
            onclick={() => to && turnTo(to.long, `${C_} long path`, { call: C_, long: true })}
            title="Turn to {C_}, long path (Alt+L, as in N1MM+; or Shift+Alt+T)"
          >
            LP {to ? degText(to.long) : ""}
          </button>
        </div>
      {/if}
      <form class="turn" onsubmit={typedTurn}>
        <div class="line">
          <input bind:value={typed} placeholder="Heading" inputmode="numeric" aria-label="Heading to turn to" />
          <button class="stop" type="button" onclick={stopRotator} title="Stop turning (Ctrl+Alt+J)">Stop</button>
        </div>
        <div class="seg" role="group" aria-label="Turn round">
          <button type="button" class:on={rotatorPrefs.spin === "ccw"} aria-pressed={rotatorPrefs.spin === "ccw"} onclick={() => spin("ccw")} title="180° turns anticlockwise (click again to let it go either way)">↺</button>
          <button
            type="button"
            class="round"
            onclick={turnAround}
            disabled={status.azimuth == null && status.target == null}
            title={roundTitle}>180°</button
          >
          <button type="button" class:on={rotatorPrefs.spin === "cw"} aria-pressed={rotatorPrefs.spin === "cw"} onclick={() => spin("cw")} title="180° turns clockwise (click again to let it go either way)">↻</button>
        </div>
      </form>
    </div>
  </div>
  {#if rotatorPrefs.presets.length || sunUp}
    <div class="chips">
      {#each rotatorPrefs.presets as p, i (i)}
        <button type="button" onclick={() => turnTo(p.az, p.label)} title="Turn to {p.label}, {degText(p.az)}">{p.label}</button>
      {/each}
      {#if sunUp && sun}
        <button type="button" class="sunbtn" onclick={() => turnTo(Math.round(sun.azimuth), "the sun")} title="Turn to the sun: {degText(sun.azimuth)}, {Math.round(sun.elevation)}° up">☀ {degText(sun.azimuth)}</button>
      {/if}
    </div>
  {/if}
  {#if noHome}
    <p class="bad small">Set your grid square in the log setup to turn to stations.</p>
  {:else if status.error}
    <p class="bad small">{status.error}</p>
  {:else if rotator.message}
    <p class="small" class:bad={rotator.error}>{rotator.message}</p>
  {/if}
</section>

<style>
  section {
    background: var(--panel);
    border: 1px solid var(--border);
    border-top: 2px solid color-mix(in srgb, var(--accent) 55%, var(--border));
    border-radius: var(--radius);
    box-shadow: var(--bevel);
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  h3 {
    margin: 0;
    font-size: 0.8rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--label);
    flex: 1;
  }
  .link {
    background: none;
    border: none;
    padding: 0 4px;
    color: var(--muted);
    cursor: pointer;
  }
  .body {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .rose {
    width: 120px;
    height: 120px;
    flex: none;
    cursor: crosshair;
  }
  .ring {
    fill: var(--readout-bg, var(--bg));
    stroke: var(--border);
  }
  .tick {
    stroke: var(--muted);
    stroke-width: 0.8;
  }
  .cardinal {
    fill: var(--label);
    font-size: 9px;
    font-weight: 600;
    text-anchor: middle;
    dominant-baseline: central;
  }
  .sp {
    fill: var(--ok);
  }
  .lp {
    fill: none;
    stroke: var(--ok);
    stroke-width: 1.2;
  }
  .target {
    stroke: var(--accent);
    stroke-width: 1.5;
    stroke-dasharray: 3 2;
  }
  .needle {
    transform-origin: 60px 60px;
    transition: transform 0.8s ease-out;
  }
  .needle polygon {
    fill: var(--accent);
  }
  .needle .tail {
    fill: var(--muted);
  }
  .lobe path {
    fill: var(--accent);
    fill-opacity: 0.18;
    stroke: var(--accent);
    stroke-opacity: 0.5;
    stroke-width: 0.6;
  }
  .sun circle {
    fill: #f2b705;
    stroke: rgb(255 255 255 / 0.55);
    stroke-width: 0.8;
  }
  .hub {
    fill: var(--fg);
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    flex: 1;
  }
  .readout {
    font-family: var(--mono, monospace);
    font-size: 1.8rem;
    font-weight: 600;
    line-height: 1;
  }
  .readout small {
    font-size: 0.8rem;
    color: var(--muted);
    margin-left: 4px;
  }
  .readout.dim {
    color: var(--muted);
  }
  /* SP and LP: two buttons of one width. */
  .buttons {
    display: flex;
    gap: 6px;
  }
  .buttons > button {
    flex: 1 1 0;
    min-width: 0;
    padding-inline: 4px;
    white-space: nowrap;
  }
  .buttons button.aimed {
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }
  /* The typed heading, with Stop beside it, and the turn-round buttons joined under them. */
  .turn {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .line {
    display: flex;
    gap: 6px;
  }
  .line input {
    flex: 1 1 0;
    width: auto;
    min-width: 0;
  }
  .line .stop {
    flex: none;
  }
  .seg {
    display: flex;
  }
  .seg button {
    flex: 1 1 0;
    min-width: 0;
    padding-inline: 4px;
    border-radius: 0;
  }
  .seg button + button {
    margin-left: -1px;
  }
  .seg button:first-child {
    border-top-left-radius: var(--radius);
    border-bottom-left-radius: var(--radius);
  }
  .seg button:last-child {
    border-top-right-radius: var(--radius);
    border-bottom-right-radius: var(--radius);
  }
  .seg .round {
    flex: 2 1 0;
  }
  .seg button.on {
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
    position: relative;
  }
  /* Presets and the sun: a row of their own, the width of the tile. */
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }
  .chips button {
    padding-inline: 8px;
  }
  .chips button.sunbtn {
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }
  p {
    margin: 0;
  }
  .muted {
    color: var(--muted);
    font-size: 0.85rem;
  }
  .small {
    font-size: 0.8rem;
  }
  .bad {
    color: var(--bad);
  }
</style>
