const KEY = "qsoxchange.localTime";

/** Whether times are shown in the computer's local time zone instead of UTC. Logs and exports are always UTC. */
export const timeZone = $state({ local: localStorage.getItem(KEY) === "1" });

export function setLocalTime(local: boolean) {
  timeZone.local = local;
  localStorage.setItem(KEY, local ? "1" : "0");
}

const DATE_KEY = "qsoxchange.dateFormat";

/** How dates are shown (#127): 2027-01-31 (the default), 31-01-2027 or 31/01/2027. Files keep their own formats. */
export type DateFormat = "ymd" | "dmy" | "dmy/";
export const DATE_FORMATS: [DateFormat, string][] = [
  ["ymd", "2027-01-31"],
  ["dmy", "31-01-2027"],
  ["dmy/", "31/01/2027"],
];

function savedDateFormat(): DateFormat {
  try {
    const f = localStorage.getItem(DATE_KEY);
    return f === "dmy" || f === "dmy/" ? f : "ymd";
  } catch {
    return "ymd";
  }
}

export const dateFormat = $state<{ format: DateFormat }>({ format: savedDateFormat() });

export function setDateFormat(format: DateFormat) {
  dateFormat.format = format;
  try {
    localStorage.setItem(DATE_KEY, format);
  } catch {
    // Not kept: it lasts until QSOXchange closes.
  }
}
