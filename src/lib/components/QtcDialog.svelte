<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import { api, errorText, type Changed, type QtcOffer } from "$lib/api";

  let {
    defaultTo,
    bands,
    modes,
    band,
    mode,
    freqKhz,
    onsent,
    onclose,
  }: {
    /** The station to send to, to start with: usually the one just worked. */
    defaultTo: string;
    bands: string[];
    modes: string[];
    band: string;
    mode: string;
    freqKhz: number | null;
    /** The QTCs were logged: the rows and new score. */
    onsent: (change: Changed) => void;
    onclose: () => void;
  } = $props();

  // What the window opens with; after that they're the operator's to change.
  let to = $state(untrack(() => defaultTo.toUpperCase()));
  let useBand = $state(untrack(() => band));
  let useMode = $state(untrack(() => mode));
  let offer = $state<QtcOffer | null>(null);
  let chosen = $state<number[]>([]);
  let error = $state("");
  let done = $state("");
  let busy = $state(false);
  let seq = 0;

  // Voice is an option, and one each operator chooses: the computer speaks a QTC over the radio.
  const VOICE_KEY = "qsoxchange.qtcVoice";
  let voice = $state(
    (() => {
      try {
        return localStorage.getItem(VOICE_KEY) === "1";
      } catch {
        return false;
      }
    })(),
  );
  function setVoice(on: boolean) {
    voice = on;
    try {
      localStorage.setItem(VOICE_KEY, on ? "1" : "0");
    } catch {
      // It's still on for this window.
    }
  }

  // Which lines have been sent, as N1MM+'s Snd buttons show you: pressing one marks that QTC as sent
  // (and, with voice on, says it), so you can see where you are in the series.
  let sentIds = $state<number[]>([]);
  let headerSent = $state(false);
  // A different series is a fresh start.
  $effect(() => {
    picked.map((c) => c.id).join(",");
    to;
    sentIds = [];
    headerSent = false;
  });

  async function snd(text: string, mark: () => void) {
    mark();
    if (voice) await say(text);
  }

  /** Say something over the radio: a line, the header, or a question to the other station. */
  async function say(text: string) {
    error = "";
    try {
      await api.qtcSpeak(text);
    } catch (e) {
      error = errorText(e);
    }
  }

  /** The most that can go in one series. */
  const SERIES_MAX = 10;
  let room = $derived(Math.min(SERIES_MAX, offer?.allowance ?? 0));
  let picked = $derived((offer?.eligible ?? []).filter((c) => chosen.includes(c.id)));

  // Look at what can be sent to this station whenever it changes.
  $effect(() => {
    const call = to.trim().toUpperCase();
    const mine = ++seq;
    offer = null;
    error = "";
    if (call.length < 3) return;
    const timer = setTimeout(async () => {
      try {
        const o = await api.qtcOffer(call);
        if (mine !== seq) return;
        offer = o;
        // The oldest contacts first: they're what's been waiting longest.
        chosen = o.eligible.slice(0, Math.min(SERIES_MAX, o.allowance)).map((c) => c.id);
      } catch (e) {
        if (mine === seq) error = errorText(e);
      }
    }, 150);
    return () => clearTimeout(timer);
  });

  /** Take the oldest contacts, as many as asked for, as N1MM+ does when you give it a count. */
  function takeCount(n: number) {
    if (!offer) return;
    const count = Math.max(0, Math.min(Number.isFinite(n) ? Math.floor(n) : 0, room, offer.eligible.length));
    chosen = offer.eligible.slice(0, count).map((c) => c.id);
  }

  function toggle(id: number) {
    if (chosen.includes(id)) chosen = chosen.filter((x) => x !== id);
    else if (chosen.length < room) chosen = [...chosen, id];
  }

  async function send() {
    if (!offer || !picked.length) return;
    busy = true;
    error = "";
    try {
      const text = picked.map((c) => `${c.time} ${c.call} ${c.serial}`).join(", ");
      const n = offer.series;
      const change = await api.qtcSend(to.trim().toUpperCase(), picked.map((c) => c.id), useBand, useMode, freqKhz);
      onsent(change);
      sentIds = [];
      headerSent = false;
      done = `QTC ${n}/${picked.length} to ${to.trim().toUpperCase()} logged: ${text}`;
      // What's left for this station, and the next series.
      const call = to.trim().toUpperCase();
      offer = await api.qtcOffer(call);
      chosen = offer.eligible.slice(0, Math.min(SERIES_MAX, offer.allowance)).map((c) => c.id);
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title="Send QTCs" {onclose} wide>
  <div class="qtc">
    <div class="row">
      <label>
        Send to
        <input class="mono" bind:value={to} oninput={() => (to = to.toUpperCase())} autocomplete="off" spellcheck="false" />
      </label>
      <label>
        Band
        <select bind:value={useBand}>
          {#each bands as b (b)}<option value={b}>{b}</option>{/each}
        </select>
      </label>
      <label>
        Mode
        <select bind:value={useMode}>
          {#each modes as m (m)}<option value={m}>{m}</option>{/each}
        </select>
      </label>
    </div>

    <label class="voice">
      <input type="checkbox" checked={voice} onchange={(e) => setVoice(e.currentTarget.checked)} />
      Use voice: the computer says each QTC over the radio, through the voice keyer's output and key
    </label>

    {#if error}<p class="bad">{error}</p>{/if}
    {#if done}<p class="ok">{done}</p>{/if}

    {#if offer}
      <p class="muted">
        This will be <strong>QTC {offer.series}/{picked.length}</strong>. {to.trim().toUpperCase()} can be sent
        <strong>{offer.allowance}</strong> more QTC{offer.allowance === 1 ? "" : "s"} (ten in all), up to {SERIES_MAX} at a time, and
        there are {offer.eligible.length} contacts to report.
      </p>
      <label class="count">
        How many QTCs to send (the oldest contacts are taken)
        <input
          type="number"
          min="0"
          max={Math.min(room, offer.eligible.length)}
          value={picked.length}
          oninput={(e) => takeCount(Number(e.currentTarget.value))}
        />
      </label>
      <p class="muted small">Or tick the contacts you want yourself: {picked.length} of {room}.</p>
      {#if offer.eligible.length}
        <div class="list" role="group" aria-label="Contacts that can be reported">
          {#each offer.eligible as c (c.id)}
            <label class="item" class:on={chosen.includes(c.id)}>
              <input type="checkbox" checked={chosen.includes(c.id)} onchange={() => toggle(c.id)} disabled={!chosen.includes(c.id) && chosen.length >= room} />
              <span class="mono">{c.time}</span>
              <span class="mono call">{c.call}</span>
              <span class="mono">{c.serial}</span>
              <span class="muted">{c.band}</span>
            </label>
          {/each}
        </div>
      {:else}
        <p class="muted">Every contact has been reported, or is with that station.</p>
      {/if}
      {#if picked.length}
        <div class="read" aria-label="To read out">
          <div class="head">
            <span>QTC {offer.series}/{picked.length}</span>
            {#if voice}
              <button class="snd" onclick={() => say("Are you ready for QTC")}>R U QRV</button>
            {/if}
            <button class="snd" class:sent={headerSent} onclick={() => snd(`QTC ${offer!.series} ${picked.length}`, () => (headerSent = true))}>
              {headerSent ? "✓ " : ""}Snd Hdr
            </button>
            {#if voice}
              <button class="snd" onclick={() => api.keyerStop()}>Stop</button>
            {/if}
            <span class="tally">
              Sent {sentIds.length} of {picked.length}
              {#if sentIds.length || headerSent}
                <button class="link" onclick={() => ((sentIds = []), (headerSent = false))}>Clear</button>
              {/if}
            </span>
          </div>
          {#each picked as c, i (c.id)}
            <div class="line" class:sent={sentIds.includes(c.id)}>
              <span class="mono">{c.time} {c.call} {c.serial}</span>
              <button
                class="snd"
                class:sent={sentIds.includes(c.id)}
                title={voice ? "Say this QTC and mark it sent" : "Mark this QTC as sent"}
                onclick={() => snd(`${c.time} ${c.call} ${c.serial}`, () => (sentIds = [...new Set([...sentIds, c.id])]))}
              >
                {sentIds.includes(c.id) ? "✓ " : ""}Snd {i + 1}
              </button>
            </div>
          {/each}
        </div>
      {/if}
    {:else if to.trim().length >= 3 && !error}
      <p class="muted">Looking…</p>
    {:else if !error}
      <p class="muted">Enter the station to send QTCs to: a European station you've worked.</p>
    {/if}
  </div>

  {#snippet footer()}
    <button onclick={onclose}>Close</button>
    <button class="primary" onclick={send} disabled={busy || !picked.length}>Log QTC{picked.length ? ` (${picked.length})` : ""}</button>
  {/snippet}
</Modal>

<style>
  .qtc {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: min(560px, 85vw);
  }
  .row {
    display: flex;
    gap: 12px;
    flex-wrap: wrap;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.8rem;
    color: var(--label);
  }
  .row input {
    width: 12ch;
    font-size: 1.1rem;
  }
  .count {
    flex-direction: row;
    align-items: center;
    gap: 10px;
    color: var(--fg);
  }
  .count input {
    width: 5ch;
    font-size: 1rem;
  }
  .small {
    font-size: 0.78rem;
  }
  p {
    margin: 2px 0;
    font-size: 0.88rem;
  }
  .muted {
    color: var(--muted);
  }
  .bad {
    color: var(--bad);
  }
  .ok {
    color: var(--ok);
    font-weight: 600;
  }
  .list {
    max-height: 220px;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: 4px;
  }
  .item {
    flex-direction: row;
    align-items: center;
    gap: 10px;
    padding: 3px 8px;
    font-size: 0.9rem;
    color: var(--fg);
    cursor: pointer;
  }
  .item.on {
    background: var(--highlight);
  }
  .item .call {
    min-width: 9ch;
    font-weight: 600;
  }
  .read {
    border: 1px solid var(--accent);
    border-radius: 4px;
    padding: 6px 10px;
    font-size: 1.05rem;
    line-height: 1.5;
  }
  .voice {
    flex-direction: row;
    align-items: center;
    gap: 8px;
    color: var(--fg);
    font-size: 0.82rem;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .snd {
    padding: 1px 8px;
    font-size: 0.75rem;
  }
  /* A QTC that's been sent is greyed out. Its button still works, to send it again if asked. */
  .snd.sent {
    background: var(--panel-2);
    border-color: var(--border);
    color: var(--muted);
    opacity: 0.7;
  }
  .line.sent .mono {
    color: var(--muted);
    opacity: 0.55;
    text-decoration: line-through;
  }
  .link {
    all: unset;
    cursor: pointer;
    margin-left: 6px;
    color: var(--accent);
    text-decoration: underline;
  }
  .tally {
    margin-left: auto;
    font-size: 0.72rem;
    font-weight: 600;
    letter-spacing: 0;
    text-transform: none;
    color: var(--muted);
  }
  .read .head {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.75rem;
    font-weight: 700;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--label);
  }
</style>
