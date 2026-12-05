// The antenna rotator, shared by every window: where it points (from the app, as it changes),
// and turning it to a heading, a callsign or a grid square.
import { listen } from "@tauri-apps/api/event";
import { api, errorText, ROTATOR_STATUS_EVENT, type RotatorStatus } from "$lib/api";
import { turnRound, type Spin, type Travel } from "$lib/rotatorturn";
import { locatorToLatLon } from "$lib/contestinfo";
import { compass, path, type LatLon } from "$lib/geo";

/** What the Rotator tile shows and does, kept on this computer. */
export interface RotatorPrefs {
  /** The width of the antenna's main lobe, drawn on the compass; 0 draws just the needle. */
  beamwidth: number;
  /** Buttons that turn to a heading you've set: a direction you often want, or where to park. */
  presets: { label: string; az: number }[];
  /** Which way the 180° button turns it. */
  spin: Spin;
  /** How far the rotator turns, as its controller counts it. */
  travel: Travel;
}

const PREFS_KEY = "qsox-rotator";
const DEFAULT_PREFS: RotatorPrefs = { beamwidth: 60, presets: [], spin: "auto", travel: { min: 0, max: 360 } };

function loadPrefs(): RotatorPrefs {
  try {
    const saved = JSON.parse(localStorage.getItem(PREFS_KEY) ?? "null");
    if (saved && typeof saved === "object") {
      const num = (v: unknown, d: number) => (typeof v === "number" && Number.isFinite(v) ? v : d);
      return {
        beamwidth: Math.min(180, Math.max(0, num(saved.beamwidth, DEFAULT_PREFS.beamwidth))),
        presets: Array.isArray(saved.presets)
          ? saved.presets
              .filter((p: { label?: unknown; az?: unknown }) => typeof p?.label === "string" && typeof p?.az === "number")
              .slice(0, 8)
          : [],
        spin: saved.spin === "cw" || saved.spin === "ccw" ? saved.spin : "auto",
        travel: { min: num(saved.travel?.min, 0), max: num(saved.travel?.max, 360) },
      };
    }
  } catch {
    // Unreadable or unavailable: the defaults.
  }
  return structuredClone(DEFAULT_PREFS);
}

export const rotatorPrefs = $state<RotatorPrefs>(loadPrefs());

// Saved whenever it changes, from the Rotator settings or the tile.
$effect.root(() => {
  $effect(() => {
    const text = JSON.stringify(rotatorPrefs);
    try {
      localStorage.setItem(PREFS_KEY, text);
    } catch {
      // Not stored: it still applies until the window closes.
    }
  });
});

export const rotator = $state<{
  status: RotatorStatus;
  /** The station's grid square, where headings are worked out from. */
  home: string;
  /** What the last turn said: where it's going, or why it couldn't. */
  message: string;
  error: boolean;
  /** The station last turned to, and which way round: what the SP and LP buttons light up for,
   * and what Alt+T toggles. None after turning to a heading. */
  aimed: { call: string; long: boolean } | null;
}>({
  status: { set_up: false, connected: false, azimuth: null, raw_azimuth: null, elevation: null, target: null, error: null },
  home: "",
  message: "",
  error: false,
  aimed: null,
});

let watching = false;

/** Follow the rotator's status; once per window. */
export function watchRotator() {
  if (watching) return;
  watching = true;
  api.rotatorStatus().then((s) => (rotator.status = s)).catch(() => {});
  listen<RotatorStatus>(ROTATOR_STATUS_EVENT, (e) => (rotator.status = e.payload));
}

export const degText = (az: number) => `${String(Math.round(az) % 360).padStart(3, "0")}°`;

export interface Headings {
  short: number;
  long: number;
}

/** The short- and long-path headings from the station to `there`. */
export function headingsTo(there: LatLon | null | undefined): Headings | null {
  const home = locatorToLatLon(rotator.home);
  if (!home || !there) return null;
  const p = path(home, there);
  return { short: p.shortBearing, long: p.longBearing };
}

/** Where a station is: its grid square if known, else its country's middle. */
export async function placeOf(call: string, locator?: string | null): Promise<LatLon | null> {
  const fromGrid = locator ? locatorToLatLon(locator) : null;
  if (fromGrid) return fromGrid;
  if (!call.trim()) return null;
  return api.callPlace(call.trim()).catch(() => null);
}

function said(text: string, error = false): string {
  rotator.message = text;
  rotator.error = error;
  return text;
}

/** Turn to `az`, degrees from north; `what` says what for. Returns what happened, to show. */
export async function turnTo(az: number, what = "", aimed: { call: string; long: boolean } | null = null): Promise<string> {
  const heading = ((az % 360) + 360) % 360;
  rotator.aimed = aimed;
  try {
    await api.rotatorTurn(heading);
    return said(`Turning to ${degText(heading)} ${compass(heading)}${what ? ` (${what})` : ""}`);
  } catch (e) {
    return said(`Rotator: ${errorText(e)}`, true);
  }
}

/** Turn to exactly `az` as the controller counts it, so it goes the one way round: for a clockwise or anticlockwise turn. */
async function turnExact(az: number, what: string, aimed: { call: string; long: boolean } | null): Promise<string> {
  const heading = ((az % 360) + 360) % 360;
  rotator.aimed = aimed;
  try {
    await api.rotatorTurnExact(az);
    return said(`Turning to ${degText(heading)} ${compass(heading)}${what ? ` (${what})` : ""}`);
  } catch (e) {
    return said(`Rotator: ${errorText(e)}`, true);
  }
}

/** Turn to a station: the short path, or the long one. */
export async function turnToCall(call: string, locator?: string | null, long = false): Promise<string> {
  if (!locatorToLatLon(rotator.home)) return said("Set your grid square in the log setup to turn to a station", true);
  const h = headingsTo(await placeOf(call, locator));
  if (!h) return said(`Don't know where ${call || "that"} is`, true);
  const c = call.trim().toUpperCase();
  return turnTo(long ? h.long : h.short, `${c} ${long ? "long" : "short"} path`, { call: c, long });
}

/** Whether the antenna was last turned to `call`, by the long path (true) or short (false). */
export function aimedAt(call: string): boolean | null {
  const a = rotator.aimed;
  return a && a.call === call.trim().toUpperCase() ? a.long : null;
}

/** Alt+T: the short path to `call`, or, if that's where it was last sent, the long path, and back. */
export function togglePath(call: string, locator?: string | null): Promise<string> {
  return turnToCall(call, locator, aimedAt(call) === false);
}

/** Turn the antenna round: 180 degrees from where it's going (or pointing), the way the 180° switch says. */
export function turnAround(): Promise<string> {
  const s = rotator.status;
  const from = s.target ?? s.raw_azimuth ?? s.azimuth;
  if (from == null) return Promise.resolve(said("The rotator hasn't said where it's pointing yet", true));
  const a = rotator.aimed;
  const aimed = a ? { call: a.call, long: !a.long } : null;
  // An emptied box in the settings is not a number: the usual 0 to 360 stands in for it.
  const { min, max } = rotatorPrefs.travel;
  const t = turnRound(from, rotatorPrefs.spin, { min: Number.isFinite(min) ? min : 0, max: Number.isFinite(max) ? max : 360 });
  if ("refused" in t) return Promise.resolve(said(t.refused, true));
  const way = rotatorPrefs.spin === "cw" ? "clockwise" : rotatorPrefs.spin === "ccw" ? "anticlockwise" : "";
  const what = way ? `180° ${way}` : "turned round";
  return t.exact ? turnExact(t.az, what, aimed) : turnTo(t.az, what, aimed);
}

export async function stopRotator(): Promise<string> {
  try {
    await api.rotatorStop();
    return said("Rotator stopped");
  } catch (e) {
    return said(`Rotator: ${errorText(e)}`, true);
  }
}
