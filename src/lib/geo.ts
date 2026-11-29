/** Distance and beam headings between two places, for looking up a station. */

export interface LatLon {
  lat: number;
  lon: number;
}

const R_KM = 6371.0088;
const KM_PER_MILE = 1.609344;
const rad = (d: number) => (d * Math.PI) / 180;
const deg = (r: number) => (r * 180) / Math.PI;

export interface Path {
  /** The short way round, in km, and the long way (the rest of the great circle). */
  shortKm: number;
  longKm: number;
  /** Beam headings in degrees from north, 0 to 360, for each. */
  shortBearing: number;
  longBearing: number;
}

/** The great-circle distance and the bearings to point an antenna from `from` to `to`. */
export function path(from: LatLon, to: LatLon): Path {
  const [p1, p2] = [rad(from.lat), rad(to.lat)];
  const dl = rad(to.lon - from.lon);
  const a = Math.sin((p2 - p1) / 2) ** 2 + Math.cos(p1) * Math.cos(p2) * Math.sin(dl / 2) ** 2;
  const shortKm = 2 * R_KM * Math.asin(Math.min(1, Math.sqrt(a)));
  const y = Math.sin(dl) * Math.cos(p2);
  const x = Math.cos(p1) * Math.sin(p2) - Math.sin(p1) * Math.cos(p2) * Math.cos(dl);
  const shortBearing = (deg(Math.atan2(y, x)) + 360) % 360;
  return {
    shortKm,
    longKm: 2 * Math.PI * R_KM - shortKm,
    shortBearing,
    longBearing: (shortBearing + 180) % 360,
  };
}

export const miles = (km: number) => km / KM_PER_MILE;

/** "NNE" for 22.5 degrees, and so on round the compass. */
export function compass(bearing: number): string {
  const names = ["N", "NNE", "NE", "ENE", "E", "ESE", "SE", "SSE", "S", "SSW", "SW", "WSW", "W", "WNW", "NW", "NNW"];
  return names[Math.round((((bearing % 360) + 360) % 360) / 22.5) % 16];
}

/** The grid square (6 characters) a position is in, e.g. QF56od. */
export function toLocator({ lat, lon }: LatLon): string {
  const lo = lon + 180;
  const la = lat + 90;
  const field = (n: number, base: number) => String.fromCharCode(65 + Math.floor(n / base));
  return (
    field(lo, 20) +
    field(la, 10) +
    Math.floor((lo % 20) / 2) +
    Math.floor(la % 10) +
    String.fromCharCode(97 + Math.floor((lo % 2) * 12)) +
    String.fromCharCode(97 + Math.floor((la % 1) * 24))
  );
}
