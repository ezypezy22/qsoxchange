<script lang="ts">
  import { onMount, untrack, type Snippet } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import {
    api,
    cwKeyId,
    errorText,
    expandCw,
    recordingName,
    CW_MAX_WPM,
    CW_MIN_WPM,
    KEYER_STATUS_EVENT,
    type CwMacros,
    type KeyerConfig,
    type KeyerStatus,
    type KeySet,
  } from "$lib/api";

  let {
    config,
    phone,
    cw = false,
    macros,
    call,
    freqHz = null,
    onchange,
    onsettings,
    tools,
    activity = $bindable(null),
    keySet = $bindable(null),
  }: {
    config: KeyerConfig;
    /** Voice messages only play in phone modes. */
    phone: boolean;
    /** In CW the F-keys send the CW messages instead. */
    cw?: boolean;
    /** What the CW macros stand for. */
    macros: CwMacros;
    /** The call being typed: typing one stops CQ repeat, as in N1MM. */
    call: string;
    /** The radio's frequency, when it's connected: tuning away from the run
     * frequency switches to S&P, as in N1MM. */
    freqHz?: number | null;
    /** Save a change to the keyer settings (a new recording, the repeat time). */
    onchange: (config: KeyerConfig) => void;
    /** Open the voice keyer settings: a right-click on an F-key. */
    onsettings?: () => void;
    /** More buttons at the end of the row (the entry line's Stop, Wipe and the rest). */
    tools?: Snippet;
    /** What the keyer is doing, for the entry line's status line to show: none when it's idle. */
    activity?: { kind: "rec" | "tx" | "repeat" | "note"; text: string } | null;
    /** Run or S&P, as the keyer has it now, for the entry line to log with. */
    keySet?: KeySet | null;
  } = $props();

  let set = $state<KeySet>("run");
  $effect(() => {
    keySet = set;
  });
  /** Where Run was chosen (the Run button or Alt+U): the CQ frequency. F1 doesn't
   * move it, so sending CQ on a spot you're pouncing on can't change what Run means. */
  let runHz: number | null = null;
  /** Tuning more than this far from the CQ frequency means searching and pouncing. */
  const RUN_TOLERANCE_HZ = 200;

  /** Run mode at the frequency you're on now: the Run button and Alt+U. */
  function goRun() {
    set = "run";
    runHz = untrack(() => freqHz);
  }

  // As in N1MM: tuning away from the CQ frequency switches to S&P (stopping
  // CQ repeat), and tuning back to it switches back to Run.
  $effect(() => {
    const hz = freqHz;
    if (hz == null || runHz == null) return;
    const away = Math.abs(hz - runHz) > RUN_TOLERANCE_HZ;
    untrack(() => {
      if (away && set === "run") {
        set = "sp";
        if (repeat) stopRepeat();
      } else if (!away && set === "sp") {
        set = "run";
      }
    });
  });
  let repeat = $state(false);
  let status = $state<KeyerStatus>({ playing: null, recording: null, finished: null, error: null });
  let note = $state("");
  let repeatInput: HTMLInputElement | undefined = $state();
  /** The next CQ when repeating, and when it's due. */
  let repeatTimer: ReturnType<typeof setTimeout> | undefined;
  let nextCq = $state<number | null>(null);

  let busy = $derived(!!status.playing || !!status.recording);
  /** The keys of a set as the bar shows them: the CW messages in CW, else the recordings. */
  function keysOf(which: KeySet) {
    if (cw) {
      return (which === "run" ? config.cw.run : config.cw.sp).map((m, i) => ({
        label: m.label,
        ready: !!m.text.trim(),
        id: cwKeyId(which, i),
      }));
    }
    return (which === "run" ? config.run : config.sp).map((m) => ({ label: m.label, ready: !!m.file, id: m.file }));
  }
  let messages = $derived(keysOf(set));
  /** What the status calls the CQ key while it plays: CQ repeat waits for it to finish. */
  let cqFile = $derived(keysOf("run")[0]?.id ?? "");
  let active = $derived(phone || cw);
  // What the keyer is doing, handed to the entry line's status line.
  $effect(() => {
    activity = status.recording
      ? { kind: "rec", text: `● Recording ${set === "run" ? "Run" : "S&P"} key: press Ctrl+Shift+F-key or Esc to stop` }
      : status.playing
        ? { kind: "tx", text: `${cw ? "sending" : "playing"} ${playingLabel} · Esc stops` }
        : repeat
          ? { kind: "repeat", text: `${nextCq ? "CQ again shortly" : "CQ repeat on: F1 to start"} · Esc or typing a call stops it` }
          : note
            ? { kind: "note", text: note }
            : null;
  });

  let playingLabel = $derived.by(() => {
    const p = status.playing;
    if (!p) return "";
    const key = [...keysOf("run"), ...keysOf("sp")].find((k) => k.id && p.endsWith(k.id));
    return key?.label || p.split(/[\\/]/).pop() || "";
  });

  onMount(() => {
    const unlisten = listen<KeyerStatus>(KEYER_STATUS_EVENT, (e) => {
      status = e.payload;
      if (e.payload.error) {
        note = e.payload.error;
        stopRepeat();
      }
      // The CQ ended by itself: send it again after the pause.
      if (repeat && e.payload.finished && e.payload.finished.endsWith(cqFile) && cqFile) {
        clearTimeout(repeatTimer);
        nextCq = Date.now() + config.repeat_ms;
        repeatTimer = setTimeout(() => {
          nextCq = null;
          if (repeat && !untrack(() => call).trim()) play("run", 0);
        }, config.repeat_ms);
      }
    });
    api.keyerInfo().then((i) => (status = i.status)).catch(() => {});
    return () => {
      clearTimeout(repeatTimer);
      unlisten.then((f) => f());
      api.keyerStop().catch(() => {});
    };
  });

  function stopRepeat() {
    repeat = false;
    nextCq = null;
    clearTimeout(repeatTimer);
  }

  // Starting to type a callsign stops CQ repeat.
  $effect(() => {
    if (call.trim()) untrack(() => repeat && stopRepeat());
  });

  async function play(which: KeySet, key: number) {
    // Another message ends CQ repeat, as in N1MM+: the CQ going out finishes, and this one follows it, not another CQ.
    if (repeat && !(which === "run" && key === 0)) stopRepeat();
    if (cw) return sendCw(which, key);
    if (!phone) {
      note = "The F-keys send in phone modes (recordings) and CW (typed messages)";
      return;
    }
    const msg = (which === "run" ? config.run : config.sp)[key];
    note = "";
    try {
      await api.keyerPlay(msg?.file ?? "");
    } catch (e) {
      note = errorText(e);
    }
  }

  async function sendCw(which: KeySet, key: number) {
    const msg = (which === "run" ? config.cw.run : config.cw.sp)[key];
    if (!msg?.text.trim()) {
      note = `F${key + 1} has no CW message: type one on the Keyer tab of Settings`;
      return;
    }
    note = "";
    try {
      await api.keyerSendCw(cwKeyId(which, key), expandCw(msg.text, untrack(() => macros), config.cw));
    } catch (e) {
      note = errorText(e);
    }
  }

  /** PgUp and PgDn: CW two words a minute faster or slower, as in N1MM. */
  function changeSpeed(by: number) {
    const wpm = Math.min(CW_MAX_WPM, Math.max(CW_MIN_WPM, config.cw.wpm + by));
    if (wpm !== config.cw.wpm) onchange({ ...config, cw: { ...config.cw, wpm } });
  }

  function setWpm(text: string) {
    const wpm = Math.round(Number(text));
    if (wpm >= CW_MIN_WPM && wpm <= CW_MAX_WPM) onchange({ ...config, cw: { ...config.cw, wpm } });
  }

  async function record(key: number) {
    if (cw) {
      note = "CW messages are typed, not recorded: change them on the Keyer tab of Settings";
      return;
    }
    try {
      if (status.recording) {
        await api.keyerStop();
        return;
      }
      const file = recordingName(set, key);
      const list = (set === "run" ? config.run : config.sp).map((m, i) => (i === key ? { ...m, file } : m));
      onchange({ ...config, [set]: list });
      note = "";
      await api.keyerRecord(file);
    } catch (e) {
      note = errorText(e);
    }
  }

  async function stopAll() {
    stopRepeat();
    try {
      await api.keyerStop();
    } catch (e) {
      note = errorText(e);
    }
  }

  function setRepeatSeconds(text: string) {
    const s = Number(text);
    if (s > 0 && s <= 60) onchange({ ...config, repeat_ms: Math.round(s * 1000) });
  }

  /** Function keys work anywhere in the window except in a dialog. */
  function onkeydown(e: KeyboardEvent) {
    const fkey = /^F([1-9]|1[0-2])$/.exec(e.key);
    if (fkey) {
      // Keep the browser's own F-keys (F5 reload, F7 caret browsing) out of the way.
      e.preventDefault();
      if (document.querySelector("[role=dialog]")) return;
      const key = Number(fkey[1]) - 1;
      if ((e.ctrlKey || e.metaKey) && e.shiftKey) record(key);
      else if (e.shiftKey) play(set === "run" ? "sp" : "run", key);
      else if (key === 0) {
        // F1 is CQ: it always switches to Run, but leaves the run frequency where it was.
        set = "run";
        play("run", 0);
      } else play(set, key);
      return;
    }
    if (document.querySelector("[role=dialog]")) return;
    if (cw && (e.key === "PageUp" || e.key === "PageDown") && !e.ctrlKey && !e.altKey && !e.metaKey) {
      e.preventDefault();
      changeSpeed(e.key === "PageUp" ? 2 : -2);
      return;
    }
    if (e.key === "Escape" && (busy || repeat)) {
      // Stop transmitting first; the entry line only clears on the next Esc.
      e.preventDefault();
      e.stopPropagation();
      stopAll();
    } else if (e.altKey && e.code === "KeyR") {
      e.preventDefault();
      if (repeat) stopRepeat();
      else repeat = true;
    } else if ((e.ctrlKey || e.metaKey) && e.code === "KeyR") {
      e.preventDefault();
      repeatInput?.focus();
      repeatInput?.select();
    } else if (e.altKey && e.code === "KeyU") {
      e.preventDefault();
      if (set === "run") set = "sp";
      else goRun();
    }
  }

  function label(i: number) {
    return messages[i]?.label || "";
  }
</script>

<svelte:window onkeydowncapture={onkeydown} />

<div class="bar" class:off={!active}>
  <div class="sets" role="radiogroup" aria-label="Operating mode" title="Run or Search & Pounce messages (Alt+U)">
    <button class="set" class:on={set === "run"} role="radio" aria-checked={set === "run"} onclick={goRun} tabindex="-1"
      >Run</button
    >
    <button class="set sp" class:on={set === "sp"} role="radio" aria-checked={set === "sp"} onclick={() => (set = "sp")} tabindex="-1"
      >S&amp;P</button
    >
  </div>
  <div class="keys" class:sp={set === "sp"}>
    {#each messages as m, i (i)}
      <button
        class="key"
        class:playing={!!status.playing && m.ready && status.playing.endsWith(m.id)}
        class:recording={!cw && !!status.recording && status.recording.endsWith(recordingName(set, i))}
        class:empty={!m.ready}
        onclick={() => (i === 0 ? ((set = "run"), play("run", 0)) : play(set, i))}
        oncontextmenu={(e) => {
          if (!onsettings) return;
          e.preventDefault();
          onsettings();
        }}
        title="{(cw
          ? m.ready
            ? `Send: ${expandCw((set === 'run' ? config.cw.run : config.cw.sp)[i].text, macros, config.cw)}`
            : 'No CW message: type one on the Keyer tab of Settings'
          : m.ready
            ? `Play ${m.id}`
            : 'Not recorded: Ctrl+Shift+F' + (i + 1) + ' records it') + ' · right-click for the keyer settings'}"
        tabindex="-1"
      >
        <span class="f">F{i + 1}</span>
        <span class="label">{label(i)}</span>
      </button>
    {/each}
  </div>
  <button
    class="repeat"
    class:on={repeat}
    onclick={() => (repeat ? stopRepeat() : (repeat = true))}
    title="CQ repeat: F1 again after the pause, until you type a call or press Esc (Alt+R)"
    tabindex="-1">⟳ CQ</button
  >
  <label class="every" title="Pause between CQs (Ctrl+R)">
    <input
      bind:this={repeatInput}
      type="number"
      min="0.5"
      max="60"
      step="0.5"
      value={config.repeat_ms / 1000}
      onchange={(e) => setRepeatSeconds(e.currentTarget.value)}
      onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
    />s
  </label>
  {#if cw}
    <label class="every wpm" title="CW speed in words per minute (PgUp faster, PgDn slower)">
      <input
        type="number"
        min={CW_MIN_WPM}
        max={CW_MAX_WPM}
        step="1"
        value={config.cw.wpm}
        onchange={(e) => setWpm(e.currentTarget.value)}
        onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
      />wpm
    </label>
  {/if}
  {#if tools}<div class="tools">{@render tools()}</div>{/if}
</div>

<style>
  /* Everything in one row, as in N1MM's compact layout: Run and S&P, the twelve F-keys, CQ repeat, then the tools.
     On a narrow window the keys fold into two rows of six. */
  .bar {
    container-type: inline-size;
    display: flex;
    gap: 5px;
    align-items: stretch;
  }
  .sets {
    flex: none;
    display: flex;
    gap: 4px;
    align-items: center;
  }
  .bar.off .keys {
    opacity: 0.55;
  }
  .keys {
    flex: 1 1 auto;
    min-width: 0;
    display: grid;
    grid-template-columns: repeat(12, minmax(0, 1fr));
    gap: 4px;
  }
  @container (max-width: 1100px) {
    .keys {
      grid-template-columns: repeat(6, minmax(0, 1fr));
    }
  }
  .tools {
    flex: none;
    display: flex;
    gap: 4px;
    align-items: center;
    margin-left: 4px;
    padding-left: 8px;
    border-left: 1px solid var(--border);
  }
  button {
    font-size: 0.78rem;
    padding: 3px 4px;
  }
  .key {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    line-height: 1.2;
    padding: 4px 6px;
  }
  .key .f {
    font-size: 0.68rem;
    color: var(--muted);
    font-weight: 700;
  }
  .key .label {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* Coloured pills: Run blue, S&P green. Empty keys are a softer shade; a key that's playing glows. */
  .keys {
    --key: var(--accent);
  }
  .keys.sp {
    --key: var(--ok);
  }
  .key {
    border-radius: 10px;
    background: color-mix(in srgb, var(--key) 24%, var(--panel));
    border: 1px solid color-mix(in srgb, var(--key) 60%, var(--border));
    transition:
      background 0.15s,
      box-shadow 0.15s;
  }
  .key:hover {
    background: color-mix(in srgb, var(--key) 36%, var(--panel));
  }
  .key .f {
    color: var(--key);
  }
  .key .label {
    font-weight: 600;
  }
  .key.empty {
    background: color-mix(in srgb, var(--key) 9%, var(--panel));
    border-color: color-mix(in srgb, var(--key) 30%, var(--border));
  }
  .key.empty .label {
    color: var(--muted);
    font-weight: 400;
  }
  .key.playing {
    --key: var(--bad);
    background: color-mix(in srgb, var(--bad) 35%, var(--panel));
    border-color: var(--bad);
    animation: glow 1.2s ease-in-out infinite;
  }
  .key.recording {
    --key: var(--bad);
    border-color: var(--bad);
    animation: glow 0.8s ease-in-out infinite;
  }
  @keyframes glow {
    0%,
    100% {
      box-shadow: 0 0 4px 1px color-mix(in srgb, var(--key) 55%, transparent);
    }
    50% {
      box-shadow: 0 0 14px 4px color-mix(in srgb, var(--key) 85%, transparent);
    }
  }
  .set {
    flex: 0 0 auto;
    min-width: 3.6em;
    padding: 3px 10px;
    font-weight: 700;
    border-radius: 10px;
    --key: var(--accent);
  }
  .set.sp {
    --key: var(--ok);
  }
  .set.on {
    background: color-mix(in srgb, var(--key) 30%, var(--panel));
    border-color: var(--key);
    color: var(--fg);
    box-shadow: 0 0 10px 2px color-mix(in srgb, var(--key) 60%, transparent);
  }
  .repeat {
    flex: none;
    align-self: center;
    border-radius: 10px;
    white-space: nowrap;
  }
  .repeat.on {
    background: color-mix(in srgb, var(--warn) 28%, var(--panel));
    border-color: var(--warn);
    --key: var(--warn);
    animation: glow 1.6s ease-in-out infinite;
  }
  .every {
    flex: none;
    display: flex;
    align-items: center;
    gap: 2px;
    font-size: 0.78rem;
    color: var(--muted);
  }
  .every input {
    width: 3.6em;
    padding: 2px 4px;
    font-size: 0.78rem;
  }
</style>
