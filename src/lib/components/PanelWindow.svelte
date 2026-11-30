<script lang="ts">
  import { onMount } from "svelte";
  import { emit, listen } from "@tauri-apps/api/event";
  import ScorePanel, { PANEL_TITLES, type PanelId } from "./ScorePanel.svelte";
  import { isMyCall } from "$lib/contestinfo";
  import { spotAllowed } from "$lib/spotfilter";
  import {
    api,
    applyChange,
    CLUSTER_SPOT_EVENT,
    CLUSTER_STATUS_EVENT,
    GO_TO_BAND_EVENT,
    LOG_CHANGED_EVENT,
    LOOKUP_SPOT_EVENT,
    OPEN_SETTINGS_EVENT,
    USE_SPOT_EVENT,
    type Changed,
    type ClusterStatus,
    type LogView,
    type Settings,
    type Spot,
  } from "$lib/api";

  /** One panel popped out of the main window. */
  let { id }: { id: PanelId } = $props();
  const KEEP_SPOTS = 2000;

  let view = $state<LogView | null>(null);
  let settings = $state<Settings | null>(null);
  let spots = $state<Spot[]>([]);
  let clusterStatus = $state<ClusterStatus>({ connected: false, node: "", error: null });

  async function reload() {
    view = await api.getLog();
  }

  onMount(() => {
    document.title = `QSOXchange · ${PANEL_TITLES[id] ?? "Panel"}`;
    const unlisten = [
      // A contact logged, edited or deleted arrives as just what changed; anything else (another log,
      // a new setup) as nothing, and the log is fetched again.
      listen<Changed | null>(LOG_CHANGED_EVENT, (e) => {
        if (e.payload && view) view = applyChange(view, e.payload);
        else reload();
      }),
      listen<Spot>(CLUSTER_SPOT_EVENT, (e) => (spots = [...spots.slice(-(KEEP_SPOTS - 1)), e.payload])),
      listen<ClusterStatus>(CLUSTER_STATUS_EVENT, (e) => (clusterStatus = e.payload)),
    ];
    (async () => {
      settings = await api.getSettings();
      await reload();
      spots = await api.clusterSpots();
      clusterStatus = await api.clusterStatus();
    })();
    return () => unlisten.forEach((u) => u.then((f) => f()));
  });
</script>

{#if view}
  <ScorePanel
    {view}
    check={null}
    rows={view.qsos}
    range={{ from: "", to: "" }}
    spots={settings ? spots.filter((s) => spotAllowed(s, settings!.cluster, view?.setup.station.callsign ?? '')) : spots}
    {clusterStatus}
    only={id}
    ownSpots={spots.filter((s) => isMyCall(s.call, view?.setup.station.callsign ?? ''))}
    chat={settings?.chat ?? null}
    stationCall={view.setup.station.callsign}
    onspot={(s) => emit(USE_SPOT_EVENT, s)}
    onband={(b) => emit(GO_TO_BAND_EVENT, b)}
    onlookup={(s) => emit(LOOKUP_SPOT_EVENT, s)}
    onsettings={() => emit(OPEN_SETTINGS_EVENT, "cluster")}
    alertSpotted={settings?.cluster.alert_spotted ?? true}
  />
{:else}
  <p class="empty">No log is open.</p>
{/if}

<style>
  :global(body) {
    background: var(--bg);
  }
  .empty {
    padding: 16px;
    color: var(--muted);
  }
</style>
