// A small, soft two-note ping: a chat message came in while QSOXchange wasn't in front.
// Made with Web Audio, so there's no sound file to ship.

let ctx: AudioContext | null = null;

function context(): AudioContext | null {
  try {
    ctx ??= new AudioContext();
    return ctx;
  } catch {
    return null;
  }
}

// A web view may hold sound back until the window has been used: ready it on the first click or key.
if (typeof window !== "undefined") {
  const ready = () => {
    context()?.resume().catch(() => {});
    window.removeEventListener("pointerdown", ready);
    window.removeEventListener("keydown", ready);
  };
  window.addEventListener("pointerdown", ready);
  window.addEventListener("keydown", ready);
}

/** Play the ping: two short, quiet sine notes, a fifth apart. */
export function ping() {
  const a = context();
  if (!a) return;
  a.resume().catch(() => {});
  const start = a.currentTime + 0.02;
  for (const [i, hz] of [880, 1320].entries()) {
    const t = start + i * 0.11;
    const osc = a.createOscillator();
    const gain = a.createGain();
    osc.type = "sine";
    osc.frequency.value = hz;
    gain.gain.setValueAtTime(0, t);
    gain.gain.linearRampToValueAtTime(0.12, t + 0.01);
    gain.gain.exponentialRampToValueAtTime(0.0001, t + 0.28);
    osc.connect(gain).connect(a.destination);
    osc.start(t);
    osc.stop(t + 0.3);
  }
}
