// A new version's release notes, for the window that shows them before it's installed. The notes are the
// release's Markdown (from the changelog): this reads the little of it they use, as plain parts to draw,
// so nothing in them is ever run or injected as HTML.

/** A run of text: plain, bold, code, or a link (https only). */
export type Inline = { kind: "text" | "bold" | "code"; text: string } | { kind: "link"; text: string; href: string };

/** A heading, a list item or a paragraph. */
export type Block = { kind: "heading"; level: number; parts: Inline[] } | { kind: "item"; parts: Inline[] } | { kind: "para"; parts: Inline[] };

/** The text of a line, as runs of plain, **bold**, `code` and [link](https://…). */
export function inline(text: string): Inline[] {
  const out: Inline[] = [];
  const re = /\*\*(.+?)\*\*|`([^`]+)`|\[([^\]]+)\]\((https:\/\/[^)\s]+)\)/g;
  let at = 0;
  for (let m; (m = re.exec(text)); ) {
    if (m.index > at) out.push({ kind: "text", text: text.slice(at, m.index) });
    if (m[1] != null) out.push({ kind: "bold", text: m[1].replace(/\*\*/g, "") });
    else if (m[2] != null) out.push({ kind: "code", text: m[2] });
    else out.push({ kind: "link", text: m[3], href: m[4] });
    at = re.lastIndex;
  }
  if (at < text.length) out.push({ kind: "text", text: text.slice(at) });
  return out;
}

/** The notes worth reading in the app: what's new (the download table and install tips are for the web page). */
export function releaseNotes(markdown: string | undefined | null): Block[] {
  let text = (markdown ?? "").replace(/\r\n/g, "\n");
  // From "What's new" on, when there is one: the install section before it is about downloading.
  const whatsNew = text.search(/^#{2,3} What's new/m);
  if (whatsNew >= 0) text = text.slice(text.indexOf("\n", whatsNew) + 1);
  const blocks: Block[] = [];
  let para: string[] = [];
  const endPara = () => {
    if (para.length) blocks.push({ kind: "para", parts: inline(para.join(" ")) });
    para = [];
  };
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    const heading = /^(#{1,6})\s+(.*)$/.exec(line);
    const item = /^[-*]\s+(.*)$/.exec(line);
    if (!line || line.startsWith("|")) {
      endPara();
    } else if (heading) {
      endPara();
      blocks.push({ kind: "heading", level: heading[1].length, parts: inline(heading[2]) });
    } else if (item) {
      endPara();
      blocks.push({ kind: "item", parts: inline(item[1]) });
    } else if (raw.startsWith("  ") && blocks.at(-1)?.kind === "item" && !para.length) {
      // A list item carried on to the next line.
      const last = blocks.at(-1)!;
      last.parts = inline(plain(last.parts) + " " + line);
    } else {
      para.push(line);
    }
  }
  endPara();
  return blocks;
}

/** Runs back into their Markdown, to add a carried-on line to them. */
function plain(parts: Inline[]): string {
  return parts
    .map((p) => (p.kind === "bold" ? `**${p.text}**` : p.kind === "code" ? `\`${p.text}\`` : p.kind === "link" ? `[${p.text}](${p.href})` : p.text))
    .join("");
}
