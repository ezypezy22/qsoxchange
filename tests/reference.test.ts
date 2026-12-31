import { test } from "node:test";
import assert from "node:assert/strict";
import { sentNumberProblem } from "../src/lib/exchange.ts";

test("WW PMC: your city's reference, or your CQ zone", () => {
  const pmc = {
    number_rules: "reference",
    number_label: "PMC ref or CQ zone",
    references: { codes: ["LJA", "BER", "TOK"], item: "PMC reference" },
  } as Parameters<typeof sentNumberProblem>[0];
  assert.equal(sentNumberProblem(pmc, "lja"), null);
  assert.equal(sentNumberProblem(pmc, "BER"), null);
  assert.equal(sentNumberProblem(pmc, "30"), null, "a NONPMC station's zone");
  assert.match(sentNumberProblem(pmc, "XYZ") ?? "", /PMC reference \(like LJA\).*CQ zone/);
  assert.match(sentNumberProblem(pmc, "41") ?? "", /CQ zone/);
  assert.match(sentNumberProblem(pmc, "") ?? "", /PMC reference/);
});
