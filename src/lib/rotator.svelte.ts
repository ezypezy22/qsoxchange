// The antenna rotator, shared by every window: where it points (from the app, as it changes),
// and turning it to a heading, a callsign or a grid square.
import { listen } from "@tauri-apps/api/event";
import { api, errorText, ROTATOR_STATUS_EVENT, type RotatorStatus } from "$lib/api";
import { locatorToLatLon } from "$lib/contestinfo";
import { compass, path, type LatLon } from "$lib/geo";

export const rotator = $state<{
  status: RotatorStatus;
  /** The station's grid square, where headings are worked out from. */
  home: string;
  /** What the last turn said: where it's going, or why it couldn't. */
  message: string;
  error: boolean;
}>({
  status: { set_up: false, connected: false, azimuth: null, elevation: null, target: null, error: null },
  home: "",
  message: "",
  error: false,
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
export async function turnTo(az: number, what = ""): Promise<string> {
  const heading = ((az % 360) + 360) % 360;
  try {
    await api.rotatorTurn(heading);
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
  return turnTo(long ? h.long : h.short, `${call.toUpperCase()}${long ? " long path" : ""}`);
}

export async function stopRotator(): Promise<string> {
  try {
    await api.rotatorStop();
    return said("Rotator stopped");
  } catch (e) {
    return said(`Rotator: ${errorText(e)}`, true);
  }
}
