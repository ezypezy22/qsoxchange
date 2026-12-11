// Typed emoticons shown as emoji in the chat: `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { withEmoji } from "../src/lib/emoji.ts";

test("emoticons on their own or at the end of a word become emoji", () => {
  assert.equal(withEmoji("hi :)"), "hi 🙂");
  assert.equal(withEmoji(":D great"), "😄 great");
  assert.equal(withEmoji("steppir support as well:)"), "steppir support as well🙂");
  assert.equal(withEmoji("thanks ;-) 73"), "thanks 😉 73");
  assert.equal(withEmoji("no :( sorry, :P!"), "no 🙁 sorry, 😛!");
  assert.equal(withEmoji("love it <3"), "love it ❤️");
  assert.equal(withEmoji("hmm :/"), "hmm 😕");
});

test("what only looks like one is left alone", () => {
  for (const text of ["https://www.qrz.com/db/VK2YI", "14:00 UTC", "a<3", "QTH:Perth", "5/9 :Dx", "ratio 1:2"]) {
    assert.equal(withEmoji(text), text);
  }
});
