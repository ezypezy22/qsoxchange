<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Modal from "./Modal.svelte";
  import { api, errorText, modeClass, type DxccEntity, type QsoRow } from "$lib/api";
  import { PARK_REF, parkRefs } from "$lib/exchange";
  import { wpxPrefix } from "$lib/callsign";
  import {
    awardDefs,
    byTime,
    cellOf,
    claims,
    claimsCsv,
    CONTINENTS,
    MODE_KEYS,
    progress,
    SOURCES,
    tally,
    unitsOf,
    type AwardContact,
    type AwardDef,
    type ModeKey,
    type Source,
  } from "$lib/awards";

  let {
    qsos,
    myCall = "",
    potaLog = false,
    onclose,
    ondxcc,
    onmarathonexport,
  }: {
    qsos: QsoRow[];
    /** A park activation's log: its exchange is the other station's park. */
    potaLog?: boolean;
    /** The station's callsign: in Australia, some WIA awards ask more. */
    myCall?: string;
    onclose: () => void;
    /** Open the DXCC window, for the Challenge, 5-Band DXCC and the countries over time. */
    ondxcc?: () => void;
    /** Export a year's contacts for the DX Marathon, from the logs kept as these callsigns: what was said, or null. */
    onmarathonexport?: (year: number, calls: string[]) => Promise<string | null>;
  } = $props();

  // ---- The DX Marathon entry: what its entry form asks, kept on this computer to copy in. ----
  const MARATHON_KEY = "qsoxchange.marathon.entry";
  const HF_6_BANDS = ["160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m"];
  const MARATHON_CLASSES = ["Unlimited", "Limited", "Formula 100W", "Formula Unlimited", "QRP Unlimited"];
  type MarathonEntry = {
    calls: string;
    klass: string;
    power: string;
    antennas: string;
    youth: boolean;
    born: string;
    yl: boolean;
    classic: boolean;
    singleBand: string;
    singleMode: string;
  };
  let entry = $state<MarathonEntry>({
    calls: "",
    klass: "Unlimited",
    power: "",
    antennas: "",
    youth: false,
    born: "",
    yl: false,
    classic: false,
    singleBand: "",
    singleMode: "",
    ...(() => {
      try {
        return JSON.parse(localStorage.getItem(MARATHON_KEY) ?? "{}");
      } catch {
        return {};
      }
    })(),
  });
  $effect(() => {
    const text = JSON.stringify(entry);
    try {
      localStorage.setItem(MARATHON_KEY, text);
    } catch {
      // Not kept: it lasts until the window closes.
    }
  });
  let entryCalls = $derived((entry.calls.trim() || myCall.trim()).toUpperCase().split(/[\s,]+/).filter(Boolean).slice(0, 2));
  let marathonSaid = $state<{ text: string; bad: boolean } | null>(null);
  async function exportMarathon() {
    if (!onmarathonexport || !def) return;
    marathonSaid = null;
    try {
      const said = await onmarathonexport(yearFor(def) ?? thisYear, entryCalls);
      if (said) marathonSaid = { text: said, bad: false };
    } catch (e) {
      marathonSaid = { text: errorText(e), bad: true };
    }
  }
  /** What the entry form asks, as text to copy in. */
  function entryText(score: string): string {
    const overlays = [
      entry.youth ? `Youth (born ${entry.born || "?"})` : "",
      entry.yl ? "YL" : "",
      entry.classic ? "Classic (CW and SSB only)" : "",
      entry.singleBand ? `Single band ${entry.singleBand}` : "",
      entry.singleMode ? `Single mode ${entry.singleMode}` : "",
    ].filter(Boolean);
    return [
      `DX Marathon ${def ? yearFor(def) : ""}`,
      `Callsigns: ${entryCalls.join(", ")}`,
      `Class: ${entry.klass}`,
      `Power: ${entry.power || "?"} W`,
      `Antennas: ${entry.antennas || "?"}`,
      `Overlays: ${overlays.length ? overlays.join(", ") : "none"}`,
      score,
    ].join("\n");
  }
  async function copyEntry(score: string) {
    try {
      await navigator.clipboard.writeText(entryText(score));
      marathonSaid = { text: "Entry details copied: paste them beside the entry form at entry.dxmarathon.com", bad: false };
    } catch (e) {
      marathonSaid = { text: errorText(e), bad: true };
    }
  }

  const AWARD_KEY = "qsoxchange.awards.award";
  const SOURCES_KEY = "qsoxchange.awards.sources.";
  function load(key: string): string | null {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  }
  function store(key: string, value: string) {
    try {
      localStorage.setItem(key, value);
    } catch {
      // Not kept: it lasts until the window closes.
    }
  }

  let entities = $state<DxccEntity[]>([]);
  /** WAE's own countries, which the DX Marathon counts apart (Sicily, Shetland). */
  let waeCountries = $state<DxccEntity[]>([]);
  let loadError = $state("");
  onMount(() => {
    api
      .dxccEntities()
      .then((e) => (entities = e))
      .catch((e) => (loadError = errorText(e)));
    api.waeCountries().then((e) => (waeCountries = e)).catch(() => {});
  });

  /** A station in Australia has its own rules for some WIA awards. */
  let defs = $derived(awardDefs(entities, { vk: /^(VK|AX|VI)\d/i.test(myCall.trim()), wae: waeCountries }));
  let awardId = $state(load(AWARD_KEY) ?? "dxcc");
  let def = $derived(defs.find((d) => d.id === awardId) ?? defs[0]);

  /** The confirmations each award counts: its sponsor's to start with, or what you've ticked. */
  let chosenSources = $state<Record<string, Source[]>>({});
  function sourcesFor(d: AwardDef): Source[] {
    if (chosenSources[d.id]) return chosenSources[d.id];
    const saved = load(SOURCES_KEY + d.id);
    const list = saved?.split(",").filter((s): s is Source => SOURCES.some((x) => x.id === s));
    return list?.length ? list : d.sources;
  }
  function toggleSource(s: Source) {
    const now = sourcesFor(def);
    const next = now.includes(s) ? now.filter((x) => x !== s) : [...now, s];
    chosenSources[def.id] = next;
    store(SOURCES_KEY + def.id, next.join(","));
  }
  let sources = $derived(sourcesFor(def));

  let mode = $state<ModeKey>("all");
  let specific = $state("");
  let band = $state("");
  let show = $state<"all" | "needed" | "unconfirmed" | "unworked">("all");
  let search = $state("");
  let tab = $state<"progress" | "claims">("progress");
  const thisYear = new Date().getUTCFullYear();
  /** The year counted, or null for every year. A yearly award (DX Marathon) always counts one: this year unless one's chosen. */
  let year = $state<number | null>(null);
  /** The continent counted (NA, EU…), or "" for every one. WAC's six, and Antarctica. */
  let cont = $state("");
  const CONT_CHOICES = [...CONTINENTS, { id: "AN", name: "Antarctica" }];
  let contName = $derived(CONT_CHOICES.find((c) => c.id === cont)?.name ?? cont);
  const yearFor = (d: AwardDef) => (d.yearly ? (year ?? thisYear) : year);
  let shownYear = $derived(def ? yearFor(def) : year);
  /** What the counts are limited to, as words: " with Europe, in 2025". */
  let scope = $derived(
    (cont ? ` with ${contName}` : "") +
      (shownYear != null && !def?.yearly ? `${cont ? "," : ""} in ${shownYear}` : ""),
  );

  function pick(id: string) {
    awardId = id;
    store(AWARD_KEY, id);
    specific = "";
    search = "";
    const d = defs.find((x) => x.id === id);
    if (!d?.byMode) mode = "all";
    // A per-band award always shows one band: the busiest to start with.
    band = d?.perBand ? busiestBand(d) : "";
    if (!d?.units && show === "unworked") show = "all";
  }

  const confirmations = (r: QsoRow): Source[] => {
    const out: Source[] = [];
    if (r.lotw_rcvd.toUpperCase() === "Y") out.push("lotw");
    if (r.qsl_rcvd.toUpperCase() === "Y") out.push("card");
    if (r.eqsl_rcvd.toUpperCase() === "Y") out.push("eqsl");
    if (r.qrz_confirmed) out.push("qrz");
    return out;
  };

  /** The log's contacts as the awards see them, in time order: sorted once here, not again for each award. */
  let contacts = $derived<AwardContact[]>(
    byTime(qsos
      .filter((r) => !r.qtc)
      .map((r) => ({
        call: r.call,
        time: r.time,
        band: r.band,
        mode: r.mode.toUpperCase(),
        cls: modeClass(r.mode.toUpperCase()),
        dxcc: r.dxcc ?? null,
        cont: r.cont ?? "",
        cqz: r.cqz ?? 0,
        prefix: wpxPrefix(r.call),
        grid: r.rcvd_locator,
        state: r.state ?? "",
        iota: r.iota ?? "",
        wae: r.wae ?? "",
        // Hunted parks, and in a park log the park-to-park ones (its exchange).
        parks: parkRefs(r.park || (potaLog ? r.rcvd_exch : "")).filter((p) => PARK_REF.test(p)),
        confirmed: confirmations(r),
        eqslAg: !!r.eqsl_ag,
      }))),
  );

  /** The years in the log, newest first, and this year. */
  let years = $derived(
    [...new Set([new Date().getUTCFullYear(), ...contacts.map((c) => Number(c.time.slice(0, 4)))])].sort((a, b) => b - a),
  );

  function busiestBand(d: AwardDef): string {
    const t = tally(d, contacts, { mode: "all", sources: sourcesFor(d), year: yearFor(d), cont, sorted: true });
    let best = d.bands[0];
    let most = -1;
    for (const b of d.bands) {
      const n = progress(d, t, "all", b).worked;
      if (n > most) [best, most] = [b, n];
    }
    return best;
  }
  // The award remembered from last time may be per band: give it its band once the contacts are in.
  $effect(() => {
    if (def?.perBand && !band && contacts.length) untrack(() => (band = busiestBand(def)));
  });

  /** Each award's summary for the list down the side: mixed, on its best band for a per-band one. */
  let summaries = $derived(
    defs.map((d) => {
      const t = tally(d, contacts, { mode: "all", sources: sourcesFor(d), year: yearFor(d), cont, sorted: true });
      if (!d.perBand) return { d, p: progress(d, t, "all"), band: "" };
      const best = d.bands
        .map((b) => ({ b, p: progress(d, t, "all", b) }))
        .sort((x, y) => y.p.confirmed - x.p.confirmed || y.p.worked - x.p.worked)[0];
      return { d, p: best.p, band: best.b };
    }),
  );

  let tallies = $derived(def ? tally(def, contacts, { mode, specific, sources, year: shownYear, cont, sorted: true }) : new Map());
  let modeTallies = $derived(
    def?.byMode ? new Map(MODE_KEYS.map((m) => [m.key, progress(def, tally(def, contacts, { mode: m.key, sources, year: shownYear, cont, sorted: true }), m.key)])) : new Map(),
  );
  let bandProgress = $derived(def ? new Map(def.bands.map((b) => [b, progress(def, tallies, mode, b)])) : new Map());
  let shown = $derived(def ? progress(def, tallies, mode, def.perBand ? band : "") : null);
  let total = $derived(def?.units?.length ?? null);

  /** The modes in the log within the class chosen, commonest first. */
  let modeChoices = $derived.by(() => {
    const n = new Map<string, number>();
    for (const c of contacts) if (mode === "all" || c.cls === mode) n.set(c.mode, (n.get(c.mode) ?? 0) + 1);
    return [...n].sort((a, b) => b[1] - a[1]).map(([m]) => m);
  });

  let rows = $derived.by(() => {
    if (!def) return [];
    const q = search.trim().toUpperCase();
    return unitsOf(def, tallies).filter((u) => {
      if (q && !u.id.toUpperCase().startsWith(q) && !(u.tag ?? "").toUpperCase().startsWith(q) && !u.name.toUpperCase().includes(q)) return false;
      const c = cellOf(tallies.get(u.id), band);
      return show === "all" || (show === "needed" ? c < 2 : show === "unconfirmed" ? c === 1 : c === 0);
    });
  });

  /** The DX Marathon's score: countries and zones worked in the year. */
  let marathon = $derived.by(() => {
    if (def?.id !== "marathon" && def?.id !== "marathonchallenge") return null;
    // Countries are DXCC's (C…) and WAE's own (W…); zones Z….
    const count = (b: string) => {
      const ids = [...tallies.entries()].filter(([, t]) => cellOf(t, b) > 0).map(([id]) => id);
      const zones = ids.filter((id) => id.startsWith("Z")).length;
      return { countries: ids.length - zones, zones };
    };
    if (def.id === "marathonchallenge") {
      // The Challenge: each band's countries and zones, added up.
      const each = def.bands.map((b) => count(b));
      return {
        countries: each.reduce((n, c) => n + c.countries, 0),
        zones: each.reduce((n, c) => n + c.zones, 0),
        challenge: true,
      };
    }
    return { ...count(band), challenge: false };
  });

  let claimList = $derived(def ? claims(def, tallies, sources, band) : []);
  let copied = $state("");
  async function copyClaims() {
    try {
      await navigator.clipboard.writeText(claimsCsv(def, claimList));
      copied = `Copied ${claimList.length} lines`;
    } catch (e) {
      copied = `Couldn't copy: ${errorText(e)}`;
    }
  }

  const CELL_TEXT = ["", "W", "✓"];
  const CELL_TITLE = ["not worked", "worked, not confirmed", "confirmed"];
  let cellTitle = $derived(def?.workedOnly ? ["not worked", "worked", "worked"] : CELL_TITLE);
  const short = (b: string) => b.replace(/m$/, "");
  const pct = (n: number, of: number | null) => (of ? Math.min(100, (n / of) * 100) : 0);
  const date = (t: string) => `${t.slice(0, 10)} ${t.slice(11, 16)}`;
  const sourceName = (s: Source) => SOURCES.find((x) => x.id === s)!.name;
  const sourceList = (list: readonly Source[]) => list.map(sourceName).join(", ");
</script>

<Modal title="Awards" {onclose} wide>
  {#if loadError}
    <p class="bad">Couldn't read the country list: {loadError}</p>
  {:else if !entities.length}
    <p class="muted">Reading the country list…</p>
  {:else}
    <div class="layout">
      <ul class="list" role="tablist" aria-label="Awards">
        {#each summaries as { d, p, band: b }, i (d.id)}
          {@const of = p.next ?? p.reached ?? d.units?.length ?? null}
          {#if d.group && d.group !== summaries[i - 1]?.d.group}
            <li class="group">{d.group === "WIA" ? "WIA awards" : d.group}</li>
          {/if}
          <li>
            <button role="tab" aria-selected={def.id === d.id} class:on={def.id === d.id} onclick={() => pick(d.id)}>
              <span class="aname">{d.name}</span>
              <span class="sponsor">{d.sponsor}{d.perBand ? ` · best on ${b}` : ""}</span>
              {#if of}
                <span class="bar" aria-hidden="true">
                  <span class="w" style:width="{pct(p.worked, of)}%"></span>
                  <span class="c" style:width="{pct(p.confirmed, of)}%"></span>
                </span>
              {/if}
              <span class="nums">
                {#if d.workedOnly}
                  <b>{p.worked}</b> in {yearFor(d)}
                {:else}
                  <b>{p.confirmed}</b> confirmed · {p.worked} worked{of ? ` · of ${of}` : ""}
                {/if}
              </span>
            </button>
          </li>
        {/each}
      </ul>

      <section class="detail">
        <header>
          <div>
            <h3>{def.name}</h3>
            <span class="muted small">
              {def.sponsor === "Report" ? "A report: no award levels" : `Sponsored by ${def.sponsor}`}
              {#if def.rulesUrl}
                · <a href={def.rulesUrl} onclick={(e) => (e.preventDefault(), openUrl(def.rulesUrl))}>Rules</a>
              {/if}
            </span>
          </div>
          {#if def.id === "dxcc" && ondxcc}
            <button onclick={ondxcc} title="The DXCC Challenge, 5-Band DXCC, Honor Roll and countries over time">More DXCC…</button>
          {/if}
        </header>

        {#if def.byMode}
          <div class="modes" role="tablist" aria-label="Mode">
            {#each MODE_KEYS as m (m.key)}
              {@const c = modeTallies.get(m.key)}
              <button role="tab" aria-selected={mode === m.key} class:on={mode === m.key} onclick={() => {
                  mode = m.key;
                  specific = "";
                }}>
                <span class="mname">{m.name}</span>
                <span class="mnum"><b>{c?.confirmed ?? 0}</b> / {c?.worked ?? 0}</span>
              </button>
            {/each}
          </div>
        {/if}
        {#if def.perBand}
          <div class="bands" role="tablist" aria-label="Band">
            {#each def.bands as b (b)}
              {@const c = bandProgress.get(b)}
              <button role="tab" aria-selected={band === b} class:on={band === b} onclick={() => (band = b)}>
                <span class="mname">{b}</span>
                <span class="mnum"><b>{c?.confirmed ?? 0}</b> / {c?.worked ?? 0}</span>
              </button>
            {/each}
          </div>
        {/if}

        {#if def.yearly}
          <div class="next">
            {#if marathon}
              <span>
                Score <b>{marathon.countries + marathon.zones}</b>: {marathon.countries} countries and {marathon.zones} zones worked{marathon.challenge
                  ? `, added up over ${def.bands.length} bands`
                  : band
                    ? ` on ${band}`
                    : ""}{cont ? ` with ${contName}` : ""} in {shownYear}
              </span>
            {/if}
          </div>
        {:else if shown}
          <div class="next">
            {#if shown.next}
              <div class="bigbar"><div style:width="{pct(shown.confirmed, shown.next)}%"></div></div>
              <span>
                <b>{shown.next - shown.confirmed}</b> more confirmed for {shown.reached ? `the ${shown.next} endorsement` : `the award (${shown.next})`}{def.perBand
                  ? ` on ${band}`
                  : ""}{scope}{shown.reached ? ` · ${shown.reached} reached` : ""}
              </span>
            {:else if shown.reached}
              <span class="ok">Every level reached: {shown.reached} {def.unitsName} confirmed{scope}.</span>
            {:else}
              <span class="muted">{shown.confirmed} {def.unitsName} confirmed, {shown.worked} worked{total ? ` of ${total}` : ""}{scope}.</span>
            {/if}
          </div>
        {/if}

        <div class="filters">
          <input type="search" placeholder="Search {def.unitsName}" bind:value={search} spellcheck="false" />
          <select bind:value={show} aria-label="Which to show">
            <option value="all">All {def.unitsName}</option>
            <option value="needed">Not confirmed</option>
            <option value="unconfirmed">Worked, not confirmed</option>
            {#if def.units}<option value="unworked">Not worked</option>{/if}
          </select>
          {#if def.byMode}
            <select bind:value={specific} aria-label="Which mode">
              <option value="">Any mode</option>
              {#each modeChoices as m (m)}<option value={m}>{m}</option>{/each}
            </select>
          {/if}
          <select
            value={shownYear ?? ""}
            onchange={(e) => (year = e.currentTarget.value ? Number(e.currentTarget.value) : null)}
            aria-label="Which year"
            title={def.yearly ? `${def.name} counts one calendar year` : "Count the contacts from every year, or from one"}
          >
            {#if !def.yearly}<option value="">All years</option>{/if}
            {#each years as y (y)}<option value={y}>{y}</option>{/each}
          </select>
          <select bind:value={cont} aria-label="Which continent" title="Count the contacts with stations on every continent, or on one">
            <option value="">All continents</option>
            {#each CONT_CHOICES as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
          </select>
          {#if !def.perBand}
            <select bind:value={band} aria-label="On which band">
              <option value="">Any band</option>
              {#each def.bands as b (b)}<option value={b}>On {b}</option>{/each}
            </select>
          {/if}
          <span class="sources" class:gone={def.workedOnly} title="The confirmations counted. {def.sponsor === 'Report' ? '' : `${def.sponsor} accepts ${sourceList(def.sources)}${def.eqslAgOnly ? " (eQSL from Authenticity Guaranteed stations only)" : ""}.`}">
            {#each SOURCES as s (s.id)}
              <label class="check">
                <input type="checkbox" checked={sources.includes(s.id)} onchange={() => toggleSource(s.id)} />
                {s.name}
              </label>
            {/each}
          </span>
        </div>

        <div class="views" role="tablist">
          <button role="tab" aria-selected={tab === "progress"} class:on={tab === "progress"} onclick={() => (tab = "progress")}>Progress</button>
          <button role="tab" aria-selected={tab === "claims"} class:on={tab === "claims"} onclick={() => (tab = "claims")}
            >{def.workedOnly ? "First contacts" : "Claim list"} ({claimList.length})</button
          >
          {#if tab === "claims"}
            <button class="copy" onclick={copyClaims} disabled={!claimList.length} title="Copy the list as CSV, for a spreadsheet or an award application">Copy as CSV</button>
            {#if copied}<span class="muted small">{copied}</span>{/if}
          {:else}
            <span class="muted small">{rows.length} shown</span>
          {/if}
        </div>

        <div class="grid">
          {#if tab === "progress"}
            <table>
              <thead>
                <tr>
                  <th class="unit">{def.unitName[0].toUpperCase() + def.unitName.slice(1)}</th>
                  {#if !def.perBand}<th class="band any">Any</th>{/if}
                  {#each def.bands as b (b)}
                    {@const c = bandProgress.get(b)}
                    <th class="band" class:sel={band === b} title="{b}: {c?.confirmed ?? 0} confirmed, {c?.worked ?? 0} worked">
                      <button onclick={() => (band = def.perBand || band !== b ? b : "")}>{short(b)}</button>
                      <small>{c?.confirmed ?? 0}</small>
                    </th>
                  {/each}
                </tr>
              </thead>
              <tbody>
                {#each rows as u (u.id)}
                  {@const t = tallies.get(u.id)}
                  <tr>
                    <td class="unit" title={t ? `First worked: ${t.first.call}, ${date(t.first.time)}` : ""}>
                      {#if u.tag}<span class="mono tag">{u.tag}</span>{/if}{u.name}
                    </td>
                    {#if !def.perBand}
                      {@const a = cellOf(t)}
                      {#if def.quota}
                        <!-- An area that needs several contacts: how many so far until it's done. -->
                        <td class="cell any c{a}" title="{u.name}: {t?.have ?? `0 of ${def.quota(u.id).n}`}">{a === 2 ? CELL_TEXT[a] : (t?.short ?? `0/${def.quota(u.id).n}`)}</td>
                      {:else}
                        <td class="cell any c{a}" title="{u.name} on any band: {cellTitle[a]}">{CELL_TEXT[a]}</td>
                      {/if}
                    {/if}
                    {#each def.bands as b (b)}
                      {@const c = cellOf(t, b)}
                      <td class="cell c{c}" class:sel={band === b} title="{u.name} on {b}: {cellTitle[c]}">{CELL_TEXT[c]}</td>
                    {/each}
                  </tr>
                {:else}
                  <tr><td colspan={def.bands.length + 2} class="muted">Nothing to show.</td></tr>
                {/each}
              </tbody>
            </table>
          {:else}
            <table>
              <thead>
                <tr>
                  <th>{def.unitName[0].toUpperCase() + def.unitName.slice(1)}</th>
                  <th>Call</th>
                  <th>UTC</th>
                  <th>Band</th>
                  <th>Mode</th>
                  {#if !def.workedOnly}<th>Confirmed by</th>{/if}
                </tr>
              </thead>
              <tbody>
                {#each claimList as c (c.unit.id)}
                  <tr>
                    <td class="unit">{#if c.unit.tag}<span class="mono tag">{c.unit.tag}</span>{/if}{c.unit.name}</td>
                    <td class="mono">{c.contact.call}</td>
                    <td class="mono">{date(c.contact.time)}</td>
                    <td>{c.contact.band}</td>
                    <td>{c.contact.mode}</td>
                    {#if !def.workedOnly}<td>{sourceList(c.by)}</td>{/if}
                  </tr>
                {:else}
                  <tr><td colspan="6" class="muted">Nothing confirmed yet{band ? ` on ${band}` : ""}.</td></tr>
                {/each}
              </tbody>
            </table>
          {/if}
        </div>

        {#if (def.id === "marathon" || def.id === "marathonchallenge") && marathon}
          {@const score = `Score ${marathon.countries + marathon.zones}: ${marathon.countries} countries and ${marathon.zones} zones${marathon.challenge ? " (Challenge, over 8 bands)" : ""}`}
          <details class="entry">
            <summary>Your {shownYear} entry: export the log, and what the entry form asks</summary>
            <div class="erow">
              <label>Callsigns (up to two) <input bind:value={entry.calls} placeholder={myCall} autocomplete="off" spellcheck="false" /></label>
              <label>Class
                <select bind:value={entry.klass}>{#each MARATHON_CLASSES as c (c)}<option value={c}>{c}</option>{/each}</select>
              </label>
              <label>Power (W) <input bind:value={entry.power} inputmode="numeric" placeholder="100" /></label>
            </div>
            <label class="wide">Antennas (type, height, wire lengths: the restricted classes need them)
              <input bind:value={entry.antennas} placeholder="Vertical 10 m high, 4 radials of 10 m" />
            </label>
            <div class="erow">
              <label class="check"><input type="checkbox" bind:checked={entry.youth} /> Youth</label>
              {#if entry.youth}<label>Born <input type="date" bind:value={entry.born} /></label>{/if}
              <label class="check"><input type="checkbox" bind:checked={entry.yl} /> YL</label>
              <label class="check" title="Only CW and SSB contacts count"><input type="checkbox" bind:checked={entry.classic} /> Classic</label>
              <label>Single band
                <select bind:value={entry.singleBand}><option value="">No</option>{#each HF_6_BANDS as b (b)}<option value={b}>{b}</option>{/each}</select>
              </label>
              <label>Single mode
                <select bind:value={entry.singleMode}><option value="">No</option><option>Phone</option><option>CW</option><option>Digital</option></select>
              </label>
            </div>
            <div class="erow">
              {#if onmarathonexport}
                <button onclick={exportMarathon} title="This year's contacts from every log kept as these callsigns, on 160 to 6 m, with each one's country, zone and WAE region, as one ADIF for the entry site">Export for DX Marathon…</button>
              {/if}
              <button onclick={() => copyEntry(score)}>Copy entry details</button>
              <a href="https://entry.dxmarathon.com" target="_blank" rel="noreferrer">entry.dxmarathon.com</a>
            </div>
            {#if marathonSaid}<p class="small" class:bad={marathonSaid.bad} class:ok={!marathonSaid.bad}>{marathonSaid.text}</p>{/if}
            <p class="muted small">
              The export takes every log in your database kept as these callsigns, not just this one, and leaves out /MM and /AM
              stations. Upload it at the entry site, and fill in the form there: the class, antennas and overlays above, ready to copy.
              Entries close on 5 January of the next year.
            </p>
          </details>
        {/if}
        <p class="muted small note">
          {#if def.workedOnly}
            From the contacts in this log{cont ? ` with ${contName}` : ""} in {shownYear}: a contact worked counts, confirmed or not. CQ's countries are
            DXCC's, with Sicily, African Italy, European Turkey, the Vienna International Centre, Shetland and Bear Island apart from their
            parent, and a UK call with no regional letter (G0ABC, M3QRS) is England wherever it is.{def.id === "marathonchallenge"
              ? " The Challenge counts each country and zone again on each of 80 to 10 m."
              : ""}
          {:else}
          From the contacts in this log{scope}. Counted as confirmed: {sources.length ? sourceList(sources) : "nothing (tick a source)"}.
          W is worked, not yet confirmed. The claim list gives the first confirmed contact for each {def.unitName}{band
            ? ` on ${band}`
            : ""}. Check the sponsor's rules before applying.
          {#if def.id === "waz"}CQ zones come from each contact's zone if it has one, otherwise from its call's prefix.{/if}
          {#if def.id === "vucc"}VUCC counts contacts made from within one 200 km circle.{/if}
          {#if def.group === "WIA"}The WIA counts an eQSL only from an Authenticity Guaranteed station. Claim through its online awards system, which checks your contacts against LoTW, eQSL and your QSL cards.{/if}
          {#if def.id === "wiavhfcc"}
            At least 70 of the 100 must be Australian: {[...tallies.values()].filter((t) => t.first.dxcc === 150).length} so far. A move of
            more than 240 km means a new claim.
          {/if}
          {#if def.id === "wiaantarctic"}
            The ten must be from at least six licensing authorities (KC4, ZL, UA, LU…), one of them Australian (VK0, VI0 or AX0):
            {new Set([...tallies.keys()].map((c) => /^(VK|VI|AX)0/.test(c) ? "VK0" : c.replace(/\d.*$/, ""))).size} so far.
          {/if}
          {#if def.id === "wiawavkcahf" || def.id === "wiawavkcavhf"}
            Each call area needs its own number of contacts{def.id === "wiawavkcahf" ? ", on enough bands, or from enough areas for VK0 and VK9" : ""}: the
            column shows how far each one is. Stations in Australia need more than those overseas.
          {/if}
          {#if def.id === "was" || def.id === "iota"}
            The {def.id === "was" ? "state" : "IOTA reference"} comes from the contact's own {def.id === "was" ? "STATE" : "IOTA"}
            field: from an ADIF import (DXKeeper and other loggers write it){def.id === "was" ? ", or QRZ.com when it's logged" : ""}. Add
            or correct one in the contact's edit window (double-click it in the log).
          {/if}
          {/if}
        </p>
      </section>
    </div>
  {/if}
</Modal>

<style>
  .layout {
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr);
    gap: 14px;
    min-height: 60vh;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow: auto;
    max-height: 72vh;
  }
  .list button {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 3px;
    padding: 7px 10px;
    text-align: left;
  }
  .list button.on {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, var(--panel));
  }
  .list .group {
    margin-top: 8px;
    padding: 0 4px;
    font-size: 0.7rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--label);
  }
  .aname {
    font-weight: 700;
  }
  .sponsor,
  .nums {
    font-size: 0.75rem;
    color: var(--muted);
  }
  .nums b {
    color: var(--ok);
  }
  /* Worked (faint) under confirmed (solid). */
  .bar {
    position: relative;
    width: 100%;
    height: 6px;
    border-radius: 3px;
    background: var(--panel-2);
    border: 1px solid var(--border);
    overflow: hidden;
  }
  .bar span {
    position: absolute;
    inset: 0 auto 0 0;
  }
  .bar .w {
    background: color-mix(in srgb, var(--warn) 45%, transparent);
  }
  .bar .c {
    background: var(--ok);
  }
  .detail {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
    margin-bottom: 8px;
  }
  h3 {
    margin: 0;
  }
  .modes,
  .bands {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 6px;
    margin-bottom: 6px;
  }
  .bands {
    grid-template-columns: repeat(auto-fill, minmax(78px, 1fr));
  }
  .modes button,
  .bands button {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 5px 9px;
  }
  .modes button.on,
  .bands button.on {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 14%, var(--panel));
  }
  .mname {
    font-size: 0.72rem;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }
  .mnum {
    font-size: 1rem;
  }
  .mnum b {
    color: var(--ok);
    font-size: 1.2rem;
  }
  .next {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 6px 0 8px;
    font-size: 0.85rem;
  }
  .bigbar {
    flex: 0 0 180px;
    height: 8px;
    border-radius: 4px;
    background: var(--panel-2);
    border: 1px solid var(--border);
    overflow: hidden;
  }
  .bigbar div {
    height: 100%;
    background: var(--ok);
  }
  .filters,
  .views {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-bottom: 6px;
  }
  .filters input[type="search"] {
    width: 10rem;
  }
  .sources {
    display: flex;
    gap: 8px;
    margin-left: auto;
  }
  .gone {
    display: none !important;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 0.78rem;
  }
  .views button {
    font-size: 0.8rem;
    padding: 3px 12px;
  }
  .views button.on {
    border-color: var(--accent);
    color: var(--accent);
  }
  .views .copy {
    margin-left: auto;
  }
  .grid {
    flex: 1;
    max-height: 44vh;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 0.8rem;
  }
  thead th {
    position: sticky;
    top: 0;
    background: var(--panel-2);
    z-index: 1;
    text-align: left;
    padding: 4px 6px;
    font-weight: 600;
    color: var(--label);
  }
  th.band {
    text-align: center;
    padding: 2px;
  }
  th.band button {
    display: block;
    width: 100%;
    padding: 1px 4px;
    font-size: 0.75rem;
    border: none;
    background: none;
  }
  th.band small {
    display: block;
    color: var(--ok);
    font-weight: 400;
  }
  th.any,
  td.any {
    border-right: 1px solid var(--border);
  }
  th.sel,
  td.sel {
    background: color-mix(in srgb, var(--accent) 10%, transparent);
  }
  th.band.sel button {
    color: var(--accent);
    font-weight: 700;
  }
  td {
    padding: 2px 6px;
    border-top: 1px solid var(--border);
  }
  .unit {
    max-width: 18rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tag {
    display: inline-block;
    min-width: 3.2rem;
    color: var(--muted);
  }
  .cell {
    width: 2.4rem;
    text-align: center;
    font-weight: 700;
  }
  .cell.c1 {
    color: var(--warn);
  }
  .cell.c2 {
    color: var(--ok);
    background: color-mix(in srgb, var(--ok) 14%, transparent);
  }
  .small {
    font-size: 0.78rem;
  }
  .entry {
    margin-top: 10px;
    padding: 8px 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }
  .entry summary {
    cursor: pointer;
    font-weight: 600;
  }
  .erow {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: end;
    margin-top: 8px;
  }
  .entry label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.85rem;
  }
  .entry label.check {
    flex-direction: row;
    align-items: center;
  }
  .entry label.wide {
    margin-top: 8px;
  }
  .note {
    margin: 8px 0 0;
  }
  .bad {
    color: var(--bad);
  }
  .ok {
    color: var(--ok);
  }
</style>
