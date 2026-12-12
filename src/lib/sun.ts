const rad = (d: number) => (d * Math.PI) / 180;
const deg = (r: number) => (r * 180) / Math.PI;
const mod = (a: number, n: number) => ((a % n) + n) % n;

export interface SunPosition {
  /** Degrees from north, clockwise (0 to 360). */
  azimuth: number;
  /** Degrees above the horizon: negative when it's down. */
  elevation: number;
}

/**
 * Where the sun is, seen from a place at a time: the low-precision solar position of the Astronomical Almanac,
 * good to about a tenth of a degree, which is far finer than an antenna's beam.
 */
export function sunPosition(lat: number, lon: number, when: Date): SunPosition {
  // Days from the J2000 epoch.
  const n = when.getTime() / 86_400_000 + 2440587.5 - 2451545.0;
  const meanLon = mod(280.46 + 0.9856474 * n, 360);
  const anomaly = rad(mod(357.528 + 0.9856003 * n, 360));
  const eclipticLon = rad(meanLon + 1.915 * Math.sin(anomaly) + 0.02 * Math.sin(2 * anomaly));
  const obliquity = rad(23.439 - 0.0000004 * n);
  const ra = Math.atan2(Math.cos(obliquity) * Math.sin(eclipticLon), Math.cos(eclipticLon));
  const dec = Math.asin(Math.sin(obliquity) * Math.sin(eclipticLon));
  // The hour angle: how far west of the meridian it is.
  const sidereal = mod(280.46061837 + 360.98564736629 * n + lon, 360);
  const hour = rad(sidereal) - ra;
  const phi = rad(lat);
  const elevation = Math.asin(Math.sin(phi) * Math.sin(dec) + Math.cos(phi) * Math.cos(dec) * Math.cos(hour));
  const azimuth = Math.atan2(-Math.sin(hour), Math.tan(dec) * Math.cos(phi) - Math.sin(phi) * Math.cos(hour));
  return { azimuth: mod(deg(azimuth), 360), elevation: deg(elevation) };
}

/** Where the sun is overhead at a time: its declination (the latitude) and the longitude, in degrees. */
export function subsolarPoint(when: Date): { lat: number; lon: number } {
  const n = when.getTime() / 86_400_000 + 2440587.5 - 2451545.0;
  const meanLon = mod(280.46 + 0.9856474 * n, 360);
  const anomaly = rad(mod(357.528 + 0.9856003 * n, 360));
  const eclipticLon = rad(meanLon + 1.915 * Math.sin(anomaly) + 0.02 * Math.sin(2 * anomaly));
  const obliquity = rad(23.439 - 0.0000004 * n);
  const ra = Math.atan2(Math.cos(obliquity) * Math.sin(eclipticLon), Math.cos(eclipticLon));
  const dec = Math.asin(Math.sin(obliquity) * Math.sin(eclipticLon));
  // Greenwich sidereal time: the sun is overhead where its right ascension is on the meridian.
  const gmst = mod(280.46061837 + 360.98564736629 * n, 360);
  return { lat: deg(dec), lon: mod(deg(ra) - gmst + 180, 360) - 180 };
}

/** The next sunrise and sunset after `from` (within a day), seen from a place: when the sun's top edge crosses the
 * horizon (-0.833°, with the air's bending). None for one that doesn't come, as in a polar day or night. */
export function nextSunTimes(lat: number, lon: number, from: Date): { rise: Date | null; set: Date | null; up: boolean } {
  const STEP = 2 * 60_000;
  const horizon = -0.833;
  const up = sunPosition(lat, lon, from).elevation > horizon;
  let rise: Date | null = null;
  let set: Date | null = null;
  let was = up;
  for (let t = from.getTime() + STEP; t <= from.getTime() + 86_400_000 && !(rise && set); t += STEP) {
    const now = sunPosition(lat, lon, new Date(t)).elevation > horizon;
    if (now && !was) rise ??= new Date(t);
    if (!now && was) set ??= new Date(t);
    was = now;
  }
  return { rise, set, up };
}
