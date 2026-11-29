/** Which DX cluster spots to show: hide bands and modes you can't use, such as the
 * 2m spots from Europe a station in Australia can't work. Your own callsign is
 * always shown, whatever it's spotted on. */
import { isMyCall } from "./contestinfo";
import { spotMode } from "./bandplan";
import type { Spot } from "./api";

/** The bands offered in Settings, low to high. Anything above these is "Microwave". */
export const FILTER_BANDS = [
  "2190m", "630m", "160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m",
  "6m", "4m", "2m", "1.25m", "70cm", "33cm", "1.2G",
];
export const MICROWAVE = ["2.3G", "3.4G", "5.7G", "10G", "24G", "47G", "75G", "122G", "134G", "241G"];
/** The one entry that stands for all of `MICROWAVE`. */
export const MICROWAVE_ID = "microwave";
/** The shortwave bands and 6m. */
export const HF_BANDS = ["160m", "80m", "60m", "40m", "30m", "20m", "17m", "15m", "12m", "10m"];

/** The modes offered, as the classes the log uses. */
export const FILTER_MODES: { id: string; label: string }[] = [
  { id: "CW", label: "CW" },
  { id: "PH", label: "Phone" },
  { id: "DG", label: "Digital" },
];

export interface SpotFilter {
  hide_bands: string[];
  hide_modes: string[];
}

export function bandHidden(band: string, f: SpotFilter): boolean {
  return f.hide_bands.includes(band) || (MICROWAVE.includes(band) && f.hide_bands.includes(MICROWAVE_ID));
}

/** CW, phone or digital, for a mode as the spot logic names it. */
function modeClassOf(mode: string): string {
  if (["SSB", "AM", "FM", "DIGITALVOICE"].includes(mode)) return "PH";
  return mode === "CW" ? "CW" : "DG";
}

/** Whether to show a spot. A mode that can't be told (nothing in the comment, and
 * off the usual calling frequencies and band plan) is never hidden by the mode filter. */
export function spotAllowed(s: Spot, f: SpotFilter, mine = ""): boolean {
  if (mine && isMyCall(s.call, mine)) return true;
  if (s.band && bandHidden(s.band, f)) return false;
  if (f.hide_modes.length) {
    const m = spotMode(s.band ?? "", s.freq_khz, s.comment);
    if (m && f.hide_modes.includes(modeClassOf(m))) return false;
  }
  return true;
}
