// The awards engine: `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { awardDefs, claims, claimsCsv, gridSquare, progress, tally, unitsOf, wasState, type AwardContact, type Source } from "../src/lib/awards.ts";

const ENTITIES = [
  { dxcc: 150, name: "Australia", prefix: "VK" },
  { dxcc: 339, name: "Japan", prefix: "JA" },
  { dxcc: 291, name: "United States", prefix: "K" },
];
const defs = awardDefs(ENTITIES);
const award = (id: string) => defs.find((d) => d.id === id)!;

let minute = 0;
function qso(call: string, over: Partial<AwardContact> = {}): AwardContact {
  minute++;
  return {
    call,
    time: `2026-01-01T${String(Math.floor(minute / 60)).padStart(2, "0")}:${String(minute % 60).padStart(2, "0")}:00Z`,
    band: "20m",
    mode: "SSB",
    cls: "PH",
    dxcc: null,
    cont: "",
    cqz: 0,
    prefix: "",
    grid: "",
    state: "",
    iota: "",
    confirmed: [],
    ...over,
  };
}
const LOTW_CARD: Source[] = ["lotw", "card"];

test("a unit is worked, then confirmed by a source the award accepts", () => {
  const waz = award("waz");
  const t = tally(waz, [qso("JA1AA", { cqz: 25 }), qso("JA1BB", { cqz: 25, confirmed: ["eqsl"] }), qso("VK6AA", { cqz: 29, confirmed: ["lotw"] })], {
    mode: "all",
    sources: LOTW_CARD,
  });
  assert.equal(t.get("25")!.any, 1, "eQSL doesn't count for WAZ");
  assert.equal(t.get("29")!.any, 2);
  assert.deepEqual(progress(waz, t, "all"), { worked: 2, confirmed: 1, next: 40, reached: null });
});

test("mode classes and one mode within a class narrow the tally", () => {
  const wac = award("wac");
  const contacts = [qso("JA1AA", { cont: "AS", cls: "CW", mode: "CW" }), qso("K1AA", { cont: "NA", cls: "DG", mode: "FT8" }), qso("W1AA", { cont: "NA", cls: "DG", mode: "RTTY" })];
  assert.deepEqual([...tally(wac, contacts, { mode: "DG", sources: LOTW_CARD }).keys()], ["NA"]);
  assert.equal(tally(wac, contacts, { mode: "DG", specific: "RTTY", sources: LOTW_CARD }).get("NA")!.first.call, "W1AA");
  assert.equal(tally(wac, [qso("KC4AA", { cont: "AN" })], { mode: "all", sources: LOTW_CARD }).size, 0, "Antarctica isn't one of WAC's six");
});

test("the contact to claim is the first confirmed one, on any band or on each", () => {
  const dxcc = award("dxcc");
  const contacts = [
    qso("JA1AA", { dxcc: 339, band: "40m" }),
    qso("JA1BB", { dxcc: 339, band: "20m", confirmed: ["card"] }),
    qso("JA1CC", { dxcc: 339, band: "40m", confirmed: ["lotw", "qrz"] }),
    qso("XX1XX", { dxcc: 999 }),
  ];
  const t = tally(dxcc, contacts, { mode: "all", sources: LOTW_CARD });
  assert.equal(t.has("999"), false, "only current entities count");
  assert.equal(t.get("339")!.first.call, "JA1AA");
  assert.deepEqual(claims(dxcc, t, LOTW_CARD).map((c) => [c.unit.name, c.contact.call, c.by]), [["Japan", "JA1BB", ["card"]]]);
  assert.deepEqual(claims(dxcc, t, LOTW_CARD, "40m").map((c) => [c.contact.call, c.by]), [["JA1CC", ["lotw"]]]);
});

test("levels: DXCC's endorsements and Honor Roll, WPX by mode, VUCC by band", () => {
  const levels = award("dxcc").levels("all", "");
  assert.deepEqual(levels.slice(0, 5), [100, 150, 200, 250, 275]);
  assert.equal(award("wpx").levels("all", "")[0], 400);
  assert.equal(award("wpx").levels("CW", "")[0], 300);
  assert.deepEqual(award("vucc").levels("all", "6m").slice(0, 3), [100, 125, 150]);
  assert.deepEqual(award("vucc").levels("all", "20m"), []);
  assert.equal(progress(award("grids"), new Map(), "all").next, null, "a report has no levels");
});

test("VUCC counts each 4-character grid square once on each band", () => {
  const vucc = award("vucc");
  const t = tally(vucc, [qso("VK2AA", { band: "6m", grid: "QF56od" }), qso("VK2BB", { band: "6m", grid: "qf56" }), qso("VK3AA", { band: "2m", grid: "QF22", confirmed: ["lotw"] }), qso("VK4AA", { band: "6m", grid: "Q5" })], {
    mode: "all",
    sources: LOTW_CARD,
  });
  assert.deepEqual([...t.keys()], ["QF56", "QF22"]);
  assert.deepEqual(progress(vucc, t, "all", "6m"), { worked: 1, confirmed: 0, next: 100, reached: null });
  assert.equal(progress(vucc, t, "all", "2m").confirmed, 1);
  assert.equal(gridSquare("RR99xx"), "RR99");
  assert.equal(gridSquare("SS00"), "");
});

test("open-ended awards list what's been worked, in order", () => {
  const wpx = award("wpx");
  const t = tally(wpx, [qso("VK3AA", { prefix: "VK3" }), qso("JA1AA", { prefix: "JA1" })], { mode: "all", sources: LOTW_CARD });
  assert.deepEqual(unitsOf(wpx, t).map((u) => u.id), ["JA1", "VK3"]);
});

test("a claim list as CSV", () => {
  const dxcc = award("dxcc");
  const t = tally(dxcc, [qso("VK2AA", { dxcc: 150, confirmed: ["lotw", "card"] })], { mode: "all", sources: LOTW_CARD });
  const csv = claimsCsv(dxcc, claims(dxcc, t, LOTW_CARD));
  assert.equal(csv.split("\n")[0], "Country,Name,Call,Date,Time,Band,Mode,Confirmed by");
  assert.match(csv.split("\n")[1], /^VK,Australia,VK2AA,2026-01-01,\d\d:\d\d,20m,SSB,LoTW \+ QSL card$/);
});

test("WAS: Alaska and Hawaii by their entity, the rest by the contact's state, DC for Maryland", () => {
  assert.equal(wasState(qso("KL7AA", { dxcc: 6 })), "AK");
  assert.equal(wasState(qso("KH6AA", { dxcc: 110 })), "HI");
  assert.equal(wasState(qso("W1AW", { dxcc: 291, state: "CT" })), "CT");
  assert.equal(wasState(qso("K3AA", { dxcc: 291, state: "DC" })), "MD");
  assert.equal(wasState(qso("W1AA", { dxcc: 291 })), null, "no state, no credit");
  assert.equal(wasState(qso("W1AA", { dxcc: 291, state: "AK" })), null, "Alaska counts by its own entity");
  assert.equal(wasState(qso("VE3AA", { dxcc: 1, state: "ON" })), null);
  assert.equal(award("was").units!.length, 50);
});

test("IOTA counts island groups, confirmed by card to start with", () => {
  const iota = award("iota");
  const t = tally(iota, [qso("VK9AA", { iota: "OC-005", confirmed: ["lotw"] }), qso("VK4AA", { iota: "OC-006", confirmed: ["card"] }), qso("VK2AA")], {
    mode: "all",
    sources: iota.sources,
  });
  assert.deepEqual([...t.keys()].sort(), ["OC-005", "OC-006"]);
  assert.deepEqual(progress(iota, t, "all"), { worked: 2, confirmed: 1, next: 100, reached: null });
});

test("DX Marathon: countries and zones worked in one year, no confirmation needed", () => {
  const m = award("marathon");
  const contacts = [
    qso("JA1AA", { dxcc: 339, cqz: 25, time: "2026-03-01T00:00:00Z" }),
    qso("JA2AA", { dxcc: 339, cqz: 25, time: "2026-04-01T00:00:00Z" }),
    qso("VK6AA", { dxcc: 150, cqz: 29, time: "2026-05-01T00:00:00Z" }),
    qso("K1AA", { dxcc: 291, cqz: 5, time: "2025-12-31T23:59:00Z" }),
  ];
  const t = tally(m, contacts, { mode: "all", sources: [], year: 2026 });
  assert.deepEqual([...t.keys()].sort(), ["C150", "C339", "Z25", "Z29"]);
  assert.deepEqual(progress(m, t, "all"), { worked: 4, confirmed: 4, next: null, reached: null });
  assert.equal(tally(m, contacts, { mode: "all", sources: [], year: 2025 }).size, 2);
});

test("DX Marathon: WAE's own countries (Sicily, Shetland, the VIC) count apart from their parent", () => {
  const withWae = awardDefs([...ENTITIES, { dxcc: 248, name: "Italy", prefix: "I" }, { dxcc: 206, name: "Austria", prefix: "OE" }], {
    wae: [
      { name: "Sicily", prefix: "IT9" },
      { name: "Vienna Intl Ctr", prefix: "4U1V" },
    ],
  });
  const m = withWae.find((d) => d.id === "marathon")!;
  const contacts = [
    qso("I1AA", { dxcc: 248, cqz: 15, time: "2026-03-01T00:00:00Z" }),
    qso("IT9ZIR", { dxcc: 248, wae: "Sicily", cqz: 15, time: "2026-03-02T00:00:00Z" }),
    qso("4U1A", { dxcc: 206, wae: "Vienna Intl Ctr", cqz: 15, time: "2026-03-03T00:00:00Z" }),
  ];
  const t = tally(m, contacts, { mode: "all", sources: [], year: 2026 });
  // Italy, Sicily and the VIC: three countries (Austria itself not worked), and zone 15.
  assert.deepEqual([...t.keys()].sort(), ["C248", "WSicily", "WVienna Intl Ctr", "Z15"]);
  assert.equal(m.units!.find((u) => u.id === "WSicily")?.tag, "IT9");
  // DXCC still counts Sicily as Italy.
  const dxcc = withWae.find((d) => d.id === "dxcc")!;
  assert.deepEqual([...tally(dxcc, contacts, { mode: "all", sources: [], year: null }).keys()].sort(), ["206", "248"]);
});

test("DX Marathon: a UK call with no regional letter is England, wherever it is", () => {
  const m = award("marathon");
  const units = (call: string, dxcc: number, wae = "") => m.unitOf(qso(call, { dxcc, wae, cqz: 14 })) as string[];
  assert.deepEqual(units("G0FBJ", 279, "Shetland Islands"), ["C223", "Z14"], "in Shetland by the country file, England by the Marathon");
  assert.deepEqual(units("M3QRS", 294), ["C223", "Z14"]);
  assert.deepEqual(units("2E0ABC/P", 279), ["C223", "Z14"]);
  assert.deepEqual(units("GM4ABC", 279), ["C279", "Z14"], "a regional letter: Scotland");
  assert.deepEqual(units("MM0VIK", 279, "Shetland Islands"), ["WShetland Islands", "Z14"]);
  assert.deepEqual(units("GM/G0ABC", 279), ["C279", "Z14"], "a regional prefix before it");
  assert.deepEqual(units("GB2UFW", 279, "Shetland Islands"), ["WShetland Islands", "Z14"], "a special call, as the checker's Shetland list has it");
});

test("DX Marathon Challenge: each country and zone again on each of 80 to 10 m", () => {
  const c = award("marathonchallenge");
  assert.ok(c.perBand && c.yearly && c.workedOnly);
  const contacts = [
    qso("JA1AA", { dxcc: 339, cqz: 25, band: "20m", time: "2026-03-01T00:00:00Z" }),
    qso("JA2AA", { dxcc: 339, cqz: 25, band: "40m", time: "2026-03-02T00:00:00Z" }),
    qso("JA3AA", { dxcc: 339, cqz: 25, band: "6m", time: "2026-03-03T00:00:00Z" }), // not a Challenge band
  ];
  const t = tally(c, contacts, { mode: "all", sources: [], year: 2026 });
  const onBand = (b: string) => [...t.entries()].filter(([, u]) => (u.bands.get(b) ?? 0) > 0).map(([id]) => id).sort();
  assert.deepEqual(onBand("20m"), ["C339", "Z25"]);
  assert.deepEqual(onBand("40m"), ["C339", "Z25"]);
  assert.deepEqual(onBand("6m"), []);
});

test("Any award counted for one year, or one continent", () => {
  const d = award("dxcc");
  const contacts = [
    qso("JA1AA", { dxcc: 339, cont: "AS", time: "2025-03-01T00:00:00Z" }),
    qso("K1AA", { dxcc: 291, cont: "NA", time: "2026-04-01T00:00:00Z" }),
    qso("VK2AA", { dxcc: 150, cont: "OC", time: "2025-05-01T00:00:00Z" }),
  ];
  const keys = (o: { year?: number | null; cont?: string }) =>
    [...tally(d, contacts, { mode: "all", sources: d.sources, ...o }).keys()].sort();
  assert.deepEqual(keys({}), ["150", "291", "339"]);
  assert.deepEqual(keys({ year: null }), ["150", "291", "339"]);
  assert.deepEqual(keys({ year: 2025 }), ["150", "339"]);
  assert.deepEqual(keys({ cont: "NA" }), ["291"]);
  assert.deepEqual(keys({ year: 2025, cont: "OC" }), ["150"]);
});

test("POTA and WWFF parks hunted: worked is enough, each program its own", () => {
  const pota = award("potahunter");
  const wwff = award("wwffhunter");
  const contacts = [qso("VK2AAA", { parks: ["AU-1961", "VKFF-0195"] }), qso("VK3BBB", { parks: ["AU-0001"] }), qso("VK4CCC")];
  assert.deepEqual([...tally(pota, contacts, { mode: "all", sources: [] }).keys()].sort(), ["AU-0001", "AU-1961"]);
  assert.deepEqual([...tally(wwff, contacts, { mode: "all", sources: [] }).keys()], ["VKFF-0195"]);
  assert.deepEqual(progress(pota, tally(pota, contacts, { mode: "all", sources: [] }), "all"), { worked: 2, confirmed: 2, next: 10, reached: null });
});

test("WIA: Worked All VK Call Areas counts contacts, bands and areas in each", () => {
  const vk = awardDefs(ENTITIES, { vk: true }).find((d) => d.id === "wiawavkcahf")!;
  const world = awardDefs(ENTITIES, { vk: false }).find((d) => d.id === "wiawavkcahf")!;
  // Ten VK2 stations, on 40m, 20m and 15m, confirmed: VK2 is done for a VK applicant.
  const bands = ["40m", "20m", "15m"];
  const vk2 = Array.from({ length: 10 }, (_, i) => qso(`VK2A${String.fromCharCode(65 + i)}`, { dxcc: 150, band: bands[i % 3], confirmed: ["lotw"] }));
  const t = tally(vk, vk2, { mode: "all", sources: ["lotw", "card"] });
  assert.equal(t.get("VK2")!.any, 2);
  // Nine is short: 9/10.
  const short = tally(vk, vk2.slice(0, 9), { mode: "all", sources: ["lotw", "card"] }).get("VK2")!;
  assert.equal(short.any, 0);
  assert.equal(short.short, "9/10");
  // From overseas, three VK2 contacts are enough.
  assert.equal(tally(world, vk2.slice(0, 3), { mode: "all", sources: ["lotw", "card"] }).get("VK2")!.any, 2);
  // Not on HF, or not a VK call: not counted.
  assert.equal(tally(vk, [qso("VK2ZZ", { dxcc: 150, band: "2m" }), qso("ZL2AA", { dxcc: 170 })], { mode: "all", sources: [] }).size, 0);
});

test("WIA: Grid Square counts HF together, and Islands of Australia only the listed groups", () => {
  const grid = awardDefs(ENTITIES, {}).find((d) => d.id === "wiagrid")!;
  const t = tally(grid, [qso("JA1AA", { grid: "PM95", band: "20m" }), qso("W1AW", { grid: "FN31", band: "40m" }), qso("VK3AA", { grid: "QF22", band: "2m" })], { mode: "all", sources: [], sorted: false });
  assert.deepEqual([...t.keys()].sort(), ["FN31", "PM95", "QF22"]);
  assert.equal(progress(grid, t, "all", "HF").worked, 2);
  assert.equal(progress(grid, t, "all", "HF").next, 100);
  assert.equal(progress(grid, t, "all", "2m").next, 30);
  const islands = awardDefs(ENTITIES, {}).find((d) => d.id === "wiaislands")!;
  const it = tally(islands, [qso("VK4AA", { iota: "OC-137" }), qso("ZL1AA", { iota: "OC-036" }), qso("KC4AAA", { iota: "AN-016" }), qso("VK0XX", { iota: "AN-016" })], { mode: "all", sources: [] });
  assert.deepEqual([...it.keys()].sort(), ["AN-016", "OC-137"], "AN-016 only from a VK, AX or VI call");
});

test("WIA: an eQSL counts only from an Authenticity Guaranteed station", () => {
  const wia = award("wiadxcc");
  const dxcc = award("dxcc");
  const contacts = [qso("JA1AA", { dxcc: 339, confirmed: ["eqsl"], eqslAg: true }), qso("W1AW", { dxcc: 291, confirmed: ["eqsl"] })];
  const t = tally(wia, contacts, { mode: "all", sources: wia.sources });
  assert.equal(t.get("339")!.any, 2);
  assert.equal(t.get("291")!.any, 1, "not AG: worked only");
  assert.deepEqual(claims(wia, t, wia.sources).map((c) => [c.unit.id, c.by]), [["339", ["eqsl"]]]);
  // ARRL's DXCC doesn't take eQSL at all.
  assert.equal(tally(dxcc, contacts, { mode: "all", sources: dxcc.sources }).get("339")!.any, 1);
});
