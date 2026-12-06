// The pure parts of the front end, run with Node's own test runner: `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { bandOfKhz, parseFreqKhz } from "../src/lib/bands.ts";
import { subsolarPoint, sunPosition } from "../src/lib/sun.ts";
import { turnRound } from "../src/lib/rotatorturn.ts";

test("a typed frequency: kHz, or MHz under 1800", () => {
  for (const [text, khz] of [
    ["14195", 14195],
    ["14195.0", 14195],
    ["14.195", 14195],
    ["14,195", 14195],
    ["14195.", 14195],
    ["144.300", 144300],
    ["1296", 1296000],
    ["1.840", 1840],
    ["1800", 1800],
  ] as const)
    assert.equal(parseFreqKhz(text), khz, text);
});

test("a frequency is a plain number: no hex, exponent, sign or junk", () => {
  for (const text of ["", " ", "abc", "0", "-5", "+5", "1e3", "0x1F", "1 2", "14.1.9", "Infinity", "9".repeat(400)])
    assert.equal(parseFreqKhz(text), null, JSON.stringify(text.slice(0, 20)));
});

test("the band a frequency is on", () => {
  assert.equal(bandOfKhz(14195), "20m");
  assert.equal(bandOfKhz(7300), "40m");
  assert.equal(bandOfKhz(50313), "6m");
  assert.equal(bandOfKhz(1296000), "23cm");
  assert.equal(bandOfKhz(12000), null);
});

test("the sun, against known positions", () => {
  // Sydney, solar noon on the December solstice: high in the north.
  const syd = sunPosition(-33.87, 151.21, new Date("2026-12-21T01:55:00Z"));
  assert.ok(syd.elevation > 79 && syd.elevation < 80.3, `elevation ${syd.elevation}`);
  assert.ok(syd.azimuth < 6 || syd.azimuth > 354, `azimuth ${syd.azimuth}`);
  // London, noon on the June solstice: due south, about 62 degrees up.
  const lon = sunPosition(51.5, -0.12, new Date("2024-06-20T12:01:00Z"));
  assert.ok(Math.abs(lon.azimuth - 180) < 3, `azimuth ${lon.azimuth}`);
  assert.ok(Math.abs(lon.elevation - 61.9) < 0.6, `elevation ${lon.elevation}`);
  // Sydney at 2am: down.
  assert.ok(sunPosition(-33.87, 151.21, new Date("2026-12-20T15:00:00Z")).elevation < 0);
});

test("180 degrees: either way, clockwise or anticlockwise within the travel", () => {
  const t360 = { min: 0, max: 360 };
  const t450 = { min: 0, max: 450 };
  assert.deepEqual(turnRound(296, "auto", t360), { az: 476, exact: false });
  assert.deepEqual(turnRound(116, "cw", t360), { az: 296, exact: true });
  assert.deepEqual(turnRound(296, "ccw", t360), { az: 116, exact: true });
  assert.ok("refused" in turnRound(116, "ccw", t360), "past 0");
  assert.ok("refused" in turnRound(296, "cw", t360), "past 360");
  assert.deepEqual(turnRound(200, "cw", t450), { az: 380, exact: true });
  assert.ok("refused" in turnRound(296, "cw", t450), "past 450");
  assert.deepEqual(turnRound(100, "ccw", { min: -180, max: 180 }), { az: -80, exact: true });
});

test("where the sun is overhead: the tropics at the solstices, and the time of day", () => {
  // The June solstice at noon UTC: over the Tropic of Cancer, near Greenwich.
  const june = subsolarPoint(new Date("2026-06-21T12:00:00Z"));
  assert.ok(Math.abs(june.lat - 23.44) < 0.1);
  assert.ok(Math.abs(june.lon) < 1.5);
  // Early December the sun runs some 9 minutes ahead of the clock, so at noon UTC it's already west of Greenwich.
  const dec = subsolarPoint(new Date("2026-12-06T12:00:00Z"));
  assert.ok(dec.lat < -22 && dec.lat > -23);
  assert.ok(dec.lon < -1.5 && dec.lon > -3);
  // And at midnight UTC, on the other side of the world.
  assert.ok(Math.abs(subsolarPoint(new Date("2026-12-06T00:00:00Z")).lon) > 175);
});

// Every call that brings back log rows has to put back what the backend leaves out (empty fields):
// a row without them stops the log drawing (LoTW's fetch did, with a 500 page).
test("every call returning a log view fills in its rows", async () => {
  const { readFile } = await import("node:fs/promises");
  const api = await readFile(new URL("../src/lib/api.ts", import.meta.url), "utf8");
  const calls = [...api.matchAll(/^\s+(\w+): \([^)]*\) =>\s*\n?\s*(?:invoke|routed)<([^>(]+)>\("(\w+)"[^\n]*(\n\s+\.then[^\n]*)?/gm)];
  const viewTypes = /SyncResult|ImportResult|LogView|view: LogView/;
  const missing = calls.filter((m) => viewTypes.test(m[2]) && !/fillView|fillChanged|fillLogged/.test(m[0])).map((m) => m[3]);
  assert.ok(calls.length > 20, "the API's calls were found");
  assert.deepEqual(missing, []);
});
