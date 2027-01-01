<script lang="ts">
  import { untrack } from "svelte";
  import Brand from "./Brand.svelte";
  import Modal from "./Modal.svelte";
  import LookupSettings, { INTEGRATIONS, type Integration } from "./LookupSettings.svelte";
  import { DEFAULT_CHAT_SERVER } from "$lib/api";
  import type { BackupConfig, ChatConfig, ClubLogConfig, ClusterConfig, EqslConfig, LotwConfig, QrzConfig, Settings, Station, WsjtxConfig } from "$lib/api";

  let {
    settings,
    onfinish,
    onradio,
  }: {
    settings: Settings;
    /** Done or skipped: the settings with what was filled in (the guide marked done). */
    onfinish: (settings: Settings) => void;
    /** Done, then set up the radio. */
    onradio: () => void;
  } = $props();

  type Step = "welcome" | "station" | "online" | "cluster" | "chat" | "extras" | "done";
  const STEPS: [Step, string][] = [
    ["welcome", "Welcome"],
    ["station", "Your station"],
    ["online", "Online logbooks"],
    ["cluster", "DX cluster"],
    ["chat", "Chat"],
    ["extras", "Backups & updates"],
    ["done", "Ready"],
  ];

  const copy = <T,>(v: T): T => structuredClone($state.snapshot(v) as T);
  let station = $state<Station>(untrack(() => copy(settings.station)));
  let qrz = $state<QrzConfig>(untrack(() => copy(settings.qrz)));
  let clublog = $state<ClubLogConfig>(untrack(() => copy(settings.clublog)));
  let lotw = $state<LotwConfig>(untrack(() => copy(settings.lotw)));
  let eqsl = $state<EqslConfig>(untrack(() => copy(settings.eqsl)));
  let cluster = $state<ClusterConfig>(untrack(() => copy(settings.cluster)));
  let chat = $state<ChatConfig>(untrack(() => copy(settings.chat)));
  let wsjtx = $state<WsjtxConfig>(untrack(() => copy(settings.wsjtx)));
  let backup = $state<BackupConfig>(untrack(() => copy(settings.backup)));
  let checkUpdates = $state(untrack(() => settings.check_updates));
  let checkIn = $state(untrack(() => settings.check_in ?? true));

  let step = $state<Step>("welcome");
  let index = $derived(STEPS.findIndex(([s]) => s === step));
  let integration = $state<Integration>("qrz");
  /** What's wrong on the station step, shown once Next is pressed. */
  let stationProblem = $state("");

  /** A callsign: a prefix ending in a digit, then a suffix with a letter (VK2ABC, 3B9KW, K1A),
   * with an optional portable prefix or suffix (VK9/VK2ABC, VK2ABC/P). */
  const CALL = /^([A-Z0-9]{1,4}\/)?[A-Z0-9]{1,3}[0-9][A-Z0-9]{0,3}[A-Z](\/[A-Z0-9]{1,4})?$/;
  const LOCATOR = /^[A-R]{2}[0-9]{2}([A-X]{2}([0-9]{2})?)?$/;

  function checkStation(): string {
    const call = station.callsign.trim().toUpperCase();
    if (!call) return "Your callsign is needed: it's what the log, the cluster and the chat use.";
    if (!CALL.test(call)) return `${call} doesn't look like a callsign.`;
    const loc = station.locator.trim().toUpperCase();
    if (loc && !LOCATOR.test(loc)) return `${loc} doesn't look like a grid locator (e.g. QF56 or QF56od).`;
    const email = station.email.trim();
    if (email && !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(email)) return `${email} doesn't look like an email address.`;
    return "";
  }

  function go(to: number) {
    if (step === "station" && to > index) {
      stationProblem = checkStation();
      if (stationProblem) return;
    }
    stationProblem = "";
    step = STEPS[Math.max(0, Math.min(STEPS.length - 1, to))][0];
  }

  /** Everything filled in so far, as settings. */
  function result(): Settings {
    const s = copy(settings);
    const call = station.callsign.trim().toUpperCase();
    // A callsign that doesn't look right isn't kept: the log setup will ask for it.
    const goodCall = CALL.test(call) ? call : s.station.callsign;
    s.station = {
      ...copy(station),
      callsign: goodCall,
      operators: station.operators.trim().toUpperCase(),
      locator: LOCATOR.test(station.locator.trim().toUpperCase()) ? station.locator.trim().toUpperCase() : s.station.locator,
      name: station.name.trim(),
      email: station.email.trim(),
    };
    s.qrz = copy(qrz);
    s.clublog = { ...copy(clublog), callsign: clublog.callsign.trim() || goodCall };
    s.lotw = {
      ...copy(lotw),
      callsign: lotw.callsign.trim().toUpperCase(),
      station_location: lotw.station_location.trim(),
      tqsl_path: lotw.tqsl_path.trim(),
    };
    s.eqsl = { ...copy(eqsl), username: eqsl.username.trim().toUpperCase(), qth_nickname: eqsl.qth_nickname.trim() };
    s.cluster = copy(cluster);
    s.chat = { ...copy(chat), server: chat.server.trim() || DEFAULT_CHAT_SERVER };
    s.wsjtx = copy(wsjtx);
    s.backup = { ...copy(backup), folder: backup.folder.trim(), keep: Math.max(1, Math.round(Number(backup.keep)) || 20) };
    s.check_updates = checkUpdates;
    s.check_in = checkIn;
    s.welcome_done = true;
    return s;
  }

  const finish = () => onfinish(result());
  const noop = () => {};
</script>

<Modal title="Set up QSOXchange" onclose={finish} wide>
  <ol class="steps" aria-label="Setup steps">
    {#each STEPS as [id, label], i (id)}
      <li class:on={i === index} class:past={i < index}>
        <button onclick={() => (i < index || id === "welcome" ? go(i) : undefined)} disabled={i > index} aria-current={i === index ? "step" : undefined}>
          <span class="n">{i < index ? "✓" : i + 1}</span>{label}
        </button>
      </li>
    {/each}
  </ol>

  <div class="pane">
    {#if step === "welcome"}
      <div class="welcome">
        <h3><Brand size={34} /></h3>
        <p class="lead">Welcome! A few questions to get you on the air.</p>
        <p>
          This guide sets up your station details, the online logbooks you use (QRZ.com, Club Log, LoTW), the DX
          cluster, the chat and backups. Every step can be skipped, and everything can be changed later under
          <strong>Settings</strong>.
        </p>
        <p class="muted">It takes about two minutes. Have your callsign, grid locator and any logbook passwords handy.</p>
      </div>
    {:else if step === "station"}
      <p class="intro">
        These fill in each new log, the Cabrillo file a contest needs, and how you sign in to the cluster and chat.
        Only your callsign is needed now.
      </p>
      <div class="grid">
        <label>Callsign *
          <input class="mono" bind:value={station.callsign} autocapitalize="characters" placeholder="VK2ABC" autocomplete="off" />
        </label>
        <label>Grid locator
          <input class="mono" bind:value={station.locator} maxlength="8" placeholder="QF56od" autocomplete="off" />
        </label>
        <label>Name <input bind:value={station.name} autocomplete="name" /></label>
        <label>Email <input type="email" bind:value={station.email} autocomplete="email" /></label>
        <label>Club <input bind:value={station.club} /></label>
        <label>Operators <input class="mono" bind:value={station.operators} placeholder="For multi-op: VK2ABC VK2XYZ" /></label>
        <label class="wide">Address <input bind:value={station.address} autocomplete="street-address" /></label>
        <label>City <input bind:value={station.city} autocomplete="address-level2" /></label>
        <label>State <input bind:value={station.state} autocomplete="address-level1" /></label>
        <label>Postcode <input bind:value={station.postcode} autocomplete="postal-code" /></label>
        <label>Country <input bind:value={station.country} autocomplete="country-name" /></label>
      </div>
      <p class="muted small">Name, email and address go in Cabrillo headers; most contests ask for them.</p>
      {#if stationProblem}<p class="bad" role="alert">{stationProblem}</p>{/if}
    {:else if step === "online"}
      <p class="intro">
        Look up callsigns on QRZ.com, and send your contacts to Club Log and LoTW. Set up the ones you use; leave the
        others.
      </p>
      <div class="subtabs" role="tablist">
        {#each INTEGRATIONS as [id, label] (id)}
          <button role="tab" aria-selected={integration === id} class:on={integration === id} onclick={() => (integration = id)}>{label}</button>
        {/each}
      </div>
      {#key integration}
        <LookupSettings
          section={integration}
          bind:qrz
          bind:cluster
          bind:clublog
          bind:chat
          bind:wsjtx
          bind:backup
          bind:lotw
          bind:eqsl
          stationCall={station.callsign.trim().toUpperCase()}
          logOpen={false}
          onlogchange={noop}
        />
      {/key}
    {:else if step === "cluster" || step === "chat"}
      <p class="intro">
        {#if step === "cluster"}
          Spots from other stations, live on the band map, the spectrum and the world map.
        {:else}
          Talk with other QSOXchange stations. Your callsign is registered to this computer the first time you join, and
          the chat's operator may need to approve it.
        {/if}
      </p>
      <LookupSettings
        section={step}
        bind:qrz
        bind:cluster
        bind:clublog
        bind:chat
        bind:wsjtx
        bind:backup
        bind:lotw
        bind:eqsl
        stationCall={station.callsign.trim().toUpperCase()}
        logOpen={false}
        onlogchange={noop}
      />
    {:else if step === "extras"}
      <LookupSettings
        section="backup"
        bind:qrz
        bind:cluster
        bind:clublog
        bind:chat
        bind:wsjtx
        bind:backup
        bind:lotw
        bind:eqsl
        stationCall={station.callsign.trim().toUpperCase()}
        logOpen={false}
        onlogchange={noop}
      />
      <h3>Updates</h3>
      <label class="check">
        <input type="checkbox" bind:checked={checkUpdates} />
        Look for a new version when QSOXchange starts
      </label>
      <p class="muted small">When there is one, an Update button appears in the toolbar. Nothing installs without you.</p>
      <h3>Anonymous check-in</h3>
      <label class="check">
        <input type="checkbox" bind:checked={checkIn} />
        Say once a day, anonymously, that this copy is in use
      </label>
      <p class="muted small">
        A random ID made for this copy, QSOXchange's version, your system and its version, where it came from and your
        system's language: how many use QSOXchange, on what, and which languages to translate into. No callsign, no
        position, nothing from your logs. You can turn it off any time in About.
      </p>
    {:else}
      <div class="welcome">
        <h3>You're set up{station.callsign.trim() ? `, ${station.callsign.trim().toUpperCase()}` : ""}.</h3>
        <p>Next, QSOXchange asks where to keep your logs, then you make your first log: a general logbook, or a contest.</p>
        <p>
          To log the frequency and mode straight from your radio, set it up now, or any time with the
          <strong>Radio…</strong> button.
        </p>
        <p class="muted small">Run this guide again from <strong>About</strong>.</p>
      </div>
    {/if}
  </div>

  {#snippet footer()}
    {#if step === "welcome"}
      <button onclick={finish}>Skip setup</button>
      <button class="primary" onclick={() => go(1)}>Get started</button>
    {:else if step === "done"}
      <button onclick={() => go(index - 1)}>Back</button>
      <span class="spacer"></span>
      <button onclick={() => { finish(); onradio(); }}>Set up my radio…</button>
      <button class="primary" onclick={finish}>Finish</button>
    {:else}
      <button onclick={finish} title="Keep what's filled in so far and close the guide">Skip the rest</button>
      <span class="spacer"></span>
      <button onclick={() => go(index - 1)}>Back</button>
      {#if step !== "station"}<button onclick={() => go(index + 1)}>Skip this step</button>{/if}
      <button class="primary" onclick={() => go(index + 1)}>Next</button>
    {/if}
  {/snippet}
</Modal>

<style>
  .steps {
    display: flex;
    gap: 2px;
    list-style: none;
    margin: 0 0 12px;
    padding: 2px;
    background: var(--readout-bg);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }
  .steps li {
    flex: 1;
    min-width: 0;
  }
  .steps button {
    all: unset;
    box-sizing: border-box;
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    padding: 4px 2px;
    border-radius: 2px;
    font-size: 0.72rem;
    font-weight: 600;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .steps li.past button {
    color: var(--fg);
    cursor: pointer;
  }
  .steps li.on button {
    background: var(--accent);
    color: var(--panel);
  }
  .steps button:focus-visible {
    outline: 2px solid var(--accent);
  }
  .n {
    display: inline-grid;
    place-items: center;
    width: 1.4em;
    height: 1.4em;
    border-radius: 50%;
    border: 1px solid currentColor;
    font-size: 0.65rem;
    flex: none;
  }
  .pane {
    min-height: 330px;
    max-height: 62vh;
    overflow: auto;
  }
  .welcome {
    text-align: center;
    padding: 18px 24px;
  }
  .welcome h3 {
    margin: 6px 0 14px;
  }
  .lead {
    font-size: 1.05rem;
    font-weight: 600;
  }
  .intro {
    margin: 0 0 10px;
    font-size: 0.9rem;
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px 12px;
  }
  .grid label,
  .check {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.8rem;
    color: var(--label);
  }
  .grid .wide {
    grid-column: 1 / -1;
  }
  .check {
    flex-direction: row;
    align-items: center;
    gap: 6px;
    color: var(--fg);
    font-size: 0.9rem;
  }
  h3 {
    font-size: 0.9rem;
    margin: 14px 0 6px;
  }
  .subtabs {
    display: flex;
    gap: 4px;
    margin-bottom: 8px;
  }
  .subtabs button.on {
    background: var(--accent);
    color: var(--panel);
  }
  .muted {
    color: var(--muted);
  }
  .small {
    font-size: 0.8rem;
  }
  .bad {
    color: var(--bad);
    font-size: 0.85rem;
  }
  .spacer {
    flex: 1;
  }
</style>
