import type { QsoRow } from "./api";

/** What's been worked in a log, for marking spots and the like. */
export interface LogIndex {
  /** Callsigns, as logged. */
  calls: Set<string>;
  /** Countries (DXCC numbers). */
  dxcc: Set<number>;
  /** Countries on bands, as `${dxcc}|${band}`. */
  dxccBand: Set<string>;
}

const cache = new WeakMap<readonly QsoRow[], LogIndex>();

/**
 * The index of a log's rows, made once per version of the log however many panels ask: a log
 * that changes is a new array, so the old index is simply not found again.
 */
export function logIndex(qsos: readonly QsoRow[]): LogIndex {
  let ix = cache.get(qsos);
  if (ix) return ix;
  ix = { calls: new Set(), dxcc: new Set(), dxccBand: new Set() };
  for (const q of qsos) {
    ix.calls.add(q.call);
    if (q.dxcc != null) {
      ix.dxcc.add(q.dxcc);
      ix.dxccBand.add(`${q.dxcc}|${q.band}`);
    }
  }
  cache.set(qsos, ix);
  return ix;
}
