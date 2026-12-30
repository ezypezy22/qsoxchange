// Protecting the station when a storm comes: the radios' antennas disconnected at the Antenna Genius, and the power
// switched off at the Tapo plugs. Asked for from the storm warning's buttons, or done by itself when the storm is
// close (a thunderstorm due within the minutes set, or lightning seen), as each is set in Settings › Weather alerts.
// Antennas first, as the switch may be on the power that's switched off; back on in the other order. Nothing is put
// back by itself.

import { api, PROTECT_DEFAULTS, type ProtectConfig } from "$lib/api";
import type { StormAlert } from "$lib/stormwatch.svelte";

/** What's been done since QSOXchange started, and what was last said about it. */
export const guard = $state<{ antennas: boolean; power: boolean; busy: boolean; said: string; bad: boolean; held: boolean }>({
  antennas: false,
  power: false,
  busy: false,
  said: "",
  bad: false,
  /** Put back by hand while a storm was close: nothing more is done by itself until that storm has cleared. */
  held: false,
});

export const protectOf = (p: ProtectConfig | undefined): ProtectConfig => ({
  plug: { ...PROTECT_DEFAULTS.plug, ...p?.plug },
  genius: { ...PROTECT_DEFAULTS.genius, ...p?.genius },
  within_minutes: Math.min(180, Math.max(1, Math.round(Number(p?.within_minutes)) || PROTECT_DEFAULTS.within_minutes)),
});

/** A warning to protect the station for: a thunderstorm, or lightning (not wind). */
export const isStorm = (a: StormAlert) => a.kind === "storm" || a.kind === "strike";
/** Close enough to do it by itself: lightning seen, or a thunderstorm due within `minutes`. */
export const isClose = (a: StormAlert, minutes: number, now = Date.now()) => a.kind === "strike" || (a.kind === "storm" && a.at - now <= minutes * 60_000);

/** Whether anything is set to be done by itself and isn't done yet. */
const pending = (p: ProtectConfig) => ({
  antennas: !guard.held && p.genius.act === "auto" && !guard.antennas,
  power: !guard.held && p.plug.act === "auto" && !guard.power,
});

/** When (Unix ms) what's set to be done by itself will be, for a thunderstorm not yet close enough: null when
 * nothing is waiting. */
export function protectAt(p: ProtectConfig, alerts: StormAlert[], now = Date.now()): number | null {
  const w = pending(p);
  if (!w.antennas && !w.power) return null;
  const times = alerts.filter((a) => a.kind === "storm" && !isClose(a, p.within_minutes, now)).map((a) => a.at - p.within_minutes * 60_000);
  return times.length ? Math.min(...times) : null;
}

/** Whether either is set to be done at all. */
export const protects = (p: ProtectConfig) => p.genius.act !== "off" || p.plug.act !== "off";

async function run(steps: (() => Promise<string>)[]): Promise<string> {
  guard.busy = true;
  const said: string[] = [];
  let bad = false;
  for (const step of steps) {
    try {
      said.push(await step());
    } catch (e) {
      said.push(String(e));
      bad = true;
    }
  }
  guard.busy = false;
  guard.said = said.join(" · ");
  guard.bad = bad;
  return guard.said;
}

/** Disconnect the antennas and/or switch the power off. */
export function protectStation(p: ProtectConfig, which: { antennas: boolean; power: boolean }): Promise<string> {
  const steps: (() => Promise<string>)[] = [];
  if (which.antennas)
    steps.push(async () => {
      const r = await api.protectGeniusSwitch(p.genius, true);
      guard.antennas = true;
      return r;
    });
  if (which.power)
    steps.push(async () => {
      const r = await api.protectPlugSwitch(p.plug, false);
      guard.power = true;
      return r;
    });
  return run(steps);
}

/** Switch the power back on and/or reconnect the antennas. Your choice: with a storm close, nothing is done by itself
 * again until it has cleared. */
export function restoreStation(p: ProtectConfig, which: { antennas: boolean; power: boolean }): Promise<string> {
  guard.held = true;
  const steps: (() => Promise<string>)[] = [];
  if (which.power)
    steps.push(async () => {
      const r = await api.protectPlugSwitch(p.plug, true);
      guard.power = false;
      return r;
    });
  if (which.antennas)
    steps.push(async () => {
      const r = await api.protectGeniusSwitch(p.genius, false);
      guard.antennas = false;
      return r;
    });
  return run(steps);
}

/** The storm warning cancelled: nothing is done by itself for this storm (until it has cleared). */
export function standDown() {
  guard.held = true;
}

/** When the storm is close, do whatever's set to be done by itself and isn't done yet: what was done, said (or
 * nothing). */
export async function protectIfClose(p: ProtectConfig, alerts: StormAlert[]): Promise<string> {
  if (!alerts.some((a) => isClose(a, p.within_minutes))) {
    // The storm has cleared: the next one is acted on again.
    guard.held = false;
    return "";
  }
  if (guard.busy) return "";
  const which = pending(p);
  if (!which.antennas && !which.power) return "";
  return protectStation(p, which);
}
