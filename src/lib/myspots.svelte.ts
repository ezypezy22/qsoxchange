// Who's heard you: your activation's spots (POTA's history of each park's, people's and the RBN's skimmers, and
// ParksnPeaks' for the rest), looked at every two minutes, for the field view and a computer's activation tile alike.

import { api, errorText, type ParkSpot } from "$lib/api";

export class MySpots {
  spots = $state<ParkSpot[]>([]);
  error = $state("");
  loaded = $state(false);

  /** Look for `call`'s spots at `refs` now and every two minutes, until the returned stop is called. Call it from an
   * effect keyed by the call and parks as text: the log's view is new with every contact, and a list made from it
   * would ask again after each one. */
  watch(call: string, refs: string[]): () => void {
    if (!call || !refs.length) {
      this.spots = [];
      return () => {};
    }
    let current = true;
    const look = () => {
      if (document.hidden) return;
      api
        .mySpots(call, refs)
        .then((s) => {
          if (!current) return;
          this.spots = s;
          this.error = "";
        })
        .catch((e) => current && (this.error = errorText(e)))
        .finally(() => current && (this.loaded = true));
    };
    look();
    const id = setInterval(look, 120_000);
    return () => {
      current = false;
      clearInterval(id);
    };
  }
}

/** A spot by the RBN's skimmers, not a person. */
export const isRbn = (s: ParkSpot) => s.source.toUpperCase() === "RBN" || /^RBN\b/i.test(s.comments);

/** VK2XYZ/P is VK2XYZ. */
export const baseCall = (c: string) =>
  c.toUpperCase().split("/").sort((a, b) => Number(/\d/.test(b)) - Number(/\d/.test(a)) || b.length - a.length)[0] ?? "";
