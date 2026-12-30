<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import { api, errorText, type RigModel, type RotatorConfig, type RotatorKind, type RotatorStatus, type SerialPort } from "$lib/api";
  import { degText, rotatorPrefs } from "$lib/rotator.svelte";

  let {
    initial,
    status,
    onconnect,
    onclose,
    inline = false,
  }: {
    initial: RotatorConfig;
    status: RotatorStatus;
    onconnect: (config: RotatorConfig) => void;
    onclose: () => void;
    /** Shown as a tab of Settings, not a window of its own. */
    inline?: boolean;
  } = $props();

  let config = $state<RotatorConfig>(untrack(() => $state.snapshot(initial)) as RotatorConfig);

  // A GS-232A controller's TCP port is whatever's set in it (the ARCO's Control protocol): none assumed.
  const defaultPorts: Record<RotatorKind, number> = { none: 0, hamlib: 0, rotctld: 4533, pst_rotator: 12000, gs232_tcp: 0 };
  const bauds = [1200, 2400, 4800, 9600, 19200, 38400, 57600, 115200];

  let models = $state<RigModel[]>([]);
  let modelsError = $state("");
  let ports = $state<SerialPort[]>([]);
  let search = $state("");
  let otherPort = $state(false);

  let modelName = $derived.by(() => {
    const m = models.find((x) => x.id === config.model);
    return m ? `${m.mfg} ${m.model}` : "";
  });
  let shownModels = $derived.by(() => {
    const words = search.toLowerCase().split(/\s+/).filter(Boolean);
    return models.filter((m) => {
      const text = `${m.mfg} ${m.model} ${m.id}`.toLowerCase();
      return words.every((w) => text.includes(w));
    });
  });
  /** A serial server on the network, as host:port (10.0.0.5:10010), rather than a serial port's name. */
  const isNetwork = (name: string) => /^[^\s/\\:]+:\d{1,5}$/.test(name.trim());
  let portMissing = $derived(!!config.serial_port && !isNetwork(config.serial_port) && !ports.some((p) => p.path === config.serial_port));

  async function loadHamlib() {
    modelsError = "";
    try {
      [models, ports] = await Promise.all([models.length ? models : api.rotatorModels(), api.serialPorts()]);
    } catch (e) {
      modelsError = errorText(e);
    }
  }

  $effect(() => {
    if (config.kind === "hamlib") untrack(loadHamlib);
  });

  const MAX_PRESETS = 8;
  function addPreset() {
    if (rotatorPrefs.presets.length < MAX_PRESETS) rotatorPrefs.presets.push({ label: "New", az: 0 });
  }

  function kindChanged() {
    if (defaultPorts[config.kind]) config.port = defaultPorts[config.kind];
  }

  function portChanged(e: Event) {
    const value = (e.currentTarget as HTMLSelectElement).value;
    otherPort = value === "";
    if (!otherPort) config.serial_port = value;
  }
</script>

<Modal title="Rotator control" {onclose} {inline}>
  <div class="form">
    <label>
      Connect via
      <select bind:value={config.kind} onchange={kindChanged}>
        <option value="none">No rotator</option>
        <option value="hamlib">Controller on a USB or serial port (Hamlib)</option>
        <option value="rotctld">Hamlib rotctld already running</option>
        <option value="pst_rotator">PstRotator</option>
        <option value="gs232_tcp">GS-232A on the network (microHAM ARCO)</option>
      </select>
    </label>
    {#if config.kind === "hamlib"}
      {#if modelsError}
        <p class="bad">{modelsError}</p>
      {:else}
        <label>
          Rotator model {#if modelName}<span class="muted">— {modelName}</span>{/if}
          <input bind:value={search} placeholder="Search, e.g. GS-232 or SPID" />
          <select class="models" size="7" bind:value={config.model}>
            {#each shownModels as m (m.id)}
              <option value={m.id}>{m.mfg} {m.model}</option>
            {/each}
          </select>
        </label>
        <div class="row">
          <label>
            Serial port
            <select value={otherPort ? "" : config.serial_port} onchange={portChanged}>
              {#if !config.serial_port && !otherPort}
                <option value={config.serial_port} disabled>Choose…</option>
              {/if}
              {#each ports as p (p.path)}
                <option value={p.path}>{p.label}</option>
              {/each}
              {#if isNetwork(config.serial_port) && !otherPort}
                <option value={config.serial_port}>{config.serial_port} (network)</option>
              {/if}
              {#if portMissing && !otherPort}
                <option value={config.serial_port}>{config.serial_port} (not found)</option>
              {/if}
              <option value="">Other…</option>
            </select>
          </label>
          <button class="refresh" onclick={async () => (ports = await api.serialPorts())} title="Look for serial ports again">Refresh</button>
        </div>
        {#if otherPort}
          <label>
            Port name
            <input class="mono" bind:value={config.serial_port} placeholder="/dev/ttyUSB0, COM4 or 10.0.0.5:10010" />
          </label>
        {/if}
        <div class="row">
          <label>
            Baud rate
            <select bind:value={config.baud}>
              <option value={0}>Controller's default</option>
              {#each bauds as b (b)}
                <option value={b}>{b}</option>
              {/each}
            </select>
          </label>
          <label>
            Poll interval (ms)
            <input type="number" bind:value={config.poll_ms} min="250" max="5000" step="250" />
          </label>
        </div>
        <label>
          Extra rotctld options
          <input class="mono" bind:value={config.rotctld_args} placeholder="optional, e.g. --set-conf=min_az=-180" />
        </label>
        <p class="hint">
          QSOXchange runs Hamlib's rotctld for you while connected. If the rotator doesn't answer, set the baud rate to
          match the controller (a GS-232 is often 9600).
        </p>
        <p class="hint">
          A controller on the network through a serial server (such as a Lantronix XPort): choose <strong>Other…</strong>
          and enter its address and port, e.g. <code>10.43.10.235:10010</code>. The baud rate is then set in the server,
          not here, and most take one connection at a time: close anything else using the controller.
        </p>
      {/if}
    {:else if config.kind !== "none"}
      <div class="row">
        <label>Host <input bind:value={config.host} /></label>
        <label>Port <input type="number" bind:value={config.port} min="1" max="65535" /></label>
      </div>
      <label>
        Poll interval (ms)
        <input type="number" bind:value={config.poll_ms} min="250" max="5000" step="250" />
      </label>
      {#if config.kind === "rotctld"}
        <p class="hint">
          For a rotctld you start yourself, e.g. on another computer:
          <code>rotctld -m 601 -r COM4 -s 9600</code>. Run <code>rotctl -l</code> to find your rotator's model number.
        </p>
      {:else if config.kind === "gs232_tcp"}
        <p class="hint">
          A controller that takes Yaesu GS-232A commands over the network, straight from QSOXchange (no Hamlib or
          PstRotator in between). On a microHAM ARCO, set its <strong>CONTROL PROTOCOL</strong> (for the LAN) to
          <strong>GS-232A</strong> and note the TCP port it gives; enter the ARCO's address and that port here. It takes up to four programs at once, so
          others can share it. Elevation is read and turned too when the controller has it. A GS-232 on a serial port
          behind a serial server (a Lantronix XPort, say) works the same way, with the server's address and port.
        </p>
      {:else}
        <p class="hint">
          In PstRotator, open Setup › UDP Control and tick it, with the port the same as here (12000 is usual). PstRotator
          answers on the next port up (12001), which QSOXchange listens on.
        </p>
      {/if}
    {/if}
    <h4>On the Rotator tile</h4>
    <div class="row" style="grid-template-columns: repeat(3, 1fr)">
      <label>
        Beamwidth (°)
        <input type="number" min="0" max="180" step="5" bind:value={rotatorPrefs.beamwidth} />
      </label>
      <label>
        Travel from (°)
        <input type="number" step="10" bind:value={rotatorPrefs.travel.min} />
      </label>
      <label>
        to (°)
        <input type="number" step="10" bind:value={rotatorPrefs.travel.max} />
      </label>
    </div>
    <p class="hint">
      Beamwidth is the width of the antenna's main lobe, drawn as a wedge on the compass (0 for just the needle). Travel
      is how far the rotator turns, as its controller counts: 0 to 360, or 0 to 450 if it overlaps north (-180 to 180 for
      some with a south stop). The ↻ and ↺ switches by 180° use it: a 180° turn that would go past either end isn't sent.
    </p>
    <div class="presets">
      {#each rotatorPrefs.presets as p, i (i)}
        <div class="preset">
          <input class="name" bind:value={p.label} maxlength="10" placeholder="Name" aria-label="Preset name" />
          <input class="deg" type="number" min="0" max="360" bind:value={p.az} aria-label="Preset heading" />°
          <button type="button" onclick={() => rotatorPrefs.presets.splice(i, 1)} aria-label="Remove {p.label}">✕</button>
        </div>
      {/each}
      <button type="button" onclick={addPreset} disabled={rotatorPrefs.presets.length >= MAX_PRESETS}>Add preset</button>
      <span class="muted">Presets are buttons on the tile that turn to a heading: a direction you often want, or where to park.</span>
    </div>
    <p class="status">
      Status:
      {#if status.connected && status.azimuth != null}
        <span class="ok">connected</span> — pointing {degText(status.azimuth)}
      {:else if status.error}
        <span class="bad">{status.error}</span>
      {:else if status.set_up}
        connecting…
      {:else}
        not connected
      {/if}
    </p>
    <p class="hint">
      Turn the antenna from the Rotator tile in the side panel (180° turns it round), from the keyboard, or by
      right-clicking a spot or a contact in the log. The keys turn it to the call on the entry line, as in N1MM+:
      Alt+J short path, Alt+L long path, and Ctrl+Alt+J stops it. Alt+T also turns it short path, and pressed again
      switches between short and long path; Shift+Alt+T is long path. (On a Mac, Alt is the Option key.)
    </p>
  </div>

  {#snippet footer()}
    {#if !inline}<button onclick={onclose}>Close</button>{/if}
    <button class="primary" onclick={() => onconnect($state.snapshot(config) as RotatorConfig)}>
      {config.kind === "none" ? "Disconnect" : "Connect"}
    </button>
  {/snippet}
</Modal>

<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.85rem;
  }
  .row {
    display: grid;
    grid-template-columns: 2fr 1fr;
    gap: 8px;
    align-items: end;
  }
  .models {
    font-size: 0.85rem;
  }
  .refresh {
    justify-self: start;
  }
  h4 {
    margin: 10px 0 2px;
    font-size: 0.8rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--label);
  }
  .presets {
    display: flex;
    flex-direction: column;
    gap: 6px;
    align-items: flex-start;
  }
  .preset {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .preset .name {
    width: 8em;
  }
  .preset .deg {
    width: 5em;
  }
  .hint {
    font-size: 0.8rem;
    color: var(--muted);
    margin: 0;
  }
  .muted {
    color: var(--muted);
  }
  .status {
    margin: 0;
    font-size: 0.85rem;
  }
  .ok {
    color: var(--ok);
  }
  .bad {
    color: var(--bad);
  }
</style>
