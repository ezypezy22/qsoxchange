<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import { api, dateText, errorText, hhmm } from "$lib/api";
  import { bandOfKhz, parseFreqKhz } from "$lib/bands";

  let {
    call: initialCall = "",
    freqKhz = null,
    comment: initialComment = "",
    quick = false,
    worked = null,
    connected,
    onsent,
    onclose,
  }: {
    /** The call on the entry line, to start from. */
    call?: string;
    /** The radio's frequency, if it's connected, to start from. */
    freqKhz?: number | null;
    /** A comment to start from: the entry line's, or the contact's mode. */
    comment?: string;
    /** Opened to spot a station already chosen (from the entry line or the log): the cursor starts in the
     * comment, and one press of Spot (or Enter) sends it. Opened blank, the first press asks first. */
    quick?: boolean;
    /** When the contact being spotted was made, from the log: a spot says it's on the air now. */
    worked?: string | null;
    /** Whether the DX cluster is connected. */
    connected: boolean;
    /** The spot went out: the line that was sent. */
    onsent: (line: string) => void;
    onclose: () => void;
  } = $props();

  let call = $state(untrack(() => initialCall.trim().toUpperCase()));
  let freqText = $state(untrack(() => (freqKhz != null ? freqKhz.toFixed(1) : "")));
  let comment = $state(untrack(() => initialComment.slice(0, 30)));
  /** A spot goes out to everyone on the cluster: the first click asks, the second sends. */
  let armed = $state(false);
  let sending = $state(false);
  let error = $state("");

  /** In capitals, however it's typed: the box only shows capitals (CSS), so the caret isn't moved by rewriting the text. */
  let callUp = $derived(call.trim().toUpperCase());
  let khz = $derived(parseFreqKhz(freqText));
  let band = $derived(khz != null ? bandOfKhz(khz) : null);
  let callOk = $derived(/^[A-Z0-9/]{3,}$/.test(callUp) && /\d/.test(callUp) && /[A-Z]/.test(callUp));
  let ready = $derived(connected && callOk && khz != null && !sending);
  /** The line as the cluster will get it (the comment cut to 30 characters, as it is on the way out). */
  let line = $derived(
    khz != null && callOk ? `DX ${khz.toFixed(1)} ${callUp} ${comment.replace(/[\u0000-\u001f\u007f]/g, "").slice(0, 30).trim()}`.trim() : "",
  );

  // Changing anything takes the first click back, and clears the last error. The call as it will be sent, not as typed:
  // putting it in capitals when the box loses focus (as the click on Send does) is no change, and mustn't disarm it.
  $effect(() => {
    callUp;
    freqText;
    comment;
    armed = false;
    error = "";
  });

  async function send() {
    if (!ready || khz == null) return;
    if (!armed && !quick) {
      armed = true;
      return;
    }
    sending = true;
    try {
      onsent(await api.clusterSpot(callUp, khz, comment.trim()));
    } catch (e) {
      error = errorText(e);
      armed = false;
    } finally {
      sending = false;
    }
  }
</script>

<Modal title="Spot a station" {onclose}>
  <form
    class="form"
    onsubmit={(e) => {
      e.preventDefault();
      send();
    }}
  >
    <div class="row">
      <label>
        Call
        <!-- svelte-ignore a11y_autofocus -->
        <input class="mono call" bind:value={call} onblur={() => (call = callUp)} autofocus={!quick} spellcheck="false" autocomplete="off" />
      </label>
      <label>
        Frequency (kHz, or MHz)
        <input class="mono" bind:value={freqText} placeholder="14195.0 or 14.195" inputmode="decimal" spellcheck="false" autocomplete="off" />
      </label>
    </div>
    <p class="hint">
      {#if khz != null}
        {khz.toLocaleString("en-AU", { maximumFractionDigits: 1 })} kHz{band ? ` · ${band}` : ""}
        {#if !band}<span class="warn"> · not in a band the app knows: check it</span>{/if}
      {:else}
        A frequency, in kHz (14195) or MHz (14.195).
      {/if}
    </p>
    <label>
      Comment (up to 30 characters)
      <!-- svelte-ignore a11y_autofocus -->
      <input bind:value={comment} maxlength="30" placeholder="e.g. FT8 -12dB, up 1, 5/9" spellcheck="false" autocomplete="off" autofocus={quick} />
    </label>
    {#if line}<p class="line mono" title="What the cluster will receive">{line}</p>{/if}
    {#if worked && Date.now() - Date.parse(worked) > 2 * 3_600_000}
      <p class="warn">Worked {dateText(worked)} {hhmm(worked)}: a spot tells everyone it's on the air now.</p>
    {/if}
    {#if !connected}
      <p class="error">Not connected to a DX cluster: turn it on under Settings › DX cluster.</p>
    {:else if callUp && !callOk}
      <p class="hint">That doesn't look like a callsign yet.</p>
    {/if}
    {#if error}<p class="error">{error}</p>{/if}
    <!-- Enter inside the form asks, and again sends (or sends at once, when the station was chosen first). -->
    <button type="submit" hidden aria-hidden="true" tabindex="-1">Spot</button>
  </form>

  {#snippet footer()}
    <button onclick={onclose}>Cancel</button>
    <button class="primary" class:armed onclick={send} disabled={!ready}>
      {sending ? "Sending…" : armed || quick ? "Send to everyone on the cluster" : "Spot"}
    </button>
  {/snippet}
</Modal>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.8rem;
    color: var(--label);
  }
  .row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  input.call {
    text-transform: uppercase;
  }
  .hint {
    margin: 0;
    font-size: 0.8rem;
    color: var(--muted);
  }
  .warn {
    color: var(--bad);
  }
  .line {
    margin: 0;
    padding: 4px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--readout-bg, var(--bg));
    font-size: 0.85rem;
  }
  .error {
    margin: 0;
    color: var(--bad);
    font-size: 0.85rem;
  }
  /* The second click is the one that sends. */
  .armed {
    background: var(--bad);
    color: var(--bg);
    font-weight: 600;
  }
</style>
