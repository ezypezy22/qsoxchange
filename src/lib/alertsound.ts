/** A short, insistent three-note rising alert, made with the Web Audio API so it needs no file. */
export function playSpottedAlert(): void {
  try {
    const Ctx = window.AudioContext ?? (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    const ctx = new Ctx();
    void ctx.resume();
    const notes = [880, 1174.66, 1567.98, 880, 1174.66, 1567.98];
    notes.forEach((hz, i) => {
      const t = ctx.currentTime + i * 0.17;
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "square";
      osc.frequency.value = hz;
      gain.gain.setValueAtTime(0, t);
      gain.gain.linearRampToValueAtTime(0.18, t + 0.01);
      gain.gain.linearRampToValueAtTime(0, t + 0.15);
      osc.connect(gain).connect(ctx.destination);
      osc.start(t);
      osc.stop(t + 0.16);
    });
    setTimeout(() => void ctx.close(), notes.length * 170 + 300);
  } catch {
    // No sound where audio isn't available: the banner is still there.
  }
}
