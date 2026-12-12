// Sunrise and sunset at a park, worked out offline: `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { nextSunTimes } from "../src/lib/sun.ts";

test("Georges River National Park: sunset and sunrise as published, to a few minutes", () => {
  // Sydney, 12 December: sunset about 19:59 AEDT (08:59 UTC), sunrise about 05:39 AEDT (18:39 UTC the day before).
  const noon = new Date("2026-12-12T01:00:00Z"); // 12:00 AEDT
  const t = nextSunTimes(-33.9852, 151.005, noon);
  assert.equal(t.up, true);
  const near = (d: Date | null, iso: string) => Math.abs(d!.getTime() - new Date(iso).getTime()) <= 6 * 60_000;
  assert.ok(near(t.set, "2026-12-12T08:59:00Z"), `set ${t.set?.toISOString()}`);
  assert.ok(near(t.rise, "2026-12-12T18:40:00Z"), `rise ${t.rise?.toISOString()}`);
});
