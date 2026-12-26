// A skipped update isn't offered again by the quiet checks, and the next one is: `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { offered, skippedVersion, skipVersion, type SkipStore } from "../src/lib/updateskip.ts";

function memory(): SkipStore {
  const m = new Map<string, string>();
  return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => void m.set(k, v) };
}

test("a skipped version isn't offered again, the next one is", () => {
  const s = memory();
  assert.equal(skippedVersion(s), "");
  assert.equal(offered("26.12.42", skippedVersion(s)), true);
  skipVersion("26.12.42", s);
  assert.equal(offered("26.12.42", skippedVersion(s)), false);
  assert.equal(offered("26.12.43", skippedVersion(s)), true);
});

test("with nowhere to keep it, nothing is skipped", () => {
  assert.equal(skippedVersion(null), "");
  skipVersion("26.12.42", null);
  const broken: SkipStore = {
    getItem: () => {
      throw new Error("blocked");
    },
    setItem: () => {
      throw new Error("blocked");
    },
  };
  assert.equal(skippedVersion(broken), "");
  skipVersion("26.12.42", broken);
  assert.equal(offered("", ""), false, "no version, nothing to offer");
});
