/** The amateur bands the app knows, by frequency in kHz, to say which one a typed frequency is on. */
const BANDS: [name: string, from: number, to: number][] = [
  ["160m", 1800, 2000],
  ["80m", 3500, 4000],
  ["60m", 5250, 5450],
  ["40m", 7000, 7300],
  ["30m", 10100, 10150],
  ["20m", 14000, 14350],
  ["17m", 18068, 18168],
  ["15m", 21000, 21450],
  ["12m", 24890, 24990],
  ["10m", 28000, 29700],
  ["6m", 50000, 54000],
  ["4m", 70000, 70500],
  ["2m", 144000, 148000],
  ["1.25m", 222000, 225000],
  ["70cm", 420000, 450000],
  ["33cm", 902000, 928000],
  ["23cm", 1240000, 1300000],
];

/** The band a frequency in kHz is in, or null where it isn't in one of them. */
export function bandOfKhz(khz: number): string | null {
  return BANDS.find(([, from, to]) => khz >= from && khz <= to)?.[0] ?? null;
}

/**
 * A frequency as typed, in kHz: "14195" or "14195.0", or in MHz: "14.195". A cluster takes nothing below 1800 kHz, so
 * a number under that is read as MHz (1296 is the 23cm band, 144.3 is 2m).
 */
export function parseFreqKhz(text: string): number | null {
  // Digits with a point or comma, nothing else: Number() would take "0x1F" and "1e3".
  if (!/^(\d+([.,]\d*)?|[.,]\d+)$/.test(text.trim())) return null;
  const n = Number(text.trim().replace(",", "."));
  if (!Number.isFinite(n) || n <= 0) return null;
  return Math.round((n < 1800 ? n * 1000 : n) * 10) / 10;
}
