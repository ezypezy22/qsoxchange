// ESM, "Enter sends messages", as N1MM+ has it (its manual's ESM table): in a contest, Enter sends the message the
// contact needs next, and logs it at the end. Pure, so it can be tested on its own (`npm test`).
//
// Run:  no call → F1 (CQ) · a call, exchange not sent → F5 + F2 (his call, the exchange), on to the exchange box ·
//       exchange sent but what came back is missing → F8 (AGN?) · it's all there → F3 (TU) and log, with the
//       corrected call first if the call was changed after the exchange went.
// S&P:  until what came back is all there → F4 (my call), the cursor staying on the call (Space goes on) ·
//       then → F2 (the exchange) and log, or just log if F2 has gone already.
// Keys are counted from 0: F1 is 0, F5 is 4.

export type EsmSet = "run" | "sp";

export interface EsmState {
  /** Run or S&P. */
  set: EsmSet;
  /** Nothing in the call box. */
  callEmpty: boolean;
  /** What came back is all there and checks out. */
  exchValid: boolean;
  /** Our exchange (F2) has gone out for this contact. */
  exchSent: boolean;
  /** The call was changed after the exchange went: it's sent again with the TU. */
  callChanged: boolean;
}

export interface EsmAction {
  set: EsmSet;
  /** The F-keys to send, in order (none: just log). */
  keys: number[];
  /** Log the contact after sending. */
  log: boolean;
  /** Where the cursor goes, if it moves. */
  focus: "call" | "exchange" | null;
  /** Send the call before the first key (a corrected call, with the TU). */
  callFirst: boolean;
  /** The exchange goes out with this: the next Enter is the TU. */
  sendsExch: boolean;
}

const F1 = 0;
const F2 = 1;
const F3 = 2;
const F4 = 3;
const F5 = 4;
const F8 = 7;

/** What Enter does now. */
export function esmAction(s: EsmState): EsmAction {
  const act = (keys: number[], more: Partial<EsmAction> = {}): EsmAction => ({
    set: s.set,
    keys,
    log: false,
    focus: null,
    callFirst: false,
    sendsExch: false,
    ...more,
  });
  if (s.set === "run") {
    if (s.callEmpty) return act([F1]);
    if (!s.exchSent) return act([F5, F2], { focus: "exchange", sendsExch: true });
    if (!s.exchValid) return act([F8], { focus: "exchange" });
    return act([F3], { log: true, callFirst: s.callChanged });
  }
  if (s.callEmpty || !s.exchValid) return act([F4], { focus: s.callEmpty ? null : "call" });
  return act(s.exchSent ? [] : [F2], { log: true });
}
