<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { save } from "@tauri-apps/plugin-dialog";
  import Modal from "./Modal.svelte";
  import { api, errorText, type QsoRow } from "$lib/api";
  import { locatorToLatLon } from "$lib/contestinfo";
  import { dxccAt, isLand, landed } from "$lib/geogrid";
  import { LAND_BOTTOM, LAND_TOP } from "$lib/landdata";

  let { qsos, locator, call, onclose }: { qsos: QsoRow[]; locator: string; call: string; onclose: () => void } = $props();

  // The picture: a flat world (as the land table has it, 80°N to 58°S) under a band for the figures.
  const W = 1280;
  const TOP = 64;
  const MAP_H = Math.round((W * (LAND_TOP - LAND_BOTTOM)) / 360);
  const H = TOP + MAP_H + 18;
  const PITCH = 4;
  const x = (lon: number) => ((lon + 180) / 360) * W;
  const y = (lat: number) => TOP + ((LAND_TOP - lat) / (LAND_TOP - LAND_BOTTOM)) * MAP_H;

  const DURATIONS = [20, 40, 80];
  let seconds = $state(40);
  let canvas = $state<HTMLCanvasElement>();
  let playing = $state(false);
  let progress = $state(0);
  let recording = $state(false);
  let saving = $state("");
  let ready = $state(false);
  let problem = $state("");

  const still = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  // Where you are: fixed for the replay, which is made once from the log as it is when it opens.
  const home = untrack(() => locatorToLatLon(locator));

  /** The contacts in time order, each where it was (its locator, else its country's middle). */
  type Pt = { t: number; lat: number; lon: number; dxcc: number | null; call: string };
  let pts: Pt[] = [];
  let names = new Map<number, string>();
  let t0 = 0;
  let t1 = 0;

  // The layers, drawn once or as they build up, then put together each frame.
  let base: HTMLCanvasElement;
  let lit: HTMLCanvasElement;
  let glow: HTMLCanvasElement;
  /** Each entity's land dots on the picture. */
  const dots = new Map<number, [number, number][]>();
  let accent = "#ffa630";
  let accentRgb = "255, 166, 48";

  // Where the replay has got to.
  let next = 0;
  let worked = new Set<number>();
  let shown = 0;
  type Arc = { a: [number, number][]; t: number; big: boolean };
  let arcs: Arc[] = [];
  type Flash = { x: number; y: number; t: number; name: string };
  let flashes: Flash[] = [];

  function layer(): HTMLCanvasElement {
    const c = document.createElement("canvas");
    c.width = W;
    c.height = H;
    return c;
  }

  /** Points along the great circle from home to (lat, lon), in picture coordinates, broken where it wraps. */
  function path(lat: number, lon: number): [number, number][] {
    if (!home) return [];
    const r = Math.PI / 180;
    const [la1, lo1, la2, lo2] = [home.lat * r, home.lon * r, lat * r, lon * r];
    const v = (la: number, lo: number) => [Math.cos(la) * Math.cos(lo), Math.cos(la) * Math.sin(lo), Math.sin(la)];
    const a = v(la1, lo1);
    const b = v(la2, lo2);
    const d = Math.acos(Math.min(1, Math.max(-1, a[0] * b[0] + a[1] * b[1] + a[2] * b[2])));
    const out: [number, number][] = [];
    const n = 48;
    for (let i = 0; i <= n; i++) {
      const f = i / n;
      const s = Math.sin(d) || 1;
      const k1 = Math.sin((1 - f) * d) / s;
      const k2 = Math.sin(f * d) / s;
      const p = [k1 * a[0] + k2 * b[0], k1 * a[1] + k2 * b[1], k1 * a[2] + k2 * b[2]];
      const la = Math.atan2(p[2], Math.hypot(p[0], p[1])) / r;
      const lo = Math.atan2(p[1], p[0]) / r;
      out.push([x(lo), y(Math.max(LAND_BOTTOM, Math.min(LAND_TOP, la)))]);
    }
    return out;
  }

  onMount(() => {
    void (async () => {
      try {
        const [coordList, entities] = await Promise.all([api.dxccCoords(), api.dxccEntities()]);
        const coords = new Map(coordList.map(([d, la, lo]) => [d, [la, lo] as [number, number]]));
        names = new Map(entities.map((e) => [e.dxcc, e.name]));
        pts = qsos
          .filter((q) => !q.qtc)
          .map((q) => {
            const g = q.rcvd_locator && /^[A-R]{2}\d\d/i.test(q.rcvd_locator) ? locatorToLatLon(q.rcvd_locator) : null;
            const c = q.dxcc != null ? coords.get(q.dxcc) : undefined;
            const p = g ? [g.lat, g.lon] : c;
            return p ? { t: Date.parse(q.time), lat: p[0], lon: p[1], dxcc: q.dxcc ?? null, call: q.call } : null;
          })
          .filter((p): p is Pt => !!p)
          .sort((a, b) => a.t - b.t);
        if (!pts.length) {
          problem = "No contacts in this log can be placed on the map yet.";
          return;
        }
        t0 = pts[0].t;
        t1 = pts[pts.length - 1].t;
        const css = getComputedStyle(document.documentElement);
        accent = css.getPropertyValue("--accent").trim() || accent;
        const probe = document.createElement("canvas").getContext("2d")!;
        probe.fillStyle = accent;
        const m = /^#(..)(..)(..)$/.exec(String(probe.fillStyle));
        if (m) accentRgb = [m[1], m[2], m[3]].map((h) => parseInt(h, 16)).join(", ");

        // The land, dim, and which entity each dot is.
        base = layer();
        const g = base.getContext("2d")!;
        g.fillStyle = "#06090e";
        g.fillRect(0, 0, W, H);
        g.fillStyle = "#1a2430";
        for (let py = TOP + PITCH / 2; py < TOP + MAP_H; py += PITCH) {
          for (let px = PITCH / 2; px < W; px += PITCH) {
            const lon = (px / W) * 360 - 180;
            const lat = LAND_TOP - ((py - TOP) / MAP_H) * (LAND_TOP - LAND_BOTTOM);
            if (!isLand(lon, lat)) continue;
            g.fillRect(px - 1, py - 1, 2, 2);
            const d = dxccAt(lon, lat);
            if (d) {
              let list = dots.get(d);
              if (!list) dots.set(d, (list = []));
              list.push([px, py]);
            }
          }
        }
        lit = layer();
        glow = layer();
        reset();
        ready = true;
        draw(performance.now());
      } catch (e) {
        problem = errorText(e);
      }
    })();
    return () => cancelAnimationFrame(raf);
  });

  /** Back to the start: nothing worked, nothing lit. */
  function reset() {
    next = 0;
    worked = new Set();
    shown = 0;
    arcs = [];
    flashes = [];
    lit.getContext("2d")!.clearRect(0, 0, W, H);
    glow.getContext("2d")!.clearRect(0, 0, W, H);
  }

  /** Light a country: its land dots, or a dot of its own when it has none in the table. */
  function light(d: number, p: Pt, now: number, quiet: boolean) {
    const g = lit.getContext("2d")!;
    g.fillStyle = accent;
    const list = dots.get(d);
    if (list && landed.has(d)) for (const [px, py] of list) g.fillRect(px - 1, py - 1, 2, 2);
    else {
      g.beginPath();
      g.arc(x(p.lon), y(p.lat), 2.5, 0, 6.2832);
      g.fill();
    }
    if (!quiet) flashes.push({ x: x(p.lon), y: y(p.lat), t: now, name: names.get(d) ?? `DXCC ${d}` });
  }

  /** Take in the contacts up to time `t`; `quiet` (jumping) takes them in without arcs or flashes. */
  function advance(t: number, now: number, quiet: boolean) {
    const gg = glow.getContext("2d")!;
    gg.globalCompositeOperation = "lighter";
    let sampled = 0;
    while (next < pts.length && pts[next].t <= t) {
      const p = pts[next++];
      shown++;
      gg.fillStyle = `rgba(${accentRgb}, 0.07)`;
      gg.beginPath();
      gg.arc(x(p.lon), y(p.lat), 2.2, 0, 6.2832);
      gg.fill();
      const first = p.dxcc != null && !worked.has(p.dxcc);
      if (first) {
        worked.add(p.dxcc!);
        light(p.dxcc!, p, now, quiet);
      }
      // Every new country gets an arc; of the rest, a few each frame, so it stays readable.
      if (!quiet && home && (first || sampled < 3)) {
        if (!first) sampled++;
        arcs.push({ a: path(p.lat, p.lon), t: now, big: first });
      }
    }
    gg.globalCompositeOperation = "source-over";
  }

  const ARC_MS = 1400;
  const FLASH_MS = 2400;

  function draw(now: number) {
    const c = canvas;
    if (!c || !ready) return;
    const g = c.getContext("2d")!;
    g.drawImage(base, 0, 0);
    g.drawImage(glow, 0, 0);
    g.drawImage(lit, 0, 0);

    // Arcs flying out from home, a bright head with a fading tail.
    g.lineCap = "round";
    for (let i = arcs.length - 1; i >= 0; i--) {
      const a = arcs[i];
      const age = (now - a.t) / ARC_MS;
      if (age >= 1 || !a.a.length) {
        arcs.splice(i, 1);
        continue;
      }
      const head = Math.min(a.a.length - 1, Math.floor(age * 1.6 * a.a.length));
      const tail = Math.max(0, head - 14);
      g.strokeStyle = a.big ? "#ffffff" : accent;
      g.globalAlpha = (1 - age) * (a.big ? 0.95 : 0.55);
      g.lineWidth = a.big ? 2 : 1.2;
      g.beginPath();
      for (let k = tail; k <= head; k++) {
        const [px, py] = a.a[k];
        const jump = k > tail && Math.abs(px - a.a[k - 1][0]) > W / 2;
        if (k === tail || jump) g.moveTo(px, py);
        else g.lineTo(px, py);
      }
      g.stroke();
    }
    g.globalAlpha = 1;

    // A new country: a ring, and its name for a moment.
    for (let i = flashes.length - 1; i >= 0; i--) {
      const f = flashes[i];
      const age = (now - f.t) / FLASH_MS;
      if (age >= 1) {
        flashes.splice(i, 1);
        continue;
      }
      g.strokeStyle = "#ffffff";
      g.globalAlpha = 1 - age;
      g.lineWidth = 1.5;
      g.beginPath();
      g.arc(f.x, f.y, 3 + age * 26, 0, 6.2832);
      g.stroke();
      g.fillStyle = "#ffffff";
      g.font = "600 13px Segoe UI, system-ui, sans-serif";
      g.fillText(f.name, f.x + 8, f.y - 8);
    }
    g.globalAlpha = 1;

    // Home, pulsing.
    if (home) {
      const pulse = (now % 1800) / 1800;
      g.strokeStyle = accent;
      g.globalAlpha = 1 - pulse;
      g.beginPath();
      g.arc(x(home.lon), y(home.lat), 4 + pulse * 14, 0, 6.2832);
      g.stroke();
      g.globalAlpha = 1;
      g.fillStyle = accent;
      g.beginPath();
      g.arc(x(home.lon), y(home.lat), 3.5, 0, 6.2832);
      g.fill();
    }

    // The figures along the top: when, how many contacts, how many countries.
    const t = t0 + progress * (t1 - t0);
    g.fillStyle = "#06090e";
    g.fillRect(0, 0, W, TOP);
    g.fillStyle = "#ffffff";
    g.font = "700 28px Segoe UI, system-ui, sans-serif";
    g.fillText(new Date(t).toLocaleDateString("en-AU", { month: "long", year: "numeric", timeZone: "UTC" }), 22, 42);
    g.textAlign = "right";
    g.font = "700 28px Segoe UI, system-ui, sans-serif";
    g.fillStyle = accent;
    g.fillText(`${worked.size} DXCC`, W - 22, 42);
    g.fillStyle = "#cfd6dd";
    g.font = "600 20px Segoe UI, system-ui, sans-serif";
    g.fillText(`${shown.toLocaleString()} QSOs`, W - 180, 40);
    g.textAlign = "left";
    g.fillStyle = "#7d8893";
    g.font = "500 13px Segoe UI, system-ui, sans-serif";
    g.fillText(`${call || "My log"} · QSOXchange`, 22, H - 4);
    // Progress along the bottom of the band.
    g.fillStyle = "#1a2430";
    g.fillRect(0, TOP - 3, W, 3);
    g.fillStyle = accent;
    g.fillRect(0, TOP - 3, W * progress, 3);
  }

  let raf = 0;
  let lastNow = 0;
  function tick(now: number) {
    if (!playing) return;
    const dt = Math.min(100, now - lastNow);
    lastNow = now;
    progress = Math.min(1, progress + dt / (seconds * 1000));
    advance(t0 + progress * (t1 - t0), now, false);
    draw(now);
    if (progress >= 1) {
      playing = false;
      // Let the last arcs land before the video stops.
      if (recording) setTimeout(stopRecording, 1600);
      const end = performance.now() + 1600;
      const settle = (n: number) => {
        draw(n);
        if (n < end) raf = requestAnimationFrame(settle);
      };
      raf = requestAnimationFrame(settle);
      return;
    }
    raf = requestAnimationFrame(tick);
  }

  function play() {
    if (!ready) return;
    if (progress >= 1) {
      reset();
      progress = 0;
    }
    playing = true;
    lastNow = performance.now();
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(tick);
  }
  function pause() {
    playing = false;
    cancelAnimationFrame(raf);
  }

  /** Jump to a point: everything up to it is taken in at once, without arcs. */
  function seek(to: number) {
    if (!ready || recording) return;
    const t = t0 + to * (t1 - t0);
    if (t < (pts[next - 1]?.t ?? t0)) reset();
    progress = to;
    advance(t, performance.now(), true);
    draw(performance.now());
  }

  // ── Recording: the canvas, as a WebM video, from the start to the end ─────────────
  let recorder: MediaRecorder | null = null;
  let chunks: Blob[] = [];
  function record() {
    if (!canvas || !ready || recording) return;
    const types = ["video/webm;codecs=vp9", "video/webm;codecs=vp8", "video/webm"];
    const mimeType = types.find((t) => MediaRecorder.isTypeSupported(t));
    if (!mimeType) {
      saving = "This computer can't record video from the window.";
      return;
    }
    pause();
    reset();
    progress = 0;
    draw(performance.now());
    chunks = [];
    recorder = new MediaRecorder(canvas.captureStream(30), { mimeType, videoBitsPerSecond: 8_000_000 });
    recorder.ondataavailable = (e) => e.data.size && chunks.push(e.data);
    recorder.onstop = () => void keep();
    recorder.start(1000);
    recording = true;
    saving = "";
    play();
  }
  function stopRecording() {
    if (recorder && recorder.state !== "inactive") recorder.stop();
  }
  async function keep() {
    recording = false;
    const blob = new Blob(chunks, { type: "video/webm" });
    chunks = [];
    try {
      const stamp = new Date().toISOString().slice(0, 10);
      const path = await save({ title: "Save the time-lapse", defaultPath: `${call || "log"}-time-lapse-${stamp}.webm`, filters: [{ name: "WebM video", extensions: ["webm"] }] });
      if (!path) {
        saving = "Not saved.";
        return;
      }
      saving = "Saving…";
      await api.saveVideo(path, new Uint8Array(await blob.arrayBuffer()));
      saving = `Saved: ${path} (${(blob.size / 1e6).toFixed(1)} MB)`;
    } catch (e) {
      saving = `Couldn't save it: ${errorText(e)}`;
    }
  }
  function cancelRecording() {
    if (!recorder) return;
    recorder.onstop = () => {
      recording = false;
      chunks = [];
      saving = "Recording stopped: nothing saved.";
    };
    pause();
    stopRecording();
  }

  function close() {
    if (recording) cancelRecording();
    pause();
    onclose();
  }
</script>

<Modal title="Your log, as a time-lapse" onclose={close} huge>
  {#if problem}
    <p class="muted">{problem}</p>
  {:else}
    <div class="stage">
      <canvas bind:this={canvas} width={W} height={H} aria-label="Your log replayed on a world map"></canvas>
      {#if !ready}<p class="loading muted">Placing {qsos.length.toLocaleString()} contacts…</p>{/if}
    </div>
    <div class="controls">
      {#if playing}
        <button onclick={pause} disabled={recording} title="Pause">❚❚ Pause</button>
      {:else}
        <button class="primary" onclick={play} disabled={!ready || recording}>▶ {progress >= 1 ? "Play again" : progress > 0 ? "Play on" : "Play"}</button>
      {/if}
      <input
        type="range"
        min="0"
        max="1000"
        value={Math.round(progress * 1000)}
        oninput={(e) => {
          pause();
          seek(Number(e.currentTarget.value) / 1000);
        }}
        disabled={!ready || recording}
        aria-label="Where in the log"
      />
      <select bind:value={seconds} disabled={recording} aria-label="How long the whole log takes" title="How long the whole log takes to play">
        {#each DURATIONS as d (d)}<option value={d}>{d} s</option>{/each}
      </select>
      {#if recording}
        <button class="rec" onclick={cancelRecording} title="Stop recording without saving">● Recording… Stop</button>
      {:else}
        <button onclick={record} disabled={!ready} title="Play it from the start and save it as a video (WebM) to share">● Save video</button>
      {/if}
    </div>
    {#if saving}<p class="saving" class:bad={saving.startsWith("Couldn't")}>{saving}</p>{/if}
    <p class="muted small">
      Every contact in this log, in order: each leaves a faint glow where the station was (its grid square, or else
      its country's middle), new countries light up in full with their name, and arcs fly out from you to each new
      one and to some of the rest.{still ? " Windows is set to reduce animations, so play it only if you'd like to." : ""}
    </p>
  {/if}
</Modal>

<style>
  .stage {
    position: relative;
  }
  canvas {
    display: block;
    width: 100%;
    height: auto;
    border-radius: var(--radius);
    background: #06090e;
  }
  .loading {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    margin: 0;
  }
  .controls {
    display: flex;
    gap: 8px;
    align-items: center;
    margin-top: 10px;
  }
  .controls input[type="range"] {
    flex: 1;
  }
  .rec {
    color: var(--bad);
    border-color: var(--bad);
  }
  .saving {
    margin: 8px 0 0;
    font-size: 0.85rem;
    color: var(--ok);
    word-break: break-all;
  }
  .saving.bad {
    color: var(--bad);
  }
  .small {
    font-size: 0.78rem;
    margin: 8px 0 0;
  }
</style>
