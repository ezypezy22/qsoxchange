// A new version's notes, read for the window shown before updating: `npm test`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { inline, releaseNotes } from "../src/lib/releasenotes.ts";

test("bold, code and https links are picked out; anything else stays text", () => {
  assert.deepEqual(inline("**SteppIR** on `COM5`, see [the wiki](https://github.com/x/y/wiki)."), [
    { kind: "bold", text: "SteppIR" },
    { kind: "text", text: " on " },
    { kind: "code", text: "COM5" },
    { kind: "text", text: ", see " },
    { kind: "link", text: "the wiki", href: "https://github.com/x/y/wiki" },
    { kind: "text", text: "." },
  ]);
  // Not https, or HTML: shown as it is, never as a link or markup.
  assert.deepEqual(inline("[x](javascript:alert(1)) <b>hi</b>"), [{ kind: "text", text: "[x](javascript:alert(1)) <b>hi</b>" }]);
});

test("the notes start at What's new, as headings, items and paragraphs", () => {
  const md = `## QSOXchange 26.12.25

### Install

| Your computer | Download |
|---|---|
| **Windows** | \`setup.exe\` |

Windows may show a SmartScreen warning.

### What's new in 26.12.25

#### Added

- **SteppIR antennas.** The SDA 100
  and SDA 2000.
- **Emoji** in the chat.

### Also in this update: 26.12.24

26.12.24 wasn't released on its own.
`;
  const blocks = releaseNotes(md);
  assert.deepEqual(
    blocks.map((b) => b.kind + (b.kind === "heading" ? b.level : "")),
    ["heading4", "item", "item", "heading3", "para"],
  );
  assert.deepEqual(blocks[1], { kind: "item", parts: [{ kind: "bold", text: "SteppIR antennas." }, { kind: "text", text: " The SDA 100 and SDA 2000." }] });
  assert.equal(releaseNotes(undefined).length, 0);
  // Notes without a What's new heading are shown whole.
  assert.equal(releaseNotes("- one\n- two").length, 2);
});
