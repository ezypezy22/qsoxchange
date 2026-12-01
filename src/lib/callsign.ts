/** Suffixes that say how a station is operating, and don't change its prefix. */
const PORTABLE_SUFFIXES = ["P", "M", "MM", "AM", "QRP", "A", "B", "LH", "R"];

function basePrefix(call: string): string {
  const i = call.search(/\d(?=[^\d]*$)/);
  return i >= 0 ? call.slice(0, i + 1) : `${call.slice(0, 2)}0`;
}

/** CQ WPX style prefix: VK4ABC is VK4, VK2/VK4ABC is VK2, VK4ABC/3 is VK3, VK4ABC/P is VK4. The same as the backend's. */
export function wpxPrefix(input: string): string {
  const call = input.trim().toUpperCase();
  const parts = call.split("/").filter(Boolean);
  if (parts.length === 0) return "";
  if (parts.length === 1) return basePrefix(parts[0]);
  const rest = parts.filter((p) => !PORTABLE_SUFFIXES.includes(p));
  const digitAt = rest.findIndex((p) => /^\d$/.test(p));
  if (digitAt >= 0) {
    const [digit] = rest.splice(digitAt, 1);
    const base = rest.length ? basePrefix(rest[0]) : "";
    return `${base.replace(/\d+$/, "")}${digit}`;
  }
  if (rest.length === 0) return basePrefix(parts[0]);
  if (rest.length === 1) return basePrefix(rest[0]);
  const p = rest[0].length <= rest[1].length ? rest[0] : rest[1];
  return /\d/.test(p) ? basePrefix(p) : `${p}0`;
}
