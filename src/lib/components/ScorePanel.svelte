<script lang="ts" module>
  /** The general-log panels that can be popped out into windows of their own. */
  export type PanelId = "dxcc" | "bands" | "cluster" | "dxped" | "conditions" | "info" | "chat" | "map";
  export const PANEL_TITLES: Record<PanelId, string> = {
    dxcc: "DXCC countries",
    bands: "By band",
    cluster: "DX cluster",
    dxped: "DXpeditions",
    conditions: "Conditions",
    info: "Contest info",
    chat: "Chat",
    map: "World map",
  };
</script>

<script lang="ts">
  import {
    dateText,
    dateTimeText,
    hhmm,
    isConfirmed,
    modeClass,
    zoneLabel,
    type CheckResult,
    type ChatConfig,
    type ClusterStatus,
    type DateRange,
    type HeardReport,
    type HeardStatus,
    type LogView,
    type Place,
    type QsoRow,
    type Spot,
  } from "$lib/api";
  import ClusterPanel from "./ClusterPanel.svelte";
  import DxpeditionPanel from "./DxpeditionPanel.svelte";
  import PopOutButton from "./PopOutButton.svelte";
  import ChatPanel from "./ChatPanel.svelte";
  import ConditionsPanel from "./ConditionsPanel.svelte";
  import InfoPanel from "./InfoPanel.svelte";
  import MapPanel from "./MapPanel.svelte";
  import ContestTiming from "./ContestTiming.svelte";

  let {
    view,
    check,
    rows,
    range,
    spots,
    clusterStatus,
    onspot,
    only,
    hidden = [],
    onpopout,
    chat = null,
    stationCall = "",
    oncall,
    band = "",
    onband,
    place = null,
    ownSpots = [],
    heard = [],
    heardStatus = null,
    onlookup,
    onsettings,
    alertSpotted = true,
  }: {
    view: LogView;
    check: CheckResult | null;
    /** In general logs, the contacts within `range`. */
    rows: QsoRow[];
    range: DateRange;
    /** DX cluster spots and connection, shown in general logs. */
    spots: Spot[];
    clusterStatus: ClusterStatus;
    onspot: (spot: Spot) => void;
    /** Show just this panel, in a window of its own. */
    only?: PanelId;
    /** Panels popped out into windows of their own. */
    hidden?: PanelId[];
    onpopout?: (panel: PanelId) => void;
    /** The chat settings; no chat panel without them. */
    chat?: ChatConfig | null;
    stationCall?: string;
    /** A callsign clicked in the chat. */
    oncall?: (call: string) => void;
    /** The band on the entry line, outlined in the conditions. */
    band?: string;
    /** A band clicked in the conditions: go there. */
    onband?: (band: string) => void;
    /** Where the call being entered is, for the info tile's gray line. */
    place?: Place | null;
    /** Spots of your own call, oldest first. */
    ownSpots?: Spot[];
    /** Stations that heard you, from the Reverse Beacon Network and PSK Reporter. */
    heard?: HeardReport[];
    heardStatus?: HeardStatus | null;
    /** Look a station up, from the cluster list. */
    onlookup?: (spot: Spot) => void;
    /** Open the DX cluster settings, from its tile. */
    onsettings?: () => void;
    /** Mark your own callsign when it's spotted. */
    alertSpotted?: boolean;
  } = $props();

  const shows = (p: PanelId) => (only ? only === p : !hidden.includes(p));
  const pop = (p: PanelId) => (onpopout && !only ? () => onpopout(p) : undefined);

  let general = $derived(view.contest.general);

  interface Tally {
    qsos: number;
    worked: Set<number>;
    confirmed: Set<number>;
  }

  const tally = (): Tally => ({ qsos: 0, worked: new Set(), confirmed: new Set() });

  /** Countries worked and confirmed in `rows`: overall, by band and by mode class. */
  let dx = $derived.by(() => {
    const all = tally();
    const bands = new Map<string, Tally>();
    const classes = new Map<string, Tally>();
    for (const r of rows) {
      const ts = [all, bands.get(r.band) ?? tally(), classes.get(modeClass(r.mode)) ?? tally()];
      bands.set(r.band, ts[1]);
      classes.set(modeClass(r.mode), ts[2]);
      for (const t of ts) {
        t.qsos++;
        if (r.dxcc == null) continue;
        t.worked.add(r.dxcc);
        if (isConfirmed(r)) t.confirmed.add(r.dxcc);
      }
    }
    const order = view.contest.bands;
    return {
      all,
      bands: [...bands].sort(([a], [b]) => order.indexOf(a) - order.indexOf(b)),
      classes: (["PH", "CW", "DG"] as const).filter((c) => classes.has(c)).map((c) => [c, classes.get(c)!] as const),
    };
  });

  const CLASS_NAME = { PH: "Phone", CW: "CW", DG: "Data" };

  let rangeText = $derived(
    range.from && range.to
      ? `${range.from} to ${range.to}`
      : range.from
        ? `Since ${range.from}`
        : range.to
          ? `Up to ${range.to}`
          : "All dates",
  );

  let start = $derived(new Date(view.setup.start));
  let end = $derived(new Date(start.getTime() + view.contest.duration_minutes * 60_000));
  let usesMults = $derived(!!view.contest.multiplier);
  // Contests scored per band list every band; only show the ones in use.
  let groups = $derived.by(() => {
    const used = view.score.groups.filter((g) => g.qsos > 0);
    return view.score.groups.length > 3 ? used : view.score.groups;
  });
  let sessions = $derived(
    view.contest.sessions.map((s) => ({
      from: start.getTime() + s.start_minute * 60_000,
      to: start.getTime() + (s.start_minute + s.minutes) * 60_000,
    })),
  );

  function fmt(n: number) {
    return n % 1 ? n.toFixed(1) : n.toLocaleString("en-AU");
  }
</script>

{#snippet conditionsPanel()}
  {#if shows("conditions")}
    <ConditionsPanel
      locator={view.setup.station.locator}
      {band}
      {onband}
      onpopout={pop("conditions")}
    />
  {/if}
{/snippet}

{#snippet mapPanel()}
  {#if shows("map")}
    <MapPanel
      {spots}
      qsos={view.qsos}
      {general}
      locator={view.setup.station.locator}
      fill={!!only}
      call={stationCall}
      {ownSpots}
      {heard}
      {heardStatus}
      {place}
      {onspot}
      onpopout={pop("map")}
    />
  {/if}
{/snippet}

{#snippet infoPanel()}
  {#if shows("info")}
    <InfoPanel {view} {place} {ownSpots} onpopout={pop("info")} />
  {/if}
{/snippet}

<aside class:alone={!!only}>
  {#if general}
    {#if shows("dxcc")}
    <section>
      <div class="head"><h3>DXCC countries</h3>{#if pop("dxcc")}<PopOutButton onclick={pop("dxcc")!} />{/if}</div>
      <div class="total">{dx.all.worked.size}</div>
      <p>
        <span class="ok">{dx.all.confirmed.size} confirmed</span>
        <span class="muted">· {dx.all.qsos.toLocaleString()} QSOs</span>
      </p>
      <p class="muted">{rangeText}</p>
      {#if dx.classes.length}
        <table>
          <thead>
            <tr><th></th><th>QSOs</th><th>Worked</th><th>Cfmd</th></tr>
          </thead>
          <tbody>
            {#each dx.classes as [c, t] (c)}
              <tr><td>{CLASS_NAME[c]}</td><td>{t.qsos.toLocaleString()}</td><td>{t.worked.size}</td><td>{t.confirmed.size}</td></tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </section>
    {/if}
    {#if dx.bands.length && shows("bands")}
      <section>
        <div class="head"><h3>By band</h3>{#if pop("bands")}<PopOutButton onclick={pop("bands")!} />{/if}</div>
        <table>
          <thead>
            <tr><th></th><th>QSOs</th><th>Worked</th><th>Cfmd</th></tr>
          </thead>
          <tbody>
            {#each dx.bands as [band, t] (band)}
              <tr><td>{band}</td><td>{t.qsos.toLocaleString()}</td><td>{t.worked.size}</td><td>{t.confirmed.size}</td></tr>
            {/each}
          </tbody>
        </table>
      </section>
    {/if}
    {@render conditionsPanel()}
    {@render mapPanel()}
    {#if shows("cluster")}
      <ClusterPanel
        {spots}
        status={clusterStatus}
        qsos={view.qsos}
        {onspot}
        {onlookup}
        {onsettings}
        {alertSpotted}
        myCall={stationCall}
        onpopout={pop("cluster")}
      />
    {/if}
    {#if shows("dxped")}
      <DxpeditionPanel {spots} qsos={view.qsos} {onspot} onpopout={pop("dxped")} />
    {/if}
  {:else if only}
    {@render infoPanel()}
    {@render conditionsPanel()}
    {@render mapPanel()}
  {:else}
    {@render infoPanel()}
    {@render conditionsPanel()}
    {@render mapPanel()}
    {#if view.contest.generic}
      <section>
        <h3>Contacts</h3>
        <div class="total">{view.score.qsos.toLocaleString()}</div>
        <p class="muted">Not scored here. Cabrillo lists this count as the claimed score.</p>
      </section>
    {:else}
    <section>
      <h3>Score</h3>
      <div class="total">{fmt(view.score.total)}</div>
      <table>
        <thead>
          <tr>
            <th></th>
            <th>QSOs</th>
            <th>Pts</th>
            {#if usesMults}<th>Mults</th>{/if}
            <th>Score</th>
          </tr>
        </thead>
        <tbody>
          {#each groups as g (g.name)}
            <tr>
              <td>{g.name}</td>
              <td>{g.qsos}</td>
              <td>{fmt(g.points)}</td>
              {#if usesMults}<td>{g.mults}</td>{/if}
              <td>{fmt(g.score)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if view.score.qtcs}
        <p class="muted">{view.score.qtcs.toLocaleString()} QTCs</p>
      {/if}
      {#if view.score.dupes || view.score.invalid}
        <p class="muted">{view.score.dupes} dupes, {view.score.invalid} invalid</p>
      {/if}
    </section>
    {/if}

    <section>
      <h3>Contest time</h3>
      <ContestTiming startIso={view.setup.start} contest={view.contest} />
      {#if sessions.length}
        {#each sessions as s, i (i)}
          <p class="muted">
            {i ? hhmm(new Date(s.from).toISOString()) : dateTimeText(new Date(s.from).toISOString())} – {hhmm(
              new Date(s.to).toISOString(),
            )}
            {zoneLabel()}
          </p>
        {/each}
      {:else}
        <p class="muted">{dateTimeText(start.toISOString())} – {hhmm(end.toISOString())} {zoneLabel()}</p>
      {/if}
    </section>

    {#if view.score.by_band.length}
      <section>
        <h3>By band</h3>
        <table>
          <tbody>
            {#each view.score.by_band as [band, n] (band)}
              <tr><td>{band}</td><td>{n}</td></tr>
            {/each}
          </tbody>
        </table>
      </section>
    {/if}
  {/if}

  {#if chat?.enabled && shows("chat")}
    <ChatPanel config={chat} call={stationCall} {oncall} onpopout={pop("chat")} />
  {/if}

  {#if !only && check?.previous.length}
    <section>
      <h3>Worked before</h3>
      <table>
        <tbody>
          {#each general ? check.previous.slice(-20).reverse() : check.previous as p (p.id)}
            <tr class:dim={p.dupe}>
              <td class="mono">{general ? dateText(p.time) : hhmm(p.time)}</td>
              <td>{p.band}</td>
              <td>{p.mode}</td>
              {#if general}
                <td class="mono" class:ok={isConfirmed(p)} title={isConfirmed(p) ? "Confirmed" : ""}>
                  {isConfirmed(p) ? "✓" : ""}
                </td>
              {:else}
                <td class="mono">{[p.rcvd_nr, p.rcvd_exch, p.rcvd_locator].filter(Boolean).join(" ")}</td>
              {/if}
            </tr>
          {/each}
        </tbody>
      </table>
    </section>
  {/if}
</aside>

<style>
  aside {
    display: flex;
    flex-direction: column;
    gap: 12px;
    overflow: auto;
  }
  section {
    background: var(--panel);
    border: 1px solid var(--border);
    border-top: 2px solid color-mix(in srgb, var(--accent) 55%, var(--border));
    border-radius: var(--radius);
    box-shadow: var(--bevel);
    padding: 10px 12px;
  }
  /* Docked, panels keep their size and the column scrolls, rather than
     squashing the lists to nothing in a short window. */
  aside:not(.alone) > :global(section) {
    flex-shrink: 0;
  }
  aside.alone {
    height: 100vh;
    padding: 10px;
  }
  aside.alone > :global(section) {
    flex: 1;
    min-height: 0;
  }
  aside.alone :global(ul) {
    max-height: none;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin: 0 0 6px;
  }
  .head h3 {
    margin: 0;
  }
  h3 {
    margin: 0 0 6px;
    font-size: 0.8rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--label);
  }
  p {
    margin: 2px 0;
  }
  /* The headline number, on a small LCD readout. */
  .total {
    font-family: ui-monospace, "Cascadia Mono", "DejaVu Sans Mono", Menlo, Consolas, monospace;
    font-variant-numeric: tabular-nums;
    font-size: 2.3rem;
    font-weight: 700;
    line-height: 1.2;
    color: var(--readout-fg);
    text-shadow: var(--glow);
    text-align: center;
    background: var(--readout-bg);
    border: 1px solid var(--readout-border);
    border-radius: var(--radius);
    box-shadow: inset 0 2px 6px rgb(0 0 0 / 0.6);
    padding: 2px 10px;
    margin-bottom: 6px;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.88rem;
  }
  th {
    text-align: right;
    font-weight: 500;
    color: var(--muted);
    font-size: 0.75rem;
  }
  td {
    padding: 2px 0;
  }
  td + td {
    text-align: right;
  }
  .muted {
    color: var(--muted);
    font-size: 0.85rem;
  }
  .dim {
    opacity: 0.55;
  }
  .ok {
    color: var(--ok);
  }
</style>
