// ESM, Enter sends messages: what Enter does at each step, as in N1MM+'s table. `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { esmAction, type EsmState } from "../src/lib/esm.ts";

const state = (s: Partial<EsmState>): EsmState => ({ set: "run", callEmpty: false, exchValid: false, exchSent: false, callChanged: false, ...s });

test("Run: CQ, then his call and the exchange, then AGN? until it's all there, then TU and log", () => {
  assert.deepEqual(esmAction(state({ callEmpty: true })).keys, [0], "F1 CQ");
  const first = esmAction(state({}));
  assert.deepEqual([first.keys, first.focus, first.sendsExch, first.log], [[4, 1], "exchange", true, false], "F5 + F2");
  // A valid exchange typed before ours went: still F5 + F2 first.
  assert.deepEqual(esmAction(state({ exchValid: true })).keys, [4, 1]);
  assert.deepEqual(esmAction(state({ exchSent: true })).keys, [7], "F8 AGN?");
  const tu = esmAction(state({ exchSent: true, exchValid: true }));
  assert.deepEqual([tu.keys, tu.log, tu.callFirst], [[2], true, false], "F3 TU and log");
  assert.equal(esmAction(state({ exchSent: true, exchValid: true, callChanged: true })).callFirst, true, "the corrected call with the TU");
});

test("S&P: my call until the exchange is there, then the exchange and log", () => {
  assert.deepEqual(esmAction(state({ set: "sp", callEmpty: true })).keys, [3]);
  const call = esmAction(state({ set: "sp" }));
  assert.deepEqual([call.keys, call.focus, call.log], [[3], "call", false], "F4, the cursor stays on the call");
  const log = esmAction(state({ set: "sp", exchValid: true }));
  assert.deepEqual([log.keys, log.log], [[1], true], "F2 and log");
  assert.deepEqual(esmAction(state({ set: "sp", exchValid: true, exchSent: true })).keys, [], "F2 gone already: just log");
});
