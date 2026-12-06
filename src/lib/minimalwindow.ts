// The main window's size in the Minimal view: small, out of full screen, at a size of its own. The other
// views get back the size (or the full screen) they had. Both sizes are kept on this computer.
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";

/** The smallest the window can be in Minimal, and in the other views (as tauri.conf.json has it). */
const MINIMAL_MIN = { width: 940, height: 480 };
const FULL_MIN = { width: 1100, height: 700 };
/** Minimal's size until it's been resized. */
const MINIMAL_DEFAULT = { width: 980, height: 600 };

const MINIMAL_KEY = "qsoxchange.view.minimalSize";
const FULL_KEY = "qsoxchange.view.fullSize";

type Size = { width: number; height: number };
type FullSize = Size & { maximized: boolean; fullscreen: boolean };

function read<T>(key: string): T | null {
  try {
    return JSON.parse(localStorage.getItem(key) ?? "null") as T | null;
  } catch {
    return null;
  }
}
function write(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Not kept: the next switch uses the default size.
  }
}

async function currentSize(): Promise<Size> {
  const win = getCurrentWindow();
  const size = (await win.innerSize()).toLogical(await win.scaleFactor());
  return { width: Math.round(size.width), height: Math.round(size.height) };
}

/** Into Minimal: remember the window as it was, then make it small. */
export async function enterMinimal() {
  const win = getCurrentWindow();
  const fullscreen = await win.isFullscreen();
  const maximized = await win.isMaximized();
  write(FULL_KEY, { ...(await currentSize()), maximized, fullscreen } satisfies FullSize);
  if (fullscreen) await win.setFullscreen(false);
  if (maximized) await win.unmaximize();
  await applyMinimal();
}

/** Minimal's size, as at startup in Minimal (the window comes back at the size it closed at, held to the usual minimum). */
export async function applyMinimal() {
  const win = getCurrentWindow();
  await win.setMinSize(new LogicalSize(MINIMAL_MIN.width, MINIMAL_MIN.height));
  const size = read<Size>(MINIMAL_KEY) ?? MINIMAL_DEFAULT;
  await win.setSize(new LogicalSize(Math.max(MINIMAL_MIN.width, size.width), Math.max(MINIMAL_MIN.height, size.height)));
}

/** Out of Minimal: remember its size, then put the window back as it was. */
export async function leaveMinimal() {
  const win = getCurrentWindow();
  if (!(await win.isMaximized()) && !(await win.isFullscreen())) write(MINIMAL_KEY, await currentSize());
  const full = read<FullSize>(FULL_KEY);
  await win.setMinSize(new LogicalSize(FULL_MIN.width, FULL_MIN.height));
  await win.setSize(new LogicalSize(Math.max(FULL_MIN.width, full?.width ?? 1280), Math.max(FULL_MIN.height, full?.height ?? 820)));
  if (full?.fullscreen) await win.setFullscreen(true);
  else if (full?.maximized) await win.maximize();
}

/** Keep Minimal's size as it's resized, so it comes back the same. */
export async function rememberMinimalSize() {
  const win = getCurrentWindow();
  if (await win.isMaximized()) return;
  write(MINIMAL_KEY, await currentSize());
}
