<script lang="ts" module>
  /** What's being celebrated: a contact that's a first with its country, band or mode, perhaps a milestone. */
  export interface Celebration {
    kind: "country" | "band" | "mode";
    call: string;
    country: string;
    dxcc: number;
    band: string;
    /** Phone, CW or Data. */
    modeName: string;
    /** Countries worked now, with this one. */
    total: number;
    /** A round number of countries just reached (100, 200 ... or the Honor Roll), if this is it. */
    milestone: number | null;
  }

  /** The milestones worth a bigger show: the DXCC award, its endorsements, and the Honor Roll. */
  export const MILESTONES = [100, 150, 200, 250, 275, 300, 331];
</script>

<script lang="ts">
  import { onMount } from "svelte";

  let { what, onclose }: { what: Celebration; onclose: () => void } = $props();

  const still = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  let canvas = $state<HTMLCanvasElement>();
  let banner = $state<HTMLElement>();

  let title = $derived(
    what.milestone
      ? what.milestone === 331
        ? "HONOR ROLL!"
        : `${what.milestone} COUNTRIES!`
      : what.kind === "country"
        ? "NEW ONE!"
        : what.kind === "band"
          ? "NEW BAND!"
          : "NEW MODE!",
  );
  let sub = $derived(
    what.kind === "country"
      ? `DXCC #${what.total} · ${what.country} · ${what.call} on ${what.band}`
      : what.kind === "band"
        ? `${what.country} on ${what.band} for the first time · ${what.call}`
        : `${what.country} on ${what.modeName} for the first time · ${what.call}`,
  );
  let big = $derived(what.kind === "country");

  onMount(() => {
    const ms = what.milestone ? 8000 : big ? 5500 : 4000;
    const done = setTimeout(onclose, ms);
    if (still || !canvas || !banner) return () => clearTimeout(done);

    // A burst of light from the banner: sparks thrown out, falling and fading.
    const c = canvas;
    const g = c.getContext("2d")!;
    const dpr = window.devicePixelRatio || 1;
    c.width = innerWidth * dpr;
    c.height = innerHeight * dpr;
    g.scale(dpr, dpr);
    const css = getComputedStyle(document.documentElement);
    const palette = [css.getPropertyValue("--accent").trim() || "#ffa630", css.getPropertyValue("--ok").trim() || "#4fc36a", "#ffffff", "#ffd84a"];
    const box = banner.getBoundingClientRect();
    const cx = box.left + box.width / 2;
    const cy = box.top + box.height / 2;
    const count = what.milestone ? 260 : big ? 150 : 70;
    type Spark = { x: number; y: number; vx: number; vy: number; life: number; color: string; size: number };
    const sparks: Spark[] = [];
    const launch = (n: number) => {
      for (let i = 0; i < n; i++) {
        const a = Math.random() * Math.PI * 2;
        const v = 2 + Math.random() * (what.milestone ? 9 : 6.5);
        sparks.push({
          x: cx + (Math.random() - 0.5) * box.width * 0.6,
          y: cy,
          vx: Math.cos(a) * v,
          vy: Math.sin(a) * v - 2.5,
          life: 1,
          color: palette[Math.floor(Math.random() * palette.length)],
          size: 1.5 + Math.random() * 2.5,
        });
      }
    };
    launch(count);
    // A milestone gets two more bursts.
    const more = what.milestone ? [setTimeout(() => launch(160), 700), setTimeout(() => launch(160), 1500)] : [];
    let raf = 0;
    let last = performance.now();
    const frame = (t: number) => {
      const dt = Math.min(50, t - last) / 16.7;
      last = t;
      g.clearRect(0, 0, innerWidth, innerHeight);
      for (let i = sparks.length - 1; i >= 0; i--) {
        const s = sparks[i];
        s.vy += 0.12 * dt;
        s.vx *= 0.985;
        s.x += s.vx * dt;
        s.y += s.vy * dt;
        s.life -= 0.011 * dt;
        if (s.life <= 0) {
          sparks.splice(i, 1);
          continue;
        }
        g.globalAlpha = Math.min(1, s.life * 1.4);
        g.fillStyle = s.color;
        g.shadowColor = s.color;
        g.shadowBlur = 8;
        g.beginPath();
        g.arc(s.x, s.y, s.size, 0, 6.2832);
        g.fill();
      }
      g.shadowBlur = 0;
      g.globalAlpha = 1;
      if (sparks.length || more.length) raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    return () => {
      clearTimeout(done);
      more.forEach(clearTimeout);
      cancelAnimationFrame(raf);
    };
  });
</script>

<canvas class="sparks" bind:this={canvas} aria-hidden="true"></canvas>
<button class="banner" class:big class:milestone={!!what.milestone} class:still bind:this={banner} onclick={onclose} title="Click to close" aria-live="polite">
  <span class="title">{title}</span>
  <span class="sub">{sub}</span>
</button>

<style>
  .sparks {
    position: fixed;
    inset: 0;
    width: 100vw;
    height: 100vh;
    z-index: 60;
    pointer-events: none;
  }
  .banner {
    all: unset;
    position: fixed;
    z-index: 61;
    left: 50%;
    top: 22%;
    transform: translate(-50%, -50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    padding: 14px 34px 16px;
    border-radius: 14px;
    border: 2px solid var(--accent);
    background: color-mix(in srgb, var(--panel) 88%, transparent);
    box-shadow:
      0 0 24px color-mix(in srgb, var(--accent) 55%, transparent),
      0 12px 40px rgb(0 0 0 / 0.45);
    backdrop-filter: blur(4px);
    cursor: pointer;
    animation: pop 0.6s cubic-bezier(0.2, 1.4, 0.4, 1) both, fade 0.5s ease-in both;
    animation-delay: 0s, var(--leave, 3.5s);
    text-align: center;
  }
  .banner.big {
    --leave: 5s;
  }
  .banner.milestone {
    --leave: 7.5s;
    border-color: var(--ok);
    box-shadow:
      0 0 40px color-mix(in srgb, var(--ok) 60%, transparent),
      0 12px 40px rgb(0 0 0 / 0.45);
  }
  .title {
    font-size: 1.9rem;
    font-weight: 900;
    letter-spacing: 0.12em;
    color: var(--accent);
    text-shadow: 0 0 16px color-mix(in srgb, var(--accent) 70%, transparent);
  }
  .big .title {
    font-size: 2.6rem;
  }
  .milestone .title {
    font-size: 3rem;
    color: var(--ok);
    text-shadow: 0 0 20px color-mix(in srgb, var(--ok) 70%, transparent);
  }
  .sub {
    font-size: 1rem;
    font-weight: 600;
    color: var(--fg);
  }
  @keyframes pop {
    from {
      transform: translate(-50%, -50%) scale(0.4);
      opacity: 0;
    }
    to {
      transform: translate(-50%, -50%) scale(1);
      opacity: 1;
    }
  }
  @keyframes fade {
    to {
      opacity: 0;
    }
  }
  .banner.still {
    animation: none;
  }
</style>
