// Awards worked out from the log: what each contact counts for in each award, and how far along you are.
// Pure, so it can be tested on its own (`npm test`); the Awards window turns log rows into AwardContacts.
// Each award's numbers are from its sponsor's published rules: check them before applying.

/** How an award's contact was confirmed. */
export type Source = "lotw" | "card" | "eqsl" | "qrz";
export const SOURCES: { id: Source; name: string }[] = [
  { id: "lotw", name: "LoTW" },
  { id: "card", name: "QSL card" },
  { id: "eqsl", name: "eQSL" },
  { id: "qrz", name: "QRZ.com" },
];

/** Mixed, or one of the classes DXCC and the CQ awards count by. */
export type ModeKey = "all" | "PH" | "CW" | "DG";
export const MODE_KEYS: { key: ModeKey; name: string }[] = [
  { key: "all", name: "Mixed" },
  { key: "PH", name: "Phone" },
  { key: "CW", name: "CW" },
  { key: "DG", name: "Data" },
];

/** A contact as the awards see it. */
export interface AwardContact {
  call: string;
  /** UTC, as the log has it. */
  time: string;
  band: string;
  mode: string;
  cls: "PH" | "CW" | "DG";
  dxcc: number | null;
  /** Continent: NA, SA, EU, AF, AS, OC or AN. */
  cont: string;
  /** CQ zone, 0 if not known. */
  cqz: number;
  /** WPX prefix. */
  prefix: string;
  /** The station's grid locator as logged, any length. */
  grid: string;
  /** Who has confirmed it. */
  confirmed: readonly Source[];
}

/** Something an award counts once: a country, a zone, a continent, a prefix, a grid square. */
export interface Unit {
  id: string;
  name: string;
  /** A short label before the name, such as a country's prefix. */
  tag?: string;
}

export interface AwardDef {
  id: string;
  name: string;
  sponsor: string;
  rulesUrl: string;
  /** What a unit is called: "zone", "country". */
  unitName: string;
  unitsName: string;
  /** What a contact counts for, or null if it doesn't. */
  unitOf(c: AwardContact): string | null;
  /** Every unit there is, where the list is fixed; none where it's open-ended (prefixes, grids). */
  units?: Unit[];
  /** A unit's name where there's no list to look it up in. */
  nameOf?(id: string): string;
  /** The bands shown in the grid. */
  bands: string[];
  /** Counted separately on each band (VUCC): no "any band" total. */
  perBand?: boolean;
  /** Counted by mode class (Phone, CW, Data) as well as mixed. */
  byMode: boolean;
  /** The award's levels, lowest first, for a mode and (for a per-band award) a band. None for a report. */
  levels(mode: ModeKey, band: string): number[];
  /** The confirmations the sponsor accepts. */
  sources: Source[];
}

/** 0 not worked, 1 worked, 2 confirmed. */
export type Cell = 0 | 1 | 2;

export interface UnitTally {
  /** Best on any band, and on each band. */
  any: Cell;
  bands: Map<string, Cell>;
  /** The first contact that counted, and the first confirmed one (the one to claim). */
  first: AwardContact;
  proof: AwardContact | null;
  /** The first confirmed contact on each band. */
  bandProof: Map<string, AwardContact>;
}

export interface TallyOptions {
  mode: ModeKey;
  /** One mode within the class (FT8), or "" for any. */
  specific?: string;
  sources: readonly Source[];
}

/** Each unit's best, from the contacts that match the mode. Contacts are taken in time order. */
export function tally(def: AwardDef, contacts: readonly AwardContact[], opts: TallyOptions): Map<string, UnitTally> {
  const out = new Map<string, UnitTally>();
  const valid = def.units ? new Set(def.units.map((u) => u.id)) : null;
  const sorted = [...contacts].sort((a, b) => (a.time < b.time ? -1 : a.time > b.time ? 1 : 0));
  for (const c of sorted) {
    if (opts.mode !== "all" && c.cls !== opts.mode) continue;
    if (opts.specific && c.mode.toUpperCase() !== opts.specific) continue;
    const id = def.unitOf(c);
    if (id == null || (valid && !valid.has(id))) continue;
    const confirmed = c.confirmed.some((s) => opts.sources.includes(s));
    const cell: Cell = confirmed ? 2 : 1;
    let t = out.get(id);
    if (!t) out.set(id, (t = { any: 0, bands: new Map(), first: c, proof: null, bandProof: new Map() }));
    if (cell > t.any) t.any = cell;
    if ((t.bands.get(c.band) ?? 0) < cell) t.bands.set(c.band, cell);
    if (confirmed) {
      t.proof ??= c;
      if (!t.bandProof.has(c.band)) t.bandProof.set(c.band, c);
    }
  }
  return out;
}

/** A unit's best on a band, or on any band with "". */
export function cellOf(t: UnitTally | undefined, band = ""): Cell {
  if (!t) return 0;
  return band ? (t.bands.get(band) ?? 0) : t.any;
}

export interface Progress {
  worked: number;
  confirmed: number;
  /** The next level not yet reached by confirmed units, or null when they're all reached (or it's a report). */
  next: number | null;
  /** The highest level reached. */
  reached: number | null;
}

/** How many units are worked and confirmed (on a band, for a per-band award), and the next level. */
export function progress(def: AwardDef, tallies: Map<string, UnitTally>, mode: ModeKey, band = ""): Progress {
  let worked = 0;
  let confirmed = 0;
  for (const t of tallies.values()) {
    const c = cellOf(t, band);
    if (c >= 1) worked++;
    if (c === 2) confirmed++;
  }
  const levels = def.levels(mode, band);
  const next = levels.find((l) => l > confirmed) ?? null;
  const reached = [...levels].reverse().find((l) => l <= confirmed) ?? null;
  return { worked, confirmed, next, reached };
}

/** Steps from `from` up to `to`, then on in bigger steps: the endorsements most awards give. */
function steps(start: number, ...runs: [step: number, upTo: number][]): number[] {
  const out = [start];
  let n = start;
  for (const [step, upTo] of runs) {
    while (n + step <= upTo) out.push((n += step));
  }
  return out;
}

/** The 4-character grid square of a locator, or "" if it isn't one. */
export function gridSquare(locator: string): string {
  const g = locator.trim().toUpperCase().slice(0, 4);
  return /^[A-R]{2}[0-9]{2}$/.test(g) ? g : "";
}

const HF = ["160m", "80m", "40m", "30m", "20m", "17m", "15m", "12m", "10m"];
const HF_6 = [...HF, "6m"];
const VUCC_BANDS = ["6m", "2m", "1.25m", "70cm", "33cm", "23cm", "2.3G", "3.4G", "5.7G", "10G"];
/** VUCC's first level on each band, and the step its endorsements go up by. */
const VUCC_LEVELS: Record<string, [number, number]> = {
  "6m": [100, 25],
  "2m": [100, 25],
  "1.25m": [50, 10],
  "70cm": [50, 10],
  "33cm": [25, 5],
  "23cm": [25, 5],
  "2.3G": [10, 5],
  "3.4G": [10, 5],
  "5.7G": [10, 5],
  "10G": [10, 5],
};

const CONTINENTS: Unit[] = [
  { id: "NA", name: "North America" },
  { id: "SA", name: "South America" },
  { id: "EU", name: "Europe" },
  { id: "AF", name: "Africa" },
  { id: "AS", name: "Asia" },
  { id: "OC", name: "Oceania" },
];

/** The awards, given the current DXCC entities (from the country file). */
export function awardDefs(entities: readonly { dxcc: number; name: string; prefix: string }[]): AwardDef[] {
  const dxccUnits = entities.map((e) => ({ id: String(e.dxcc), name: e.name, tag: e.prefix }));
  return [
    {
      id: "dxcc",
      name: "DXCC",
      sponsor: "ARRL",
      rulesUrl: "https://www.arrl.org/dxcc-rules",
      unitName: "country",
      unitsName: "countries",
      unitOf: (c) => (c.dxcc != null ? String(c.dxcc) : null),
      units: dxccUnits,
      bands: HF_6,
      byMode: true,
      levels: () => {
        const top = dxccUnits.length;
        return [...steps(100, [50, 250], [25, 300], [5, top - 9]), ...(top > 9 ? [top - 9, top] : [])].filter(
          (n, i, a) => a.indexOf(n) === i,
        );
      },
      sources: ["lotw", "card"],
    },
    {
      id: "waz",
      name: "Worked All Zones",
      sponsor: "CQ",
      rulesUrl: "https://cq-amateur-radio.com/cq_awards/cq_waz_awards/index_cq_waz_award.html",
      unitName: "zone",
      unitsName: "zones",
      unitOf: (c) => (c.cqz >= 1 && c.cqz <= 40 ? String(c.cqz) : null),
      units: Array.from({ length: 40 }, (_, i) => ({ id: String(i + 1), name: `CQ zone ${i + 1}` })),
      bands: HF_6,
      byMode: true,
      levels: () => [40],
      sources: ["lotw", "card"],
    },
    {
      id: "wac",
      name: "Worked All Continents",
      sponsor: "IARU",
      rulesUrl: "https://www.iaru.org/on-the-air/wac-award/",
      unitName: "continent",
      unitsName: "continents",
      unitOf: (c) => c.cont || null,
      units: CONTINENTS,
      bands: [...HF_6, "2m"],
      byMode: true,
      levels: () => [6],
      sources: ["lotw", "card"],
    },
    {
      id: "wpx",
      name: "WPX",
      sponsor: "CQ",
      rulesUrl: "https://cq-amateur-radio.com/cq_awards/cq_wpx_awards/index_cq_wpx_award.html",
      unitName: "prefix",
      unitsName: "prefixes",
      unitOf: (c) => c.prefix || null,
      nameOf: (id) => id,
      bands: HF_6,
      byMode: true,
      levels: (mode) => steps(mode === "all" ? 400 : 300, [50, 1000], [100, 5000]),
      sources: ["lotw", "card"],
    },
    {
      id: "vucc",
      name: "VUCC",
      sponsor: "ARRL",
      rulesUrl: "https://www.arrl.org/vucc",
      unitName: "grid square",
      unitsName: "grid squares",
      unitOf: (c) => gridSquare(c.grid) || null,
      nameOf: (id) => id,
      bands: VUCC_BANDS,
      perBand: true,
      byMode: false,
      levels: (_mode, band) => {
        const l = VUCC_LEVELS[band];
        return l ? steps(l[0], [l[1], l[0] * 20]) : [];
      },
      sources: ["lotw", "card"],
    },
    {
      id: "grids",
      name: "Grid squares",
      sponsor: "Report",
      rulesUrl: "",
      unitName: "grid square",
      unitsName: "grid squares",
      unitOf: (c) => gridSquare(c.grid) || null,
      nameOf: (id) => id,
      bands: [...HF_6, "2m", "70cm"],
      byMode: true,
      levels: () => [],
      sources: ["lotw", "card", "eqsl", "qrz"],
    },
  ];
}

/** The units to list: the award's own, or for an open-ended one, those in the tally, in order. */
export function unitsOf(def: AwardDef, tallies: Map<string, UnitTally>): Unit[] {
  if (def.units) return def.units;
  return [...tallies.keys()].sort().map((id) => ({ id, name: def.nameOf?.(id) ?? id }));
}

/** One line of a claim: a confirmed unit and the contact that confirms it. */
export interface Claim {
  unit: Unit;
  contact: AwardContact;
  /** Which of the accepted confirmations it has. */
  by: Source[];
}

/** The confirmed units and the contact to claim each with: on a band, or the first on any band. */
export function claims(def: AwardDef, tallies: Map<string, UnitTally>, sources: readonly Source[], band = ""): Claim[] {
  const out: Claim[] = [];
  for (const unit of unitsOf(def, tallies)) {
    const t = tallies.get(unit.id);
    const contact = band ? t?.bandProof.get(band) : t?.proof;
    if (contact) out.push({ unit, contact, by: contact.confirmed.filter((s) => sources.includes(s)) });
  }
  return out;
}

/** A claim list as CSV, for a spreadsheet or an award application. */
export function claimsCsv(def: AwardDef, list: readonly Claim[]): string {
  const cell = (s: string) => (/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);
  const names = Object.fromEntries(SOURCES.map((s) => [s.id, s.name]));
  const lines = [[def.unitName[0].toUpperCase() + def.unitName.slice(1), "Name", "Call", "Date", "Time", "Band", "Mode", "Confirmed by"]];
  for (const c of list) {
    const [date, time] = [c.contact.time.slice(0, 10), c.contact.time.slice(11, 16)];
    lines.push([c.unit.tag ?? c.unit.id, c.unit.name, c.contact.call, date, time, c.contact.band, c.contact.mode, c.by.map((s) => names[s]).join(" + ")]);
  }
  return lines.map((l) => l.map(cell).join(",")).join("\n") + "\n";
}
