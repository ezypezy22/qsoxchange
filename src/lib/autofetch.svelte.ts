// Fetching confirmations by itself: when a log opens, and every six hours while it's open. On unless turned off
// (Settings › Confirmations), and kept on this computer, as its other display and behaviour choices are.

const KEY = "qsoxchange.autofetch";
const LAST_KEY = "qsoxchange.autofetch.last";

/** How often, while a log is open. */
export const AUTO_FETCH_EVERY_MS = 6 * 3_600_000;
/** Opening a log fetches only if the last fetch for it was longer ago than this, so opening it again and again doesn't
 * spend Club Log's 500 requests a day. */
export const AUTO_FETCH_GAP_MS = 30 * 60_000;

function load(): boolean {
  try {
    return localStorage.getItem(KEY) !== "off";
  } catch {
    return true;
  }
}

export const autoFetch = $state({ on: load() });

export function setAutoFetch(on: boolean) {
  autoFetch.on = on;
  try {
    localStorage.setItem(KEY, on ? "on" : "off");
  } catch {
    // Not kept: it lasts until QSOXchange closes.
  }
}

function lastTimes(): Record<string, number> {
  try {
    const v = JSON.parse(localStorage.getItem(LAST_KEY) ?? "{}");
    return v && typeof v === "object" ? v : {};
  } catch {
    return {};
  }
}

/** When confirmations were last fetched into a log (its `path`), in ms; 0 if never. */
export function lastFetched(log: string): number {
  const t = lastTimes()[log];
  return typeof t === "number" ? t : 0;
}

export function noteFetched(log: string, at = Date.now()) {
  try {
    localStorage.setItem(LAST_KEY, JSON.stringify({ ...lastTimes(), [log]: at }));
  } catch {
    // Not kept: the next open fetches again.
  }
}
