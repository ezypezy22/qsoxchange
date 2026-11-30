const KEY = "qsoxchange.theme";
const HUE_KEY = "qsoxchange.hue";

export type Theme = "dark" | "light";

function read(): Theme {
  return localStorage.getItem(KEY) === "light" ? "light" : "dark";
}

/** The accent colour chosen on the slider, 0 to 360, or null for the standard amber. */
function readHue(): number | null {
  try {
    const v = localStorage.getItem(HUE_KEY);
    const n = v === null ? NaN : Number(v);
    return Number.isFinite(n) ? Math.min(360, Math.max(0, n)) : null;
  } catch {
    return null;
  }
}

/** The colours that follow the accent, as the standard amber theme has them, at hue `h`. */
function palette(mode: Theme, h: number): Record<string, string> {
  const hsl = (s: number, l: number, a?: number) => `hsl(${h} ${s}% ${l}%${a === undefined ? "" : ` / ${a}`})`;
  return mode === "dark"
    ? {
        "--accent": hsl(100, 59),
        "--label": hsl(58, 57),
        "--primary": hsl(82, 50),
        "--primary-border": hsl(100, 59),
        "--primary-hover": hsl(92, 56),
        "--highlight": hsl(45, 16),
        "--readout-fg": hsl(100, 64),
        "--readout-dim": hsl(35, 42),
        "--glow": `0 0 8px ${hsl(100, 59, 0.45)}`,
      }
    : {
        "--accent": hsl(100, 36),
        "--label": hsl(100, 30),
        "--primary": hsl(100, 38),
        "--primary-border": hsl(100, 33),
        "--primary-hover": hsl(100, 34),
        "--highlight": hsl(75, 86),
        "--readout-fg": hsl(100, 64),
        "--readout-dim": hsl(28, 50),
        "--glow": `0 0 6px ${hsl(100, 59, 0.35)}`,
      };
}

function apply(mode: Theme, hue: number | null) {
  const root = document.documentElement;
  root.dataset.theme = mode;
  // Inline values beat the stylesheet, so the standard colours come back by removing them.
  for (const k of Object.keys(palette("dark", 0))) root.style.removeProperty(k);
  if (hue !== null) for (const [k, v] of Object.entries(palette(mode, hue))) root.style.setProperty(k, v);
}

/** Appearance: dark is the default. Stored in the app like the clock's UTC/local choice. */
export const theme = $state<{ mode: Theme; hue: number | null }>({ mode: read(), hue: readHue() });
apply(theme.mode, theme.hue);

export function setTheme(mode: Theme) {
  theme.mode = mode;
  localStorage.setItem(KEY, mode);
  apply(mode, theme.hue);
}

/** Choose the accent colour (0 to 360), or null for the standard amber. */
export function setHue(hue: number | null) {
  theme.hue = hue;
  try {
    if (hue === null) localStorage.removeItem(HUE_KEY);
    else localStorage.setItem(HUE_KEY, String(Math.round(hue)));
  } catch {
    // The colour still changes for this session.
  }
  apply(theme.mode, hue);
}

// Pop-out windows share the stored choice: follow changes made in another window.
if (typeof window !== "undefined") {
  window.addEventListener("storage", (e) => {
    if (e.key !== KEY && e.key !== HUE_KEY) return;
    theme.mode = read();
    theme.hue = readHue();
    apply(theme.mode, theme.hue);
  });
}
