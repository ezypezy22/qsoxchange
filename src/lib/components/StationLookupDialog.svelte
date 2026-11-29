<script lang="ts">
  import { onMount } from "svelte";
  import Modal from "./Modal.svelte";
  import { api, errorText, hhmm, type Place, type QrzInfo, type Spot } from "$lib/api";
  import { compass, miles, path, toLocator, type LatLon } from "$lib/geo";
  import { locatorToLatLon } from "$lib/contestinfo";

  let {
    spot,
    myLocator,
    myCall,
    qrzEnabled,
    onwork,
    onclose,
  }: {
    spot: Spot;
    /** Your own grid locator, to measure from. */
    myLocator: string;
    myCall: string;
    qrzEnabled: boolean;
    onwork: (spot: Spot) => void;
    onclose: () => void;
  } = $props();

  let loading = $state(true);
  let info = $state<QrzInfo | null>(null);
  let place = $state<Place | null>(null);
  let error = $state("");

  /** The part of a portable call that names the station, for a second try. */
  const base = (call: string) => call.split("/").sort((a, b) => b.length - a.length)[0];

  onMount(async () => {
    try {
      place = await api.callPlace(spot.call);
      if (qrzEnabled) {
        // Looked up through your QRZ.com login: the website itself isn't opened.
        info = await api.qrzLookup(spot.call);
        if (!info && spot.call.includes("/")) info = await api.qrzLookup(base(spot.call));
      }
    } catch (e) {
      error = errorText(e);
    } finally {
      loading = false;
    }
  });

  /** Where the station is, as precisely as is known, and where that came from. */
  let there = $derived.by((): { at: LatLon; source: string } | null => {
    if (info?.lat != null && info?.lon != null) return { at: { lat: info.lat, lon: info.lon }, source: "QRZ.com" };
    const g = info?.grid ? locatorToLatLon(info.grid) : null;
    if (g) return { at: g, source: `the middle of grid square ${info!.grid}` };
    return place ? { at: { lat: place.lat, lon: place.lon }, source: `the middle of ${place.country}, the country file's position` } : null;
  });

  let here = $derived(locatorToLatLon(myLocator));
  let route = $derived(here && there ? path(here, there.at) : null);

  const ns = (lat: number) => `${Math.abs(lat).toFixed(2)}°${lat >= 0 ? "N" : "S"}`;
  const ew = (lon: number) => `${Math.abs(lon).toFixed(2)}°${lon >= 0 ? "E" : "W"}`;
  const km = (n: number) => Math.round(n).toLocaleString();
  const deg = (n: number) => `${Math.round(n)}° ${compass(n)}`;

  let address = $derived([info?.city, info?.state, info?.country].filter(Boolean).join(", "));
</script>

<Modal title={spot.call} {onclose}>
  <div class="card">
    <p class="spotline muted">
      Spotted on <span class="mono">{spot.freq_khz.toFixed(1)}</span>{spot.band ? ` (${spot.band})` : ""} by {spot.spotter} at {hhmm(spot.time)}{spot.comment
        ? ` · “${spot.comment}”`
        : ""}
    </p>

    {#if spot.dxpedition}
      <p class="dxp">DXpedition to {spot.dxpedition.entity}, until {spot.dxpedition.end}{spot.dxpedition.qsl ? ` · QSL ${spot.dxpedition.qsl}` : ""}</p>
    {/if}

    {#if loading}
      <p class="muted">Looking up {spot.call}…</p>
    {:else}
      <h4>Station</h4>
      {#if info}
        <dl>
          {#if info.name}<dt>Name</dt><dd><b>{info.name}</b></dd>{/if}
          {#if address}<dt>QTH</dt><dd>{address}</dd>{/if}
          {#if info.grid}<dt>Grid</dt><dd class="mono">{info.grid}</dd>{/if}
          {#if info.lat != null && info.lon != null}<dt>Position</dt><dd class="mono">{ns(info.lat)} {ew(info.lon)}</dd>{/if}
        </dl>
        {#if !info.grid && info.lat == null}
          <p class="muted small">QRZ.com gives only a name and country for this callsign: its position and grid need an XML Logbook Data subscription.</p>
        {/if}
      {:else if !qrzEnabled}
        <p class="muted">
          QRZ.com lookups are off. Turn them on under Settings → QRZ.com to see their name and QTH here.
        </p>
      {:else}
        <p class="muted">QRZ.com has no record of {spot.call}.</p>
      {/if}
      {#if place}
        <dl>
          <dt>DXCC entity</dt><dd>{place.country}</dd>
        </dl>
      {/if}
      {#if error}<p class="bad">{error}</p>{/if}

      <h4>From you{myCall ? ` (${myCall})` : ""}</h4>
      {#if !here}
        <p class="muted">Enter your grid locator in the log's setup to see the distance and heading from you.</p>
      {:else if !route || !there}
        <p class="muted">No position is known for {spot.call}, so there's nothing to measure to.</p>
      {:else}
        <dl>
          <dt>Your grid</dt><dd class="mono">{myLocator.toUpperCase()} · {ns(here.lat)} {ew(here.lon)}</dd>
          <dt>Their grid</dt><dd class="mono">{info?.grid || toLocator(there.at)} · {ns(there.at.lat)} {ew(there.at.lon)}</dd>
          <dt>Distance</dt><dd><b>{km(route.shortKm)} km</b> ({km(miles(route.shortKm))} mi) short path</dd>
          <dt>Beam heading</dt><dd><b>{deg(route.shortBearing)}</b> short path</dd>
          <dt></dt><dd class="muted">{km(route.longKm)} km ({km(miles(route.longKm))} mi), <b>{deg(route.longBearing)}</b> long path</dd>
        </dl>
        <p class="muted small">Measured to {there.source}.</p>
      {/if}
    {/if}
  </div>

  {#snippet footer()}
    <button onclick={onclose}>Close</button>
    <button
      class="primary"
      onclick={() => {
        onclose();
        onwork(spot);
      }}>Work {spot.call}</button
    >
  {/snippet}
</Modal>

<style>
  .card {
    min-width: min(420px, 80vw);
  }
  p {
    margin: 2px 0;
    font-size: 0.9rem;
  }
  .muted {
    color: var(--muted);
  }
  .small {
    font-size: 0.78rem;
  }
  .bad {
    color: var(--bad);
  }
  .dxp {
    color: var(--accent);
    font-weight: 600;
  }
  .spotline {
    font-size: 0.82rem;
  }
  h4 {
    margin: 12px 0 4px;
    padding-top: 8px;
    border-top: 1px solid var(--border);
    font-size: 0.72rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.07em;
    color: var(--label);
  }
  dl {
    display: grid;
    grid-template-columns: 7.5em 1fr;
    gap: 3px 10px;
    margin: 0;
    font-size: 0.92rem;
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
  }
</style>
