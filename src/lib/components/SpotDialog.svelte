<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import { api, dateText, errorText, hhmm } from "$lib/api";
  import { bandOfKhz, parseFreqKhz } from "$lib/bands";
  import { parkProgram, parkRefs, PARK_REF, summitRef } from "$lib/exchange";

  let {
    call: initialCall = "",
    freqKhz = null,
    comment: initialComment = "",
    quick = false,
    worked = null,
    mode: initialMode = "",
    reference: initialReference = "",
    spotter = "",
    self = false,
    contest = false,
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
    /** The contact's mode, for a spot to POTA or ParksnPeaks, which ask for one. */
    mode?: string;
    /** The park or summit the station is at, when it's known (a park spot clicked, a hunter's contact): the
     * activation box starts ticked with it. */
    reference?: string;
    /** Your callsign, as the spotter of an activation sent to POTA or ParksnPeaks. */
    spotter?: string;
    /** Spotting yourself (#126): said so, with a word on contests' rules. */
    self?: boolean;
    /** The open log is a contest's. */
    contest?: boolean;
    /** Whether the DX cluster is connected. */
    connected: boolean;
    /** The spot went out: what was sent where, and whether any of it failed. */
    onsent: (said: string, problem?: boolean) => void;
    onclose: () => void;
  } = $props();

  let call = $state(untrack(() => initialCall.trim().toUpperCase()));
  let freqText = $state(untrack(() => (freqKhz != null ? freqKhz.toFixed(1) : "")));
  let comment = $state(untrack(() => initialComment.slice(0, 30)));
  /** A park or summit activation: the reference goes at the start of the cluster's comment, and a park also to its
   * program's spots (POTA's, or ParksnPeaks' for WWFF), as hunters look there. */
  let activation = $state(untrack(() => !!initialReference.trim()));
  let refText = $state(untrack(() => initialReference.trim().toUpperCase()));
  let modeText = $state(untrack(() => initialMode.trim().toUpperCase()));
  /** A spot goes out to everyone on the cluster: the first click asks, the second sends. */
  let armed = $state(false);
  let sending = $state(false);
  let error = $state("");

  /** In capitals, however it's typed: the box only shows capitals (CSS), so the caret isn't moved by rewriting the text. */
  let callUp = $derived(call.trim().toUpperCase());
  let khz = $derived(parseFreqKhz(freqText));
  let band = $derived(khz != null ? bandOfKhz(khz) : null);
  let callOk = $derived(/^[A-Z0-9/]{3,}$/.test(callUp) && /\d/.test(callUp) && /[A-Z]/.test(callUp));
  /** The activation's reference in its usual form, a summit's or one park's; null if it isn't one yet. */
  let reference = $derived.by(() => {
    if (!activation) return null;
    const summit = summitRef(refText);
    if (summit) return summit;
    const parks = parkRefs(refText);
    return parks.length === 1 && PARK_REF.test(parks[0]) ? parks[0] : null;
  });
  let program = $derived(reference == null ? null : summitRef(reference) ? "SOTA" : parkProgram(reference));
  /** Where else the activation goes: POTA's spots, or ParksnPeaks' for WWFF. SOTA and AUSParks take spots only
   * signed in to their own websites, so those go to the cluster alone. */
  let site = $derived(program === "POTA" ? "pota.app" : program === "WWFF" ? "ParksnPeaks" : null);
  /** What goes before the comment on the cluster, as hunters filter for it: "POTA US-0034", "SOTA W4C/CM-001". */
  let prefix = $derived(
    reference == null ? "" : `${program === "AUSPARKS" ? "AUSParks" : program} ${reference}`,
  );
  let clusterComment = $derived(
    `${prefix} ${comment.replace(/[\u0000-\u001f\u007f]/g, "").trim()}`.trim().slice(0, 30).trim(),
  );
  let activationOk = $derived(!activation || (reference != null && (!site || !!modeText.trim())));
  let ready = $derived((connected || !!site) && callOk && khz != null && activationOk && !sending);
  /** The line as the cluster will get it (the comment cut to 30 characters, as it is on the way out). */
  let line = $derived(khz != null && callOk ? `DX ${khz.toFixed(1)} ${callUp} ${clusterComment}`.trim() : "");
  /** Where it goes, for the button. */
  let where = $derived(connected && site ? `the cluster and ${site}` : site && !connected ? site : "everyone on the cluster");
  /** The park's name, to see the reference is the one meant. */
  let parkName = $state("");
  $effect(() => {
    const r = reference;
    parkName = "";
    if (!r || program === "SOTA") return;
    api
      .parkLookup([r])
      .then(([p]) => {
        if (r === reference) parkName = p?.name ?? "";
      })
      .catch(() => {});
  });

  // Changing anything takes the first click back, and clears the last error. The call as it will be sent, not as typed:
  // putting it in capitals when the box loses focus (as the click on Send does) is no change, and mustn't disarm it.
  $effect(() => {
    callUp;
    freqText;
    comment;
    activation;
    refText;
    modeText;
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
    // Each place on its own: one that fails doesn't stop the other, and both are said.
    const done: string[] = [];
    const failed: string[] = [];
    if (connected) {
      try {
        done.push(await api.clusterSpot(callUp, khz, clusterComment));
      } catch (e) {
        failed.push(`DX cluster: ${errorText(e)}`);
      }
    }
    if (site && reference) {
      try {
        const [said] = await api.parkSpot([
          { activator: callUp, spotter, reference, freq_khz: khz, mode: modeText.trim(), comment: comment.trim() },
        ]);
        (said?.startsWith("✗") ? failed : done).push((said ?? "").replace(/^✗\s*/, ""));
      } catch (e) {
        failed.push(`${site}: ${errorText(e)}`);
      }
    }
    sending = false;
    armed = false;
    if (!done.length) {
      error = failed.join(". ");
      return;
    }
    onsent([...done, ...failed.map((f) => `not sent: ${f}`)].join(" · "), failed.length > 0);
  }
</script>

<Modal title={self ? "Spot yourself" : "Spot a station"} {onclose}>
  <form
    class="form"
    onsubmit={(e) => {
      e.preventDefault();
      send();
    }}
  >
    {#if self}
      <p class="hint">
        Your own call on the DX cluster, with the radio's frequency: add a comment ("CQ", "QRV for VK/ZL"…). Some cluster
        nodes don't pass self-spots on: if yours doesn't show in the cluster, that may be why.{#if contest}
          <b class="warn">Many contests don't allow self-spotting, or only in some categories: check this one's rules first.</b>{/if}
      </p>
    {/if}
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
    <label class="check" title="The station is activating a park (POTA, WWFF/VKFF, AUSParks) or a summit (SOTA)">
      <input type="checkbox" bind:checked={activation} /> POTA/SOTA activation
    </label>
    {#if activation}
      <div class="row">
        <label>
          Park or summit
          <input
            class="mono call"
            bind:value={refText}
            onblur={() => (refText = reference ?? refText.trim().toUpperCase())}
            placeholder="US-0034, VKFF-0195, W4C/CM-001"
            spellcheck="false"
            autocomplete="off"
          />
        </label>
        {#if site}
          <label>
            Mode (for {site})
            <input class="mono call" bind:value={modeText} placeholder="SSB, CW, FT8" spellcheck="false" autocomplete="off" />
          </label>
        {/if}
      </div>
      <p class="hint">
        {#if reference}
          {program === "AUSPARKS" ? "AUSParks" : program} {reference}{parkName ? ` · ${parkName}` : ""}.
          {#if site}
            Also spotted on {site}, as {spotter || "you"}.
          {:else if program === "SOTA"}
            Spotted on the cluster only: SOTAwatch takes spots only signed in to its website.
          {:else}
            Spotted on the cluster only: AUSParks takes spots only signed in to ausparks.com.
          {/if}
          {#if site === "ParksnPeaks"}(Needs your ParksnPeaks user ID and API key, under Settings › Integrations.){/if}
        {:else if refText.trim()}
          <span class="warn">That isn't a park (US-0034, VKFF-0195, AUS-0133) or summit (W4C/CM-001) reference yet.</span>
        {:else}
          The park or summit they're at: it goes at the start of the cluster comment, and a POTA or VKFF park to its spots too.
        {/if}
      </p>
    {/if}
    {#if line}<p class="line mono" title="What the cluster will receive">{connected ? line : "(not connected to a DX cluster)"}</p>{/if}
    {#if worked && Date.now() - Date.parse(worked) > 2 * 3_600_000}
      <p class="warn">Worked {dateText(worked)} {hhmm(worked)}: a spot tells everyone it's on the air now.</p>
    {/if}
    {#if !connected && site}
      <p class="hint">Not connected to a DX cluster: it goes to {site} only.</p>
    {:else if !connected}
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
      {sending ? "Sending…" : armed || quick ? `Send to ${where}` : "Spot"}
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
  label.check {
    flex-direction: row;
    align-items: center;
    gap: 6px;
    font-size: 0.85rem;
    color: inherit;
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
