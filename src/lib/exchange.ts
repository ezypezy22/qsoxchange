import type { ContestDef } from "./api";

/** Hints for the exchange you send, by the contest's number rules. */
export const sentHint: Record<string, string> = {
  cq_zone: "CQ zone, 1 to 40",
  arrl_dx: "State, or power",
  sweepstakes: "A 72 CT",
  jidx: "Prefecture 01-50, or CQ zone",
  age: "Your age, 2 digits",
  cq160: "State, or CQ zone",
  iaru: "ITU zone, or society",
  arrl10: "State (W/VE/XE only)",
  field_day: "3A CT",
  cwt: "NAME 1234",
  iota: "Your IOTA ref, or empty",
  yudx: "Your county (YU/YT stations only)",
};

/** What's wrong with the exchange you send, if anything. The full lists of states and
 * sections are checked on the received side; here only the shape is. */
export function sentNumberProblem(contest: ContestDef, value: string): string | null {
  const v = value.trim().replace(/\s+/g, " ").toUpperCase();
  const label = contest.number_label.toLowerCase();
  switch (contest.number_rules) {
    case "cq_zone": {
      const z = Number(v);
      return /^\d{1,2}$/.test(v) && z >= 1 && z <= 40 ? null : "Enter your CQ zone, from 1 to 40.";
    }
    case "arrl_dx":
      return /^[A-Z]{2}$/.test(v) || /^\d{1,4}$/.test(v) || v === "KW"
        ? null
        : "Enter your state or province (like CT), or your power in watts if you're outside the 48 states and Canada.";
    case "jidx":
      // A Japanese station sends its prefecture (1 to 50); everyone else their CQ zone (1 to 40).
      return /^\d{1,2}$/.test(v) && Number(v) >= 1 && Number(v) <= 50 ? null : "Enter your CQ zone (or, in Japan, your prefecture number, 1 to 50).";
    case "cq160":
      return /^[A-Z]{2}$/.test(v) || (/^\d{1,2}$/.test(v) && Number(v) >= 1 && Number(v) <= 40)
        ? null
        : "Enter your state or province (like CT) if you're in the 48 states or Canada, otherwise your CQ zone (1 to 40).";
    case "iaru":
      return (/^\d{1,2}$/.test(v) && Number(v) >= 1 && Number(v) <= 90) || /^[A-Z][A-Z0-9]{1,5}$/.test(v)
        ? null
        : "Enter your ITU zone (1 to 90), or your society's abbreviation if you're a headquarters station.";
    case "arrl10":
      // DX stations send a serial number, which is added for them, so there is nothing to enter.
      return v === "" || /^[A-Z]{2,4}$/.test(v) ? null : "Enter your state or province (like CT) if you're in W, VE or Mexico, otherwise leave it empty.";
    case "iota":
      // A world station has no reference to send, so empty is right for it.
      return v === "" || /^(AF|AN|AS|EU|NA|OC|SA)-?\d{3}$/.test(v) ? null : "Enter your IOTA reference, like OC-001, or leave it empty if you are not on an island.";
    case "yudx":
      // Stations outside Serbia send a serial number, which is added for them: nothing to enter. A YU or YT
      // station sends its county, and is told on each contact if it hasn't set one.
      return v === "" || /^[A-Z]{2,3}$/.test(v) ? null : "Enter your county (like SBB) if you are a YU or YT station, otherwise leave it empty.";
    case "field_day":
      return /^\d{1,2}[A-G] [A-Z]{2,3}$/.test(v) ? null : "Enter your class and section, like 3A CT.";
    case "cwt":
      return /^[A-Z-]+ [A-Z0-9]+$/.test(v) ? null : "Enter your name and CWops member number, like BOB 1234.";
    case "age":
      return /^\d{1,2}$/.test(v) ? null : "Enter your age, two digits (00 for a YL).";
    case "sweepstakes":
      return /^[QABUMS] \d{2} [A-Z]{2,3}$/.test(v)
        ? null
        : "Enter your precedence, check and section, like A 72 CT.";
    default:
      return (contest.number_list ? /^[A-Za-z0-9]+$/ : /^\d+$/).test(v) ? null : `Enter your ${label} to send.`;
  }
}
