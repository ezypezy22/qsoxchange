import type { ContestDef } from "./api";

/** Hints for the exchange you send, by the contest's number rules. */
export const sentHint: Record<string, string> = {
  cq_zone: "CQ zone, 1 to 40",
  arrl_dx: "State, or power",
  sweepstakes: "A 72 CT",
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
    case "sweepstakes":
      return /^[QABUMS] \d{2} [A-Z]{2,3}$/.test(v)
        ? null
        : "Enter your precedence, check and section, like A 72 CT.";
    default:
      return (contest.number_list ? /^[A-Za-z0-9]+$/ : /^\d+$/).test(v) ? null : `Enter your ${label} to send.`;
  }
}
