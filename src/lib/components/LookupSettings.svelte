<script lang="ts" module>
  export type SettingsSection = "country" | "scp" | "lists" | "qrz" | "clublog" | "confirm" | "cluster" | "chat";
  export const SECTIONS: [SettingsSection, string][] = [
    ["qrz", "QRZ.com"],
    ["clublog", "Club Log"],
    ["confirm", "Confirmations"],
    ["cluster", "DX cluster"],
    ["chat", "Chat"],
    ["country", "Country file"],
    ["scp", "Check partial"],
    ["lists", "Code lists"],
  ];
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { FILTER_BANDS, FILTER_MODES, HF_BANDS, MICROWAVE_ID } from "$lib/spotfilter";
  import { open } from "@tauri-apps/plugin-dialog";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { api, dateTimeText, errorText, zoneLabel, type ChatConfig, type ClubLogConfig, type ClusterConfig, type CodeListStatus, type LogView, type MergeSummary, type CtyStatus, type QrzConfig, type ScpStatus } from "$lib/api";

  let {
    section,
    qrz = $bindable(),
    cluster = $bindable(),
    clublog = $bindable(),
    chat = $bindable(),
    stationCall,
    logOpen,
    onlogchange,
    onctychange,
    oncodeschange,
  }: {
    /** Which settings to show. */
    section: SettingsSection;
    qrz: QrzConfig;
    cluster: ClusterConfig;
    clublog: ClubLogConfig;
    chat: ChatConfig;
    /** Logs in to the cluster when no cluster callsign is set. */
    stationCall: string;
    /** Confirmations can only be fetched into an open log. */
    logOpen: boolean;
    /** Confirmations were fetched into the log. */
    onlogchange: (view: LogView) => void;
    /** A new country file was loaded. */
    onctychange?: () => void;
    /** A new code list (e.g. Shire.db3) was loaded. */
    oncodeschange?: () => void;
  } = $props();

  /** Which online-log action is running, and what the last one said. */
  let syncBusy = $state("");
  let syncMessage = $state<Record<string, { text: string; bad: boolean }>>({});
  let scp = $state<ScpStatus | null>(null);
  let scpBusy = $state(false);
  let scpMessage = $state("");
  let scpError = $state(false);
  let cty = $state<CtyStatus | null>(null);
  let ctyBusy = $state(false);
  let ctyMessage = $state("");
  let ctyError = $state(false);
  let lists = $state<CodeListStatus[]>([]);
  let listBusy = $state("");
  let listMessage = $state<Record<string, { text: string; bad: boolean }>>({});
  let testBusy = $state(false);
  let testMessage = $state("");
  let testError = $state(false);

  onMount(async () => {
    try {
      scp = await api.scpStatus();
      cty = await api.ctyStatus();
      lists = await api.codeLists();
    } catch (e) {
      scpMessage = errorText(e);
      scpError = true;
    }
  });

  async function updateCty(action: () => Promise<CtyStatus | null>) {
    ctyBusy = true;
    ctyMessage = "";
    try {
      const s = await action();
      if (s) {
        cty = s;
        ctyMessage = `Loaded ${s.count} countries`;
        ctyError = false;
        onctychange?.();
      }
    } catch (e) {
      ctyMessage = errorText(e);
      ctyError = true;
    } finally {
      ctyBusy = false;
    }
  }

  const downloadCty = () => updateCty(api.ctyDownload);

  const importCty = () =>
    updateCty(async () => {
      const path = await open({
        title: "Import cty.csv",
        filters: [{ name: "Country file", extensions: ["csv"] }],
        multiple: false,
        directory: false,
      });
      return path ? api.ctyImport(path) : null;
    });

  async function updateList(file: string, action: () => Promise<CodeListStatus[] | null>) {
    listBusy = file;
    delete listMessage[file];
    try {
      const s = await action();
      if (s) {
        lists = s;
        const l = s.find((x) => x.file === file);
        listMessage[file] = { text: `Loaded ${l?.count ?? 0} ${l?.item ?? "code"}s`, bad: false };
        oncodeschange?.();
      }
    } catch (e) {
      listMessage[file] = { text: errorText(e), bad: true };
    } finally {
      listBusy = "";
    }
  }

  const downloadList = (file: string) => updateList(file, () => api.codeListDownload(file));

  const importList = (file: string) =>
    updateList(file, async () => {
      const ext = file.includes(".") ? file.split(".").pop()! : "";
      const path = await open({
        title: `Import ${file}`,
        filters: ext ? [{ name: file, extensions: [ext] }] : [],
        multiple: false,
        directory: false,
      });
      return path ? api.codeListImport(file, path) : null;
    });

  async function updateScp(action: () => Promise<ScpStatus | null>) {
    scpBusy = true;
    scpMessage = "";
    try {
      const s = await action();
      if (s) {
        scp = s;
        scpMessage = `Loaded ${s.count.toLocaleString()} calls`;
        scpError = false;
      }
    } catch (e) {
      scpMessage = errorText(e);
      scpError = true;
    } finally {
      scpBusy = false;
    }
  }

  const download = () => updateScp(api.scpDownload);

  const importFile = () =>
    updateScp(async () => {
      const path = await open({
        title: "Import MASTER.SCP",
        filters: [{ name: "Super Check Partial", extensions: ["scp", "SCP", "txt"] }],
        multiple: false,
        directory: false,
      });
      return path ? api.scpImport(path) : null;
    });

  async function test() {
    testBusy = true;
    testMessage = "";
    try {
      testMessage = await api.qrzTest($state.snapshot(qrz) as QrzConfig);
      testError = false;
    } catch (e) {
      testMessage = errorText(e);
      testError = true;
    } finally {
      testBusy = false;
    }
  }

  function confirmedText(s: MergeSummary): string {
    if (!s.confirmed) return "No confirmed contacts found.";
    const parts = [`${s.updated.toLocaleString()} contacts newly confirmed`];
    if (s.already) parts.push(`${s.already.toLocaleString()} already confirmed`);
    if (s.unmatched) parts.push(`${s.unmatched.toLocaleString()} not in this log`);
    return `${s.confirmed.toLocaleString()} confirmations: ${parts.join(", ")}.`;
  }

  async function sync(which: string, action: () => Promise<string>) {
    syncBusy = which;
    syncMessage[which] = { text: "", bad: false };
    try {
      syncMessage[which] = { text: await action(), bad: false };
    } catch (e) {
      syncMessage[which] = { text: errorText(e), bad: true };
    } finally {
      syncBusy = "";
    }
  }

  /** Show or hide a band's spots (a band's id, or "microwave"). */
  function setBand(id: string, on: boolean) {
    const rest = cluster.hide_bands.filter((b) => b !== id);
    cluster.hide_bands = on ? rest : [...rest, id];
  }
  function setMode(id: string, on: boolean) {
    const rest = cluster.hide_modes.filter((m) => m !== id);
    cluster.hide_modes = on ? rest : [...rest, id];
  }

  /** The Club Log settings, with the station's callsign when none is given. */
  const clublogConfig = (): ClubLogConfig => ({
    ...($state.snapshot(clublog) as ClubLogConfig),
    callsign: clublog.callsign.trim() || stationCall,
  });

  const fetchConfirmations = (which: string, fetch: () => Promise<{ summary: MergeSummary; view: LogView }>) =>
    sync(which, async () => {
      const r = await fetch();
      onlogchange(r.view);
      return confirmedText(r.summary);
    });

  function link(e: MouseEvent, url: string) {
    e.preventDefault();
    openUrl(url);
  }
</script>

  <div class="form">
    {#if section === "scp"}
    <h3>Super Check Partial</h3>
    <p class="hint">
      As you type a callsign, matching calls from MASTER.SCP and your log are shown under the entry line, with calls
      one character different (N+1) after them. Type <code>?</code> for any one character.
    </p>
    <p class="status">
      {#if scp == null}
        …
      {:else if scp.count}
        <span class="ok">{scp.count.toLocaleString()} calls</span>
        {#if scp.updated}— updated {dateTimeText(scp.updated)} {zoneLabel()}{/if}
      {:else}
        No MASTER.SCP yet: only calls in your log will be suggested.
      {/if}
    </p>
    <div class="row">
      <button onclick={download} disabled={scpBusy}>{scpBusy ? "Working…" : "Download latest"}</button>
      <button onclick={importFile} disabled={scpBusy}>Import file…</button>
    </div>
    {#if scpMessage}<p class="status" class:bad={scpError}>{scpMessage}</p>{/if}
    <p class="hint">
      Downloads from
      <a href="https://www.supercheckpartial.com" onclick={(e) => link(e, "https://www.supercheckpartial.com")}
        >supercheckpartial.com</a
      >. Update it before each contest.
    </p>
    {/if}
    {#if section === "country"}
    <h3>Country file</h3>
    <p class="hint">
      In general logs, shows each station's DXCC country, continent and zones, and whether it's a new one for you.
    </p>
    <p class="status">
      {#if cty == null}
        …
      {:else if cty.count}
        <span class="ok">{cty.count} countries</span>
        {#if cty.updated}— updated {dateTimeText(cty.updated)} {zoneLabel()}{/if}
      {:else}
        No country file yet: countries won't be shown.
      {/if}
    </p>
    <div class="row">
      <button onclick={downloadCty} disabled={ctyBusy}>{ctyBusy ? "Working…" : "Download latest"}</button>
      <button onclick={importCty} disabled={ctyBusy}>Import file…</button>
    </div>
    {#if ctyMessage}<p class="status" class:bad={ctyError}>{ctyMessage}</p>{/if}
    <p class="hint">
      Downloads cty.csv from
      <a href="https://www.country-files.com" onclick={(e) => link(e, "https://www.country-files.com")}
        >country-files.com</a
      >, updated every few weeks as DXpeditions come and go.
    </p>
    {/if}
    {#if section === "lists"}
    {#if !lists.length}<p class="hint">No contest uses a downloadable code list.</p>{/if}
    {#each lists as l (l.file)}
      <h3>{l.contests.join(", ")} list</h3>
      <p class="hint">
        Checks the {l.item} codes received and sent in {l.contests.join(" and ")}, shows which {l.item} each code
        is, and lists matching {l.item}s as you type a code or place.
      </p>
      <p class="status">
        {#if l.count}
          <span class="ok">{l.count} {l.item}s</span>
          {#if l.updated}— updated {dateTimeText(l.updated)} {zoneLabel()}{/if}
        {:else if l.error}
          <span class="bad">{l.error}</span>
        {/if}
      </p>
      <div class="row">
        {#if l.url}
          <button onclick={() => downloadList(l.file)} disabled={!!listBusy}>
            {listBusy === l.file ? "Working…" : "Download latest"}
          </button>
        {/if}
        <button onclick={() => importList(l.file)} disabled={!!listBusy}>Import file…</button>
      </div>
      {#if listMessage[l.file]}
        <p class="status" class:bad={listMessage[l.file].bad}>{listMessage[l.file].text}</p>
      {/if}
      <p class="hint">
        {#if l.url}
          Downloads {l.file} from
          <a href={l.url} onclick={(e) => link(e, l.url)}>{new URL(l.url).hostname}</a>. Download it again when a new
          list is published, or import one you've been sent.
        {:else}
          Import {l.file} when a new list is published.
        {/if}
      </p>
    {/each}
    {/if}
    {#if section === "qrz"}
    <h3>QRZ.com</h3>
    <label class="check">
      <input type="checkbox" bind:checked={qrz.enabled} />
      Look up each callsign on QRZ.com
    </label>
    <div class="row">
      <label>Username <input bind:value={qrz.username} autocomplete="off" spellcheck="false" /></label>
      <label>Password <input type="password" bind:value={qrz.password} autocomplete="off" /></label>
    </div>
    <div class="row">
      <button onclick={test} disabled={testBusy || !qrz.username || !qrz.password}>
        {testBusy ? "Checking…" : "Test login"}
      </button>
    </div>
    {#if testMessage}<p class="status" class:bad={testError} class:ok={!testError}>{testMessage}</p>{/if}
    <p class="hint">
      Name, location and grid need a QRZ.com XML Logbook Data subscription; free accounts get name and country.
      Your password is stored in QSOXchange's settings file on this computer.
    </p>
    <div class="row">
      <label>
        QRZ Logbook API key
        <input class="mono" bind:value={qrz.logbook_key} autocomplete="off" spellcheck="false" placeholder="XXXX-XXXX-XXXX-XXXX" />
      </label>
      <button
        onclick={() => fetchConfirmations("qrz", () => api.qrzSync(qrz.logbook_key))}
        disabled={!!syncBusy || !logOpen || !qrz.logbook_key.trim()}
        title={logOpen ? "Mark contacts QRZ Logbook confirms as confirmed" : "Open a log first"}
      >
        {syncBusy === "qrz" ? "Fetching…" : "Fetch confirmations"}
      </button>
    </div>
    {#if syncMessage.qrz?.text}<p class="status" class:bad={syncMessage.qrz.bad} class:ok={!syncMessage.qrz.bad}>{syncMessage.qrz.text}</p>{/if}
    <p class="hint">
      The key is on the <a href="https://logbook.qrz.com/logbook" onclick={(e) => link(e, "https://logbook.qrz.com/logbook")}>QRZ Logbook</a>
      page under Settings. Contacts confirmed on QRZ, by LoTW or by card are matched by callsign, band and time
      (within 30 minutes) and counted as confirmed. Nothing is added to the log.
    </p>
    {/if}
    {#if section === "clublog"}
    <h3>Club Log</h3>
    <label>
      API token
      <input
        class="mono"
        type="password"
        bind:value={clublog.token}
        placeholder="cl_…"
        autocomplete="off"
        spellcheck="false"
      />
    </label>
    <div class="row">
      <label>
        Callsign of your log on Club Log
        <input
          class="mono"
          bind:value={clublog.callsign}
          oninput={() => (clublog.callsign = clublog.callsign.toUpperCase())}
          placeholder={stationCall}
          autocomplete="off"
          spellcheck="false"
        />
      </label>
      <button
        onclick={() => sync("clublog-test", async () => api.clublogTest(clublogConfig()))}
        disabled={!!syncBusy || !clublog.token.trim()}
        title="Check the token with Club Log, and that the callsign is on its account"
      >
        {syncBusy === "clublog-test" ? "Checking…" : "Test token"}
      </button>
    </div>
    <label class="check">
      <input type="checkbox" bind:checked={clublog.realtime} />
      Send each contact to Club Log as it's logged
    </label>
    <div class="row">
      <button
        onclick={() => sync("clublog-up", () => api.clublogUpload(clublogConfig()))}
        disabled={!!syncBusy || !logOpen}
        title={logOpen ? "Send every contact in this log to Club Log" : "Open a log first"}
      >
        {syncBusy === "clublog-up" ? "Uploading…" : "Upload whole log"}
      </button>
      <button
        onclick={() => fetchConfirmations("clublog", () => api.clublogSync(clublogConfig()))}
        disabled={!!syncBusy || !logOpen}
        title={logOpen ? "Mark contacts LoTW has confirmed, as Club Log knows them, as confirmed" : "Open a log first"}
      >
        {syncBusy === "clublog" ? "Fetching…" : "Fetch confirmations"}
      </button>
    </div>
    {#each ["clublog-test", "clublog-up", "clublog"] as k (k)}
      {#if syncMessage[k]?.text}<p class="status" class:bad={syncMessage[k].bad} class:ok={!syncMessage[k].bad}>{syncMessage[k].text}</p>{/if}
    {/each}
    <p class="hint">
      Each person makes their own token: on
      <a href="https://clublog.org/" onclick={(e) => link(e, "https://clublog.org/")}>clublog.org</a>, open Settings, then the
      API tab, give it a label such as QSOXchange and click Create token. Club Log shows the token once, so copy it
      straight into the box above. It starts with <b>cl_</b>. No password is needed, and the token only reaches the
      callsigns on your account. Upload whole log adds your log to the one Club Log has, skipping contacts it already
      holds. Fetch confirmations marks the contacts Club Log has matched with LoTW. Tokens aren't kept in your log
      files.
    </p>
    {/if}
    {#if section === "confirm"}
    <h3>Confirmations from a file</h3>
    <div class="row">
      <button
        onclick={() =>
          fetchConfirmations("file", async () => {
            const path = await open({
              title: "Import confirmations",
              filters: [{ name: "ADIF", extensions: ["adi", "adif", "ADI", "txt"] }],
              multiple: false,
              directory: false,
            });
            if (!path) throw new Error("No file chosen");
            return api.importConfirmations(path);
          })}
        disabled={!!syncBusy || !logOpen}
        title={logOpen ? "Mark contacts an ADIF file confirms as confirmed" : "Open a log first"}
      >
        {syncBusy === "file" ? "Reading…" : "Import confirmations file…"}
      </button>
    </div>
    {#if syncMessage.file?.text}<p class="status" class:bad={syncMessage.file.bad} class:ok={!syncMessage.file.bad}>{syncMessage.file.text}</p>{/if}
    <p class="hint">
      An ADIF file from LoTW (lotwreport.adi, with "include QSL details"), Club Log or QRZ Logbook. Contacts it
      confirms are matched by callsign, band and time (within 30 minutes) and marked confirmed; nothing is added to the log.
    </p>
    {/if}
    {#if section === "cluster"}
    <h3>DX cluster</h3>
    <label class="check">
      <input type="checkbox" bind:checked={cluster.enabled} />
      Show spots of countries I still need, in general logs
    </label>
    <div class="row">
      <label class="host">Cluster <input bind:value={cluster.host} autocomplete="off" spellcheck="false" /></label>
      <label class="port">Port <input type="number" bind:value={cluster.port} min="1" max="65535" /></label>
      <label>
        Login callsign
        <input
          class="mono"
          bind:value={cluster.callsign}
          oninput={() => (cluster.callsign = cluster.callsign.toUpperCase())}
          placeholder={stationCall}
          autocomplete="off"
          spellcheck="false"
        />
      </label>
    </div>
    <label class="check">
      <input type="checkbox" bind:checked={cluster.alert_spotted} />
      Mark my own callsign in the list, flashing, when it's spotted
    </label>

    <h4>Where you are heard</h4>
    <p class="hint">
      For the Heard layer of the world map, which shows the stations that hear your callsign. Each is its own connection
      to a free public service, and both use the callsign above.
    </p>
    <label class="check">
      <input type="checkbox" bind:checked={cluster.rbn} />
      Reverse Beacon Network: skimmers hearing your CW and RTTY (a live connection)
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={cluster.psk} />
      PSK Reporter: stations hearing your FT8, FT4 and other digital signals (asked for every five minutes)
    </label>

    <h4>Spots to show</h4>
    <p class="hint">
      Untick a band or a mode to hide its spots, for example the 2m spots from Europe that can't be worked from here. Your
      own callsign is always shown. A spot whose mode can't be told (nothing in its comment, and not on a calling
      frequency or in a band plan's segment) isn't hidden by the mode.
    </p>
    <div class="chips" role="group" aria-label="Bands to show">
      {#each FILTER_BANDS as b (b)}
        <label class="chip"><input type="checkbox" checked={!cluster.hide_bands.includes(b)} onchange={(e) => setBand(b, e.currentTarget.checked)} />{b}</label>
      {/each}
      <label class="chip"><input type="checkbox" checked={!cluster.hide_bands.includes(MICROWAVE_ID)} onchange={(e) => setBand(MICROWAVE_ID, e.currentTarget.checked)} />Microwave</label>
    </div>
    <div class="row">
      <button onclick={() => (cluster.hide_bands = [...FILTER_BANDS.filter((b) => !HF_BANDS.includes(b)), MICROWAVE_ID])}>HF bands only</button>
      <button onclick={() => (cluster.hide_bands = [])}>All bands</button>
    </div>
    <div class="chips" role="group" aria-label="Modes to show">
      {#each FILTER_MODES as m (m.id)}
        <label class="chip"><input type="checkbox" checked={!cluster.hide_modes.includes(m.id)} onchange={(e) => setMode(m.id, e.currentTarget.checked)} />{m.label}</label>
      {/each}
    </div>

    <p class="hint">
      A cluster allows one login per callsign, and this one (WA9PIE, running DXSpider) lets the newest login win: it
      drops the older connection. So if another program, such as N1MM+ or a second computer, is connected as
      {stationCall || "your callsign"}, the two knock each other off. Give each program its own number: for QSOXchange,
      add one to your callsign here, e.g. {stationCall ? `${stationCall}-1` : "VK2ABC-1"}. The default is the WA9PIE
      network (hrd.wa9pie.net, port 8000).
    </p>
    {/if}
    {#if section === "chat"}
    <h3>Chat</h3>
    <label class="check">
      <input type="checkbox" bind:checked={chat.enabled} />
      Chat with other QSOXchange stations
    </label>
    <label>
      Server
      <input class="mono" bind:value={chat.server} placeholder="wss://chat.example.org/ws" autocomplete="off" spellcheck="false" />
    </label>
    <p class="hint">
      You chat as {stationCall || "the callsign in your log setup"}. The chat shows in the side panels and can be popped
      out into its own window; click a callsign in it to put it on the entry line.
    </p>
    {/if}
  </div>


<style>
  .form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 6px;
  }
  .chip {
    flex-direction: row;
    align-items: center;
    gap: 4px;
    padding: 2px 8px 2px 6px;
    border: 1px solid var(--border);
    border-radius: 10px;
    font-size: 0.8rem;
    cursor: pointer;
  }
  h4 {
    margin: 8px 0 0;
    font-size: 0.8rem;
    color: var(--label);
  }
  h3 {
    margin: 6px 0 0;
    font-size: 0.95rem;
  }
  label {
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 0.85rem;
  }
  label.check {
    flex-direction: row;
    align-items: center;
    gap: 8px;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: end;
  }
  .row label {
    flex: 1;
  }
  .row label.host {
    flex: 2;
  }
  .row label.port {
    flex: 0 0 6em;
  }
  .hint {
    font-size: 0.8rem;
    color: var(--muted);
    margin: 0;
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
