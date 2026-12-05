/** Which way the 180° button turns the antenna: whichever way the controller's numbers lead, or a way chosen. */
export type Spin = "auto" | "cw" | "ccw";

/** How far the rotator turns, as its controller counts: 0 to 360, or 0 to 450 where it overlaps north. */
export interface Travel {
  min: number;
  max: number;
}

export type Turn = { az: number; exact: boolean } | { refused: string };

const EDGE = 0.5;
const mod = (a: number, n: number) => ((a % n) + n) % n;
const n0 = (az: number) => `${Math.round(mod(az, 360))}°`;

/**
 * The turn that takes the antenna 180° round from `from`, a heading as the controller counts it.
 *
 * "auto" sends `from + 180` as it always has, and the controller goes the way its numbers lead (so the way round
 * depends on where it starts). Clockwise is `from + 180` and anticlockwise is `from - 180`, sent exactly as
 * numbers, so it can only go the way asked: a way that would take it past the end of its travel is refused, not
 * sent, because the rotator would stop at its end or, worse, wind its cable the other way.
 */
export function turnRound(from: number, spin: Spin, travel: Travel): Turn {
  if (spin === "auto") return { az: from + 180, exact: false };
  const az = spin === "cw" ? from + 180 : from - 180;
  if (az > travel.max + EDGE || az < travel.min - EDGE) {
    const way = spin === "cw" ? "clockwise" : "anticlockwise";
    return {
      refused: `Can't turn 180° ${way} from ${n0(from)}: that is ${Math.round(az)}°, and it travels ${travel.min}° to ${travel.max}°. Try the other way, or set its travel in Rotator settings`,
    };
  }
  return { az, exact: true };
}
