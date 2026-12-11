<script lang="ts">
  import { tick, untrack } from "svelte";
  import PopOutButton from "./PopOutButton.svelte";
  import { api, type ChatConfig, type ChatMessage } from "$lib/api";
  import { ping } from "$lib/ping";
  import { EMOJI, withEmoji } from "$lib/emoji";
  import { listen } from "@tauri-apps/api/event";
  import { CHAT_POST_EVENT, type ChatPost } from "$lib/chatpost";
  import { getCurrentWindow, UserAttentionType } from "@tauri-apps/api/window";
  import { isPermissionGranted, requestPermission, sendNotification } from "@tauri-apps/plugin-notification";

  let {
    config,
    call,
    oncall,
    onpopout,
    hidden = false,
  }: {
    config: ChatConfig;
    /** The station's callsign, which it chats as. */
    call: string;
    /** A callsign clicked in the chat. */
    oncall?: (call: string) => void;
    /** Pop this panel out into its own window; none when it already is. */
    onpopout?: () => void;
    /** Hidden from the side column: still connected, so it stays online, but quiet. */
    hidden?: boolean;
  } = $props();

  type Room = { id: string; name: string };
  const KEEP = 500;
  const ROOM_KEY = "qsoxchange.chat.room";
  const POPUPS_KEY = "qsoxchange.chat.popups";

  let rooms = $state<Room[]>([]);
  let messages = $state<ChatMessage[]>([]);
  let online = $state<string[]>([]);
  let me = $state("");
  /** `pending`: registered, waiting for the server's operator to approve the callsign. */
  let status = $state<"off" | "connecting" | "on" | "pending" | "error">("off");
  let error = $state("");
  let draft = $state("");
  let input = $state<HTMLInputElement>();
  let picking = $state(false);

  /** Put an emoji where the cursor is in the message, and carry on typing after it. */
  async function insertEmoji(e: string) {
    const at = input?.selectionStart ?? draft.length;
    const to = input?.selectionEnd ?? at;
    draft = (draft.slice(0, at) + e + draft.slice(to)).slice(0, 500);
    picking = false;
    await tick();
    input?.focus();
    input?.setSelectionRange(at + e.length, at + e.length);
  }
  let room = $state(savedRoom());
  /** Messages since each room was last looked at. */
  let unread = $state<Record<string, number>>({});

  /** For the chat's operator: the registered callsigns, and managing them. */
  type StationView = { call: string; status: "pending" | "approved" | "blocked"; first_seen: number; last_seen: number; registered_from: string; online: boolean };
  let isAdmin = $state(false);
  let stations = $state<StationView[]>([]);
  let adminOpen = $state(false);
  let adminSaid = $state("");
  /** A Remove or Block clicked once, waiting for the second click that confirms it. */
  let arming = $state("");
  let armTimer: ReturnType<typeof setTimeout> | undefined;
  let waiting = $derived(stations.filter((s) => s.status === "pending").length);

  function admin(action: string, call = "") {
    if (socket?.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ type: "admin", action, call }));
  }

  /** Approve at once; Remove and Block want a second click. */
  function act(action: "approve" | "remove" | "block", call: string) {
    const key = `${action}:${call}`;
    if (action !== "approve" && arming !== key) {
      arming = key;
      clearTimeout(armTimer);
      armTimer = setTimeout(() => (arming = ""), 3000);
      return;
    }
    arming = "";
    adminSaid = "";
    admin(action, call);
  }

  const ago = (secs: number) => {
    const d = Math.floor((Date.now() / 1000 - secs) / 86400);
    return d <= 0 ? "today" : d === 1 ? "yesterday" : `${d} days ago`;
  };
  let list = $state<HTMLElement>();
  let socket: WebSocket | null = null;

  // Notifications of messages that may not have been seen: QSOXchange isn't in front, the
  // chat is scrolled or tucked out of sight, or the message is in another room.
  let panel = $state<HTMLElement>();
  let inSight = $state(true);
  $effect(() => {
    if (!panel) return;
    const watch = new IntersectionObserver(([e]) => (inSight = e.isIntersecting), { threshold: 0.25 });
    watch.observe(panel);
    return () => watch.disconnect();
  });
  /** One notification, and one ping, at a time for a burst of messages. */
  const NOTIFY_GAP_MS = 3000;
  let notifiedAt = 0;
  let pingedAt = 0;
  let allowed: boolean | null = null;

  // Pop-ups: a message that comes in while you're in QSOXchange but not looking at it shows for a few
  // seconds in the bottom right corner. Turned on from the panel's own Pop-ups button.
  const POPUP_MS = 8000;
  const POPUP_MOST = 3;
  type Popup = { id: number; call: string; where: string; roomId: string; text: string };
  let popupsOn = $state(savedPopups());
  let popups = $state<Popup[]>([]);
  const popupTimers = new Map<number, ReturnType<typeof setTimeout>>();

  function savedPopups(): boolean {
    try {
      return localStorage.getItem(POPUPS_KEY) === "on";
    } catch {
      return false;
    }
  }
  function togglePopups() {
    popupsOn = !popupsOn;
    if (!popupsOn) [...popups].forEach((p) => dismiss(p.id));
    try {
      localStorage.setItem(POPUPS_KEY, popupsOn ? "on" : "off");
    } catch {
      // Not stored: it lasts until the app closes.
    }
  }
  function dismiss(id: number) {
    clearTimeout(popupTimers.get(id));
    popupTimers.delete(id);
    popups = popups.filter((p) => p.id !== id);
  }
  function popUp(msg: ChatMessage) {
    const where = rooms.find((r) => r.id === msg.room)?.name ?? msg.room;
    const text = withEmoji(msg.text.length > 160 ? `${msg.text.slice(0, 160)}…` : msg.text);
    popups = [...popups, { id: msg.id, call: msg.call, where, roomId: msg.room, text }];
    popupTimers.set(msg.id, setTimeout(() => dismiss(msg.id), POPUP_MS));
    // The oldest goes when a burst would pile them up.
    while (popups.length > POPUP_MOST) dismiss(popups[0].id);
  }
  /** Clicking a pop-up goes to its room, and brings the chat into view. */
  function openPopup(p: Popup) {
    dismiss(p.id);
    pick(p.roomId);
    panel?.scrollIntoView({ block: "nearest" });
  }
  $effect(() => () => popupTimers.forEach((t) => clearTimeout(t)));

  async function notifyOf(msg: ChatMessage) {
    // Hidden is "not now": no notifications, pop-ups or bouncing for it until it's shown again.
    if (hidden || msg.call.toUpperCase() === me.toUpperCase()) return;
    const front = document.hasFocus();
    if (front && inSight && msg.room === room) return;
    if (front && popupsOn && !popups.some((p) => p.id === msg.id)) popUp(msg);
    if (!front && config.ping !== false && Date.now() - pingedAt >= NOTIFY_GAP_MS) {
      pingedAt = Date.now();
      ping();
    }
    if (config.notify === false) return;
    if (!front) getCurrentWindow().requestUserAttention(UserAttentionType.Informational).catch(() => {});
    if (Date.now() - notifiedAt < NOTIFY_GAP_MS) return;
    notifiedAt = Date.now();
    try {
      allowed ??= (await isPermissionGranted()) || (await requestPermission()) === "granted";
      if (!allowed) return;
      const where = rooms.find((r) => r.id === msg.room)?.name ?? msg.room;
      const text = withEmoji(msg.text.length > 200 ? `${msg.text.slice(0, 200)}…` : msg.text);
      sendNotification({ title: `${msg.call} in ${where} chat`, body: text });
    } catch {
      // No notifications here: the unread counts still show.
    }
  }

  function savedRoom(): string {
    try {
      return localStorage.getItem(ROOM_KEY) ?? "general";
    } catch {
      return "general";
    }
  }

  function pick(id: string) {
    room = id;
    unread[id] = 0;
    try {
      localStorage.setItem(ROOM_KEY, id);
    } catch {
      // Not stored: the room lasts until the app closes.
    }
    scrollDown();
  }

  async function scrollDown() {
    await tick();
    list?.scrollTo({ top: list.scrollHeight });
  }
  // In sight again (shown after being hidden, or back from another panel filling the column): what came in meanwhile
  // is at the bottom, so go there.
  $effect(() => {
    if (inSight && !hidden) scrollDown();
  });

  // Connect while chat is on, and reconnect (waiting longer each time) if the line drops.
  $effect(() => {
    const server = config.enabled ? config.server.trim() : "";
    const station = call.trim().toUpperCase();
    if (!server || !station) {
      status = "off";
      error = !config.enabled ? "" : !server ? "Set the chat server in Settings → Chat." : "Set your callsign in the log setup.";
      return;
    }
    // Only wss://, which is encrypted; plain ws:// only to this computer, for trying a server out.
    let url: URL;
    try {
      url = new URL(server);
    } catch {
      status = "error";
      error = `${server} isn't a chat server address: it should look like wss://chat.example.org/ws`;
      api.noteChat(false, error);
      return;
    }
    const local = ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname);
    if (url.protocol !== "wss:" && !(url.protocol === "ws:" && local)) {
      status = "error";
      error =
        url.protocol === "ws:"
          ? `${server} isn't encrypted: use wss:// (Settings → Chat)`
          : `${server} isn't a chat server address: it should start with wss://`;
      api.noteChat(false, error);
      return;
    }
    let closed = false;
    let wait = 2000;
    let timer: ReturnType<typeof setTimeout> | undefined;
    /** The server refused this callsign for good (registered to another station, or
     * blocked): don't keep trying until the settings change. */
    let refused = false;
    /** Waiting for approval: ask again every 30 seconds. */
    const PENDING_RETRY = 30_000;

    /** Keep a key the server gave this callsign, so it signs in with it from now on. If it
     * can't be kept, say so: the server only gives a lost key again for a few minutes. */
    const keep = (key: unknown) => {
      if (typeof key !== "string" || !key) return;
      api.chatKeySet(server, station, key).catch((e) => {
        if (closed) return;
        status = "error";
        refused = true;
        error = `Couldn't save the key the chat server gave ${station} (${e}). Restart QSOXchange to try again; if it still fails, ask the chat's operator to remove ${station}.`;
        api.noteChat(false, error);
        clearTimeout(timer);
        socket?.close();
      });
    };

    const connect = async () => {
      // A new try: an earlier connection's error no longer applies (but the wait for
      // approval still shows while it asks again). Untracked: the connection mustn't start
      // over whenever its status changes.
      if (untrack(() => status) !== "pending") error = "";
      status = "connecting";
      const key = await api.chatKey(server, station).catch(() => null);
      if (closed) return;
      let ws: WebSocket;
      try {
        ws = new WebSocket(server);
      } catch {
        status = "error";
        error = `${server} isn't a WebSocket address (wss://…)`;
        return;
      }
      socket = ws;
      ws.onopen = () => ws.send(JSON.stringify({ type: "hello", call: station, ...(key ? { key } : {}) }));
      ws.onmessage = (e) => {
        let m: { type: string; [k: string]: unknown };
        try {
          m = JSON.parse(e.data);
        } catch {
          return;
        }
        if (m.type === "pending") {
          keep(m.key);
          status = "pending";
          error = `Waiting for the chat's operator to approve ${station}. Let them know you've asked; this checks again every 30 seconds.`;
          api.noteChat(true, `${server}: ${station} is waiting for the operator's approval`);
          wait = PENDING_RETRY;
        } else if (m.type === "welcome") {
          keep(m.key);
          status = "on";
          error = "";
          wait = 2000;
          me = m.you as string;
          isAdmin = m.admin === true;
          if (isAdmin) admin("list");
          api.noteChat(true, `Connected to ${server} as ${me}`);
          rooms = m.rooms as Room[];
          messages = (m.history as ChatMessage[]).slice(-KEEP);
          online = m.online as string[];
          if (!rooms.some((r) => r.id === room)) room = rooms[0]?.id ?? "general";
          scrollDown();
        } else if (m.type === "message") {
          const msg = m as unknown as ChatMessage;
          // One posted as we joined can be in the history already as well as arriving live.
          if (messages.some((x) => x.id === msg.id)) return;
          messages = [...messages.slice(-(KEEP - 1)), msg];
          if (msg.room !== room) unread[msg.room] = (unread[msg.room] ?? 0) + 1;
          else scrollDown();
          notifyOf(msg);
        } else if (m.type === "stations") {
          stations = m.stations as StationView[];
        } else if (m.type === "admin_done") {
          adminSaid = m.text as string;
        } else if (m.type === "admin_pending") {
          adminSaid = `${m.call} is asking to join`;
          admin("list");
        } else if (m.type === "online") {
          online = m.calls as string[];
        } else if (m.type === "error") {
          error = m.text as string;
          api.noteChat(false, `${server} said: ${error}`);
          if (m.code === "taken" || m.code === "blocked" || m.code === "callsign") refused = true;
        }
      };
      ws.onclose = () => {
        if (socket === ws) socket = null;
        if (closed) return;
        if (refused) {
          status = "error";
          return;
        }
        if (status === "pending") {
          timer = setTimeout(connect, PENDING_RETRY);
          return;
        }
        if (status === "on") api.noteChat(false, `Lost the connection to ${server}`);
        else if (!error) api.noteChat(false, `Can't reach ${server}`);
        status = "error";
        error ||= `Can't reach the chat server; trying again in ${Math.round(wait / 1000)} s`;
        timer = setTimeout(connect, wait);
        wait = Math.min(wait * 2, 60_000);
      };
    };
    connect();
    return () => {
      closed = true;
      clearTimeout(timer);
      socket?.close();
      socket = null;
    };
  });

  function send(e: SubmitEvent) {
    e.preventDefault();
    const text = draft.trim();
    if (!text || socket?.readyState !== WebSocket.OPEN) return;
    socket.send(JSON.stringify({ type: "say", room, text }));
    draft = "";
  }

  /** Why a spot posted from elsewhere couldn't be sent, shown for a few seconds. */
  let postNote = $state("");
  let postNoteTimer: ReturnType<typeof setTimeout> | undefined;
  function notePost(text: string) {
    postNote = text;
    clearTimeout(postNoteTimer);
    postNoteTimer = setTimeout(() => (postNote = ""), 6000);
  }

  // A spot right-clicked anywhere (the DX cluster, the band spectrum, another window): sent to its room, which opens.
  $effect(() => {
    const unlisten = listen<ChatPost>(CHAT_POST_EVENT, (e) => {
      if (socket?.readyState !== WebSocket.OPEN || status !== "on") {
        notePost("Not connected to the chat: the spot wasn't posted");
        return;
      }
      const to = rooms.some((r) => r.id === e.payload.room) ? e.payload.room : room;
      socket.send(JSON.stringify({ type: "say", room: to, text: e.payload.text }));
      pick(to);
    });
    return () => {
      clearTimeout(postNoteTimer);
      unlisten.then((f) => f());
    };
  });

  let shown = $derived(messages.filter((m) => m.room === room));
  const hm = (t: number) => new Date(t).toISOString().slice(11, 16);
</script>

<section bind:this={panel}>
  <div class="head">
    <h3>Chat</h3>
    <span class="dot" class:on={status === "on"} title={status === "on" ? `Connected as ${me}` : error}></span>
    {#if status === "on"}
      <span class="count" title={online.join(", ")}>{online.length} online</span>
    {/if}
    {#if status === "on"}
      <button
        class="popups"
        class:on={popupsOn}
        aria-pressed={popupsOn}
        onclick={togglePopups}
        title={popupsOn
          ? "Pop-ups on: a message you're not looking at shows for a few seconds in the bottom right corner. Click to turn them off"
          : "Show a message you're not looking at for a few seconds in the bottom right corner"}
      >
        Pop-ups
      </button>
    {/if}
    {#if isAdmin && status === "on"}
      <button
        class="callsigns"
        class:on={adminOpen}
        class:waiting={waiting > 0}
        onclick={() => {
          adminOpen = !adminOpen;
          if (adminOpen) admin("list");
        }}
        title={waiting ? `${waiting} waiting for your approval` : "Manage the chat's callsigns"}
      >
        Callsigns{#if waiting}<i>{waiting}</i>{/if}
      </button>
    {/if}
    {#if onpopout}<PopOutButton onclick={onpopout} />{/if}
  </div>

  {#if status === "off" && !error}
    <p class="muted">Off. Turn it on under Settings → Chat.</p>
  {:else if status !== "on"}
    <p class="muted" class:bad={status === "error"}>{error || "Connecting…"}</p>
  {/if}
  {#if postNote}<p class="postnote">{postNote}</p>{/if}

  {#if adminOpen && isAdmin && status === "on"}
    <div class="admin">
      {#if adminSaid}<p class="said">{adminSaid}</p>{/if}
      <ul class="stations">
        {#each stations as st (st.call)}
          <li class={st.status}>
            <span class="mono scall" title="Registered {ago(st.first_seen)} from {st.registered_from}">{st.call}</span>
            <span class="sstatus">{st.status === "pending" ? "waiting" : st.status}{st.online ? " · online" : ""}</span>
            <span class="sfrom muted" title="Registered from {st.registered_from}, last seen {ago(st.last_seen)}">{ago(st.first_seen)}</span>
            <span class="sacts">
              {#if st.status !== "approved"}<button onclick={() => act("approve", st.call)}>Approve</button>{/if}
              {#if st.call !== me}
                <button class:arm={arming === `remove:${st.call}`} onclick={() => act("remove", st.call)}
                  >{arming === `remove:${st.call}` ? "Sure?" : "Remove"}</button
                >
                {#if st.status !== "blocked"}
                  <button class:arm={arming === `block:${st.call}`} onclick={() => act("block", st.call)}
                    >{arming === `block:${st.call}` ? "Sure?" : "Block"}</button
                  >
                {/if}
              {/if}
            </span>
          </li>
        {:else}
          <li class="muted">No callsigns registered.</li>
        {/each}
      </ul>
      <p class="muted hint">
        Remove lets the next station to sign in with that callsign register it (a new computer); Block keeps it out. Check
        a callsign on QRZ.com before approving one you don't know.
      </p>
    </div>
  {:else if rooms.length}
    <div class="rooms" role="tablist" aria-label="Chat rooms">
      {#each rooms as r (r.id)}
        <button
          role="tab"
          aria-selected={r.id === room}
          class:on={r.id === room}
          class:unread={r.id !== room && !!unread[r.id]}
          onclick={() => pick(r.id)}
          title={r.id !== room && unread[r.id] ? `${unread[r.id]} new in ${r.name}` : r.name}
        >
          {r.name}{#if unread[r.id]}<i>{unread[r.id]}</i>{/if}
        </button>
      {/each}
    </div>
    <ul bind:this={list} aria-live="polite">
      {#each shown as m (m.id)}
        <li>
          <span class="time mono">{hm(m.time)}</span>
          <button
            class="call mono"
            class:me={m.call === me}
            onclick={() => oncall?.(m.call)}
            title={oncall ? `Put ${m.call} on the entry line` : m.call}>{m.call}</button
          >
          <span class="text">{withEmoji(m.text)}</span>
        </li>
      {:else}
        <li class="muted">Nothing said here yet.</li>
      {/each}
    </ul>
    {#if picking}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="pickveil" onclick={() => (picking = false)}></div>
      <div class="picker" role="dialog" aria-label="Emoji" tabindex="-1" onkeydown={(e) => e.key === "Escape" && ((picking = false), input?.focus())}>
        {#each EMOJI as e (e)}
          <button type="button" onclick={() => insertEmoji(e)} title="Insert {e}">{e}</button>
        {/each}
      </div>
    {/if}
    <form onsubmit={send}>
      <input
        bind:this={input}
        bind:value={draft}
        maxlength="500"
        placeholder="Message {rooms.find((r) => r.id === room)?.name ?? ''}"
        aria-label="Message"
        disabled={status !== "on"}
      />
      <button
        type="button"
        class="emoji"
        class:on={picking}
        aria-expanded={picking}
        onclick={() => (picking = !picking)}
        disabled={status !== "on"}
        title="Emoji (typing :) :D ;) or <3 works too)">🙂</button
      >
      <button type="submit" disabled={status !== "on" || !draft.trim()}>Send</button>
    </form>
  {/if}
</section>

{#if popups.length}
  <div class="toasts" aria-live="polite">
    {#each popups as p (p.id)}
      <div class="toast">
        <button class="tbody" onclick={() => openPopup(p)} title="Go to {p.where} chat">
          <span class="thead"><b>{p.call}</b> <span class="muted">in {p.where}</span></span>
          <span class="ttext">{p.text}</span>
        </button>
        <button class="tclose" onclick={() => dismiss(p.id)} aria-label="Dismiss">✕</button>
      </div>
    {/each}
  </div>
{/if}

<style>
  section {
    background: var(--panel);
    border: 1px solid var(--border);
    border-top: 2px solid color-mix(in srgb, var(--accent) 55%, var(--border));
    border-radius: var(--radius);
    box-shadow: var(--bevel);
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 0;
    position: relative;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  h3 {
    margin: 0;
    font-size: 0.8rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--label);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--muted);
  }
  .dot.on {
    background: var(--ok);
  }
  .count {
    margin-left: auto;
    font-size: 0.75rem;
    color: var(--muted);
  }
  p {
    margin: 2px 0;
    font-size: 0.85rem;
  }
  .muted {
    color: var(--muted);
  }
  .bad {
    color: var(--bad);
  }
  .rooms {
    display: flex;
    gap: 2px;
    padding: 2px;
    background: var(--readout-bg);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }
  .rooms button {
    all: unset;
    flex: 1;
    text-align: center;
    padding: 2px 4px;
    border-radius: 2px;
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--muted);
    cursor: pointer;
    white-space: nowrap;
  }
  .rooms button:hover {
    color: var(--fg);
  }
  .rooms button.on {
    background: var(--accent);
    color: var(--panel);
  }
  .rooms button:focus-visible {
    outline: 2px solid var(--accent);
  }
  /* A room with messages you haven't seen pulses until you open it. */
  .rooms button.unread {
    color: var(--fg);
    background: color-mix(in srgb, var(--accent) 22%, transparent);
    animation: room-pulse 1.4s ease-in-out infinite;
  }
  @keyframes room-pulse {
    0%,
    100% {
      box-shadow: 0 0 0 0 color-mix(in srgb, var(--accent) 0%, transparent);
      background: color-mix(in srgb, var(--accent) 14%, transparent);
    }
    50% {
      box-shadow: 0 0 8px 2px color-mix(in srgb, var(--accent) 70%, transparent);
      background: color-mix(in srgb, var(--accent) 38%, transparent);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .rooms button.unread {
      animation: none;
      background: color-mix(in srgb, var(--accent) 35%, transparent);
    }
  }
  .rooms i {
    margin-left: 4px;
    padding: 0 4px;
    border-radius: 6px;
    background: var(--bad);
    color: #fff;
    font-size: 0.65rem;
    font-style: normal;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow: auto;
    min-height: 6em;
    max-height: 18em;
    flex: 1;
    font-size: 0.85rem;
    user-select: text;
    -webkit-user-select: text;
  }
  li {
    padding: 1px 0;
    overflow-wrap: anywhere;
  }
  .time {
    color: var(--muted);
    font-size: 0.75rem;
    margin-right: 4px;
  }
  .call {
    all: unset;
    font-weight: 700;
    color: var(--accent);
    cursor: pointer;
    margin-right: 4px;
  }
  .call.me {
    color: var(--ok);
  }
  .call:hover,
  .call:focus-visible {
    text-decoration: underline;
  }
  form {
    display: flex;
    gap: 4px;
  }
  form input {
    flex: 1;
    min-width: 0;
    font-size: 0.85rem;
    padding: 4px 6px;
  }
  form button {
    font-size: 0.8rem;
  }
  .postnote {
    margin: 0;
    font-size: 0.78rem;
    color: var(--bad);
  }
  form .emoji {
    padding: 2px 6px;
    font-size: 1rem;
    line-height: 1;
  }
  form .emoji.on {
    border-color: var(--accent);
  }
  .pickveil {
    position: fixed;
    inset: 0;
    z-index: 20;
  }
  .picker {
    position: absolute;
    right: 8px;
    bottom: 44px;
    z-index: 21;
    display: grid;
    grid-template-columns: repeat(8, 1fr);
    gap: 2px;
    padding: 6px;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: 0 6px 20px rgb(0 0 0 / 0.35);
  }
  .picker button {
    border: none;
    background: none;
    font-size: 1.15rem;
    line-height: 1;
    padding: 4px;
    border-radius: 4px;
  }
  .picker button:hover,
  .picker button:focus-visible {
    background: var(--panel-2);
  }
  .callsigns,
  .popups {
    font-size: 0.72rem;
    padding: 1px 8px;
  }
  .dot + .popups {
    margin-left: auto;
  }
  .count + .popups {
    margin-left: 6px;
  }
  .popups.on {
    background: var(--accent);
    color: var(--panel);
  }
  /* Pop-ups: the bottom right corner of the window, newest at the bottom. */
  .toasts {
    position: fixed;
    right: 16px;
    bottom: 16px;
    z-index: 1000;
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: min(22rem, calc(100vw - 32px));
  }
  .toast {
    position: relative;
    border: 1px solid var(--accent);
    border-radius: var(--radius);
    background: var(--panel);
    box-shadow: 0 6px 18px rgb(0 0 0 / 0.45);
    animation: toast-in 0.18s ease-out;
  }
  .tbody {
    all: unset;
    box-sizing: border-box;
    display: grid;
    gap: 2px;
    width: 100%;
    padding: 8px 28px 8px 10px;
    cursor: pointer;
    font-size: 0.85rem;
  }
  .tbody:focus-visible {
    outline: 2px solid var(--accent);
  }
  .ttext {
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .tclose {
    all: unset;
    position: absolute;
    top: 6px;
    right: 8px;
    cursor: pointer;
    color: var(--muted);
  }
  .tclose:hover,
  .tclose:focus-visible {
    color: var(--fg);
  }
  @keyframes toast-in {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .toast {
      animation: none;
    }
  }
  .count + .callsigns,
  .popups + .callsigns {
    margin-left: 6px;
  }
  .callsigns.on {
    background: var(--accent);
    color: var(--panel);
  }
  .callsigns i {
    margin-left: 4px;
    padding: 0 4px;
    border-radius: 6px;
    background: var(--bad);
    color: #fff;
    font-size: 0.65rem;
    font-style: normal;
  }
  .callsigns.waiting:not(.on) {
    animation: room-pulse 1.4s ease-in-out infinite;
  }
  @media (prefers-reduced-motion: reduce) {
    .callsigns.waiting:not(.on) {
      animation: none;
    }
  }
  .admin {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 0;
  }
  .said {
    margin: 0;
    font-size: 0.8rem;
    color: var(--accent);
  }
  .stations {
    max-height: 18em;
  }
  .stations li {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 3px 0;
    border-bottom: 1px solid var(--border);
    font-size: 0.8rem;
  }
  .scall {
    font-weight: 700;
    min-width: 5.5em;
  }
  .sstatus {
    font-size: 0.72rem;
    color: var(--muted);
  }
  .pending .sstatus {
    color: var(--warn);
    font-weight: 700;
  }
  .blocked .sstatus {
    color: var(--bad);
  }
  .sfrom {
    font-size: 0.72rem;
  }
  .sacts {
    margin-left: auto;
    display: flex;
    gap: 3px;
  }
  .sacts button {
    font-size: 0.7rem;
    padding: 1px 6px;
  }
  .sacts button.arm {
    border-color: var(--bad);
    color: var(--bad);
  }
  .hint {
    margin: 0;
    font-size: 0.72rem;
  }
</style>
