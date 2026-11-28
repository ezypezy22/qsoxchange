<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import LogSetupForm from "./LogSetupForm.svelte";
  import LookupSettings from "./LookupSettings.svelte";
  import type { ClubLogConfig, ClusterConfig, ContestDef, LogSetup, LogView, QrzConfig, Settings } from "$lib/api";

  /** App-wide settings on the Lookups tab. */
  export type Lookups = { qrz: QrzConfig; cluster: ClusterConfig; clublog: ClubLogConfig };

  let {
    contests,
    log,
    settings,
    tab: firstTab = "log",
    onsave,
    onlogchange,
    onctychange,
    oncodeschange,
    onclose,
  }: {
    contests: ContestDef[];
    /** The log's setup, or a new log's; none when no log is open, for the Lookups tab alone. */
    log: { initial: LogSetup; isNew: boolean } | null;
    settings: Settings;
    tab?: "log" | "lookups";
    /** The log's checked setup (none without a log), and the lookup settings (none for a new log). */
    onsave: (setup: LogSetup | null, lookups: Lookups | null) => void;
    onlogchange: (view: LogView) => void;
    onctychange?: () => void;
    oncodeschange?: () => void;
    onclose: () => void;
  } = $props();

  // A new log is set up on its own; lookups are for the logs you have.
  const hasLog = untrack(() => !!log);
  const hasLookups = untrack(() => !log?.isNew);
  let tab = $state(untrack(() => (hasLog && (firstTab === "log" || !hasLookups) ? "log" : "lookups")));

  let form = $state<LogSetupForm>();
  let qrz = $state(untrack(() => $state.snapshot(settings.qrz)) as QrzConfig);
  let cluster = $state(untrack(() => $state.snapshot(settings.cluster)) as ClusterConfig);
  let clublog = $state(untrack(() => $state.snapshot(settings.clublog)) as ClubLogConfig);

  function save() {
    let setup: LogSetup | null = null;
    if (hasLog) {
      setup = form?.save() ?? null;
      if (!setup) {
        // Show what needs fixing.
        tab = "log";
        return;
      }
    }
    const lookups = hasLookups
      ? {
          qrz: $state.snapshot(qrz) as QrzConfig,
          cluster: $state.snapshot(cluster) as ClusterConfig,
          clublog: { ...($state.snapshot(clublog) as ClubLogConfig), callsign: clublog.callsign.trim() || settings.station.callsign },
        }
      : null;
    onsave(setup, lookups);
  }
</script>

<Modal title={log?.isNew ? "New log" : !hasLog ? "Settings" : "Setup"} {onclose} wide>
  {#if hasLog && hasLookups}
    <div class="tabs" role="tablist">
      <button role="tab" aria-selected={tab === "log"} class:on={tab === "log"} onclick={() => (tab = "log")}>Log setup</button>
      <button role="tab" aria-selected={tab === "lookups"} class:on={tab === "lookups"} onclick={() => (tab = "lookups")}
        >Settings</button
      >
    </div>
  {/if}
  <!-- Both stay mounted, so switching tabs keeps what's been typed. -->
  {#if log}
    <div hidden={tab !== "log"}>
      <LogSetupForm bind:this={form} {contests} initial={log.initial} isNew={log.isNew} />
    </div>
  {/if}
  {#if hasLookups}
    <div hidden={tab !== "lookups"}>
      <LookupSettings
        bind:qrz
        bind:cluster
        bind:clublog
        stationCall={settings.station.callsign}
        logOpen={hasLog}
        {onlogchange}
        {onctychange}
        {oncodeschange}
      />
    </div>
  {/if}

  {#snippet footer()}
    <button onclick={onclose}>Cancel</button>
    <button class="primary" onclick={save}>{log?.isNew ? "Create log…" : "Save"}</button>
  {/snippet}
</Modal>

<style>
  .tabs {
    display: flex;
    gap: 4px;
    padding: 3px;
    margin-bottom: 14px;
    background: var(--readout-bg);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    width: fit-content;
  }
  .tabs button {
    all: unset;
    cursor: pointer;
    padding: 6px 18px;
    font-size: 0.9rem;
    font-weight: 600;
    color: var(--muted);
    border-radius: calc(var(--radius) - 1px);
  }
  .tabs button:hover {
    color: var(--fg);
  }
  .tabs button.on {
    color: var(--panel);
    background: var(--accent);
  }
  .tabs button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
</style>
