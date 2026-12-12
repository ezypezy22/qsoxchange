// Park references as the log setup and the activation panel read them: `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { isWwff, parkRefs } from "../src/lib/exchange.ts";

test("park references are tidied as they're logged, so each is counted once", () => {
  assert.deepEqual(parkRefs("VKFF2293"), ["VKFF-2293"]);
  assert.deepEqual(parkRefs("vk0123, vkff-2293"), ["VK-0123", "VKFF-2293"]);
  assert.deepEqual(parkRefs("VK 0123"), ["VK-0123"]);
  assert.deepEqual(parkRefs("9a0001"), ["9A-0001"]);
  assert.deepEqual(parkRefs("K-10050"), ["K-10050"]);
  // Not a reference: kept as typed, for the setup's check to say so.
  assert.deepEqual(parkRefs("nowhere"), ["NOWHERE"]);
});

test("WWFF references are told from POTA parks", () => {
  assert.ok(isWwff("VKFF-2293") && isWwff("KFF-1234"));
  assert.ok(!isWwff("VK-0123") && !isWwff("US-1234"));
});
