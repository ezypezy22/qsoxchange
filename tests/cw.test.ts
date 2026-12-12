// CW messages as they're sent: the macros and the serial number's cut numbers. `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { cwNumber, expandCw } from "../src/lib/cw.ts";

test("a serial number's leading zeros and cut numbers, as N1MM sends them", () => {
  assert.equal(cwNumber("009"), "TT9", "leading zeros are T unless chosen otherwise");
  assert.equal(cwNumber("009", { leading_zeros: "o" }), "OO9");
  assert.equal(cwNumber("009", { leading_zeros: "zero" }), "009");
  assert.equal(cwNumber("009", { leading_zeros: "drop" }), "9");
  assert.equal(cwNumber("090", { cut_numbers: "zero_nine" }), "TNT");
  assert.equal(cwNumber("157", { cut_numbers: "all" }), "AEG");
  assert.equal(cwNumber("1280", { cut_numbers: "all" }), "A2DT", "2, 3, 4 and 6 have no cut");
  assert.equal(cwNumber("000"), "TT0", "all zeros keep one to send");
});

test("the serial number is cut in # and in {EXCH}, and nothing else is", () => {
  const m = { mycall: "VK2YI", call: "JA1ABC", nr: "007", exch: "599 007" };
  assert.equal(expandCw("! {EXCH}", m), "JA1ABC 5NN TT7");
  assert.equal(expandCw("TU #", m, { leading_zeros: "zero" }), "TU 007");
  // A CQ WW zone isn't the serial: it's left as it is.
  assert.equal(expandCw("{EXCH}", { ...m, nr: "", exch: "599 05" }), "5NN 05");
});
