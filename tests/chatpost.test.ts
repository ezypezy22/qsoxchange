// A DX cluster spot as a chat message: `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { spotText } from "../src/lib/chatpost.ts";

test("a spot reads as call, frequency, country, comment and who spotted it when", () => {
  const spot = { time: "2026-12-11T07:12:30Z", freq_khz: 14025, call: "VK9XX", spotter: "VK2YI", comment: " CW up 2 ", band: "20m", country: "Norfolk Island" };
  assert.equal(spotText(spot), "VK9XX 14025.0 Norfolk Island · CW up 2 (VK2YI 07:12Z)");
  assert.equal(spotText({ ...spot, comment: "", country: undefined }), "VK9XX 14025.0 (VK2YI 07:12Z)");
});
