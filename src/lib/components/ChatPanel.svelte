<script lang="ts">
  import { tick } from "svelte";
  import PopOutButton from "./PopOutButton.svelte";
  import type { ChatConfig, ChatMessage } from "$lib/api";

  let {
    config,
    call,
    oncall,
    onpopout,
  }: {
    config: ChatConfig;
    /** The station's callsign, which it chats as. */
    call: string;
    /** A callsign clicked in the chat. */
    oncall?: (call: string) => void;
    /** Pop this panel out into its own window; none when it already is. */
    onpopout?: () => void;
  } = $props();

  type Room = { id: string; name: string };
  const KEEP = 500;
  const ROOM_KEY = "qsoxchange.chat.room";

  let rooms = $state<Room[]>([]);
  let messages = $state<ChatMessage[]>([]);
  let online = $state<string[]>([]);
  let me = $state("");
  let status = $state<"off" | "connecting" | "on" | "error">("off");
  let error = $state("");
  let draft = $state("");
  let room = $state(savedRoom());
  /** Messages since each room was last looked at. */
  let unread = $state<Record<string, number>>({});
  let list = $state<HTMLElement>();
  let socket: WebSocket | null = null;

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

  // Connect while chat is on, and reconnect (waiting longer each time) if the line drops.
  $effect(() => {
    const server = config.enabled ? config.server.trim() : "";
    const station = call.trim().toUpperCase();
    if (!server || !station) {
      status = "off";
      error = !config.enabled ? "" : !server ? "Set the chat server in Settings → Chat." : "Set your callsign in the log setup.";
      return;
    }
    let closed = false;
    let wait = 2000;
    let timer: ReturnType<typeof setTimeout> | undefined;

    const connect = () => {
      status = "connecting";
      let ws: WebSocket;
      try {
        ws = new WebSocket(server);
      } catch {
        status = "error";
        error = `${server} isn't a WebSocket address (wss://…)`;
        return;
      }
      socket = ws;
      ws.onopen = () => ws.send(JSON.stringify({ type: "hello", call: station }));
      ws.onmessage = (e) => {
        let m: { type: string; [k: string]: unknown };
        try {
          m = JSON.parse(e.data);
        } catch {
          return;
        }
        if (m.type === "welcome") {
          status = "on";
          error = "";
          wait = 2000;
          me = m.you as string;
          rooms = m.rooms as Room[];
          messages = (m.history as ChatMessage[]).slice(-KEEP);
          online = m.online as string[];
          if (!rooms.some((r) => r.id === room)) room = rooms[0]?.id ?? "general";
          scrollDown();
        } else if (m.type === "message") {
          const msg = m as unknown as ChatMessage;
          messages = [...messages.slice(-(KEEP - 1)), msg];
          if (msg.room !== room) unread[msg.room] = (unread[msg.room] ?? 0) + 1;
          else scrollDown();
        } else if (m.type === "online") {
          online = m.calls as string[];
        } else if (m.type === "error") {
          error = m.text as string;
        }
      };
      ws.onclose = () => {
        if (socket === ws) socket = null;
        if (closed) return;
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

  let shown = $derived(messages.filter((m) => m.room === room));
  const hm = (t: number) => new Date(t).toISOString().slice(11, 16);
</script>

<section>
  <div class="head">
    <h3>Chat</h3>
    <span class="dot" class:on={status === "on"} title={status === "on" ? `Connected as ${me}` : error}></span>
    {#if status === "on"}
      <span class="count" title={online.join(", ")}>{online.length} online</span>
    {/if}
    {#if onpopout}<PopOutButton onclick={onpopout} />{/if}
  </div>

  {#if status === "off" && !error}
    <p class="muted">Off. Turn it on under Settings → Chat.</p>
  {:else if status !== "on"}
    <p class="muted" class:bad={status === "error"}>{error || "Connecting…"}</p>
  {/if}

  {#if rooms.length}
    <div class="rooms" role="tablist" aria-label="Chat rooms">
      {#each rooms as r (r.id)}
        <button role="tab" aria-selected={r.id === room} class:on={r.id === room} onclick={() => pick(r.id)}>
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
          <span class="text">{m.text}</span>
        </li>
      {:else}
        <li class="muted">Nothing said here yet.</li>
      {/each}
    </ul>
    <form onsubmit={send}>
      <input
        bind:value={draft}
        maxlength="500"
        placeholder="Message {rooms.find((r) => r.id === room)?.name ?? ''}"
        aria-label="Message"
        disabled={status !== "on"}
      />
      <button type="submit" disabled={status !== "on" || !draft.trim()}>Send</button>
    </form>
  {/if}
</section>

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
</style>
