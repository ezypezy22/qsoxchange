// The world's land, and which DXCC entity each piece of it is, decoded once from the run-length tables in
// landdata.ts and dxccland.ts: for the world map and the log time-lapse.
import { LAND_BOTTOM, LAND_COLS, LAND_RES, LAND_RUNS, LAND_TOP } from "./landdata";
import { DXCC_COLS, DXCC_RES, DXCC_RUNS, DXCC_TOP } from "./dxccland";

/** Base-128 numbers (the high bit says another byte follows), one after another, from base64. */
function numbers(b64: string): number[] {
  const out: number[] = [];
  try {
    const bytes = Uint8Array.from(atob(b64), (c) => c.charCodeAt(0));
    let i = 0;
    while (i < bytes.length) {
      let n = 0;
      let shift = 0;
      while (i < bytes.length) {
        const b = bytes[i++];
        n |= (b & 127) << shift;
        shift += 7;
        if (!(b & 128)) break;
      }
      out.push(n);
    }
  } catch {
    // Nothing decoded: no land, no entities.
  }
  return out;
}

/** The land as one bit a cell: run lengths alternating sea and land, starting with sea. */
const bits = (() => {
  const cells = LAND_COLS * (LAND_TOP - LAND_BOTTOM) * LAND_RES;
  const out = new Uint8Array((cells >> 3) + 1);
  let pos = 0;
  let land = false;
  for (const n of numbers(LAND_RUNS)) {
    if (land) for (let k = pos; k < pos + n && k < cells; k++) out[k >> 3] |= 1 << (k & 7);
    pos += n;
    land = !land;
  }
  return out;
})();

/** Whether a place (longitude east, latitude north) is land. */
export function isLand(lon: number, lat: number): boolean {
  const col = Math.floor((lon + 180) * LAND_RES);
  const row = Math.floor((LAND_TOP - lat) * LAND_RES);
  if (col < 0 || col >= LAND_COLS || row < 0) return false;
  const k = row * LAND_COLS + col;
  return (((bits[k >> 3] ?? 0) >> (k & 7)) & 1) === 1;
}

/** The DXCC entity of each 0.5° cell (0 for none): runs of (length, entity). */
const cells = (() => {
  const nums = numbers(DXCC_RUNS);
  const out: number[] = [];
  for (let i = 0; i + 1 < nums.length; i += 2) for (let k = 0; k < nums[i]; k++) out.push(nums[i + 1]);
  return Uint16Array.from(out);
})();

/** Entities with land in the table; the others (small islands, the UN and the like) are drawn as dots. */
export const landed: ReadonlySet<number> = new Set(cells);

/** The DXCC entity a place is in, as far as the land table knows; 0 for none. */
export function dxccAt(lon: number, lat: number): number {
  const col = Math.floor((lon + 180) * DXCC_RES);
  const row = Math.floor((DXCC_TOP - lat) * DXCC_RES);
  if (col < 0 || col >= DXCC_COLS || row < 0) return 0;
  return cells[row * DXCC_COLS + col] ?? 0;
}
