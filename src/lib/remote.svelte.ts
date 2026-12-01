// Joining a log that another computer is sharing (a multi-operator station). The host owns the log; this computer asks
// it for the contacts and sends it each new one over a WebSocket, and the host says what changes. See src-tauri/src/shared.rs.
//
// If the connection drops (the network, or the host restarting), it joins again by itself, with longer waits between tries,
// and asks for the whole log when it's back, since changes may have been missed.

import type { Changed } from "./api";

export type RemoteStatus = "off" | "connecting" | "connected" | "reconnecting";

export const remote = $state<{
  status: RemoteStatus;
  /** Where it's joined: host:port. */
  address: string;
  /** The host's callsign, and who this computer is on the log. */
  hostCall: string;
  you: string;
  /** Everyone joined to the host's log. */
  operators: string[];
  /** Why it isn't joined, after trying or after being dropped. */
  error: string;
  /** While rejoining: which try this is. */
  attempt: number;
}>({ status: "off", address: "", hostCall: "", you: "", operators: [], error: "", attempt: 0 });

type Pending = { resolve: (v: unknown) => void; reject: (e: Error) => void; timer: ReturnType<typeof setTimeout> };
type Credentials = { address: string; pass: string; operator: string };

let ws: WebSocket | null = null;
let nextId = 1;
const pending = new Map<number, Pending>();
/** What it joined with, kept in memory only, to join again. Null when it has been left. */
let creds: Credentials | null = null;
/** Whether the connection that just ended was closed by the host on purpose. */
let hostClosed = false;
let heartbeat: ReturnType<typeof setInterval> | undefined;
let retryTimer: ReturnType<typeof setTimeout> | undefined;

/** How often it's checked that the host is still there, and how long without a word means it isn't. */
export const HEARTBEAT_MS = 10_000;
export const SILENT_MS = 30_000;
/** The waits between tries to join again, ending at the last. */
export const RETRY_WAITS_MS = [1000, 2000, 4000, 8000, 10_000];

/** What the page wants to hear about. */
export const handlers: {
  /** Another operator (or the host) changed the log. */
  changed?: (change: Changed, by: string) => void;
  /** The log is a different one, or too much changed to follow: ask for it again. */
  reload?: () => void;
  /** It has given up: the host stopped sharing, or won't have it back. */
  closed?: (why: string) => void;
  /** The connection dropped, and it's trying to join again. */
  lost?: () => void;
} = {};

const ws_url = (address: string) => (/^wss?:\/\//.test(address) ? address : `ws://${address.trim()}`);

function failAll(why: string) {
  for (const p of pending.values()) {
    clearTimeout(p.timer);
    p.reject(new Error(why));
  }
  pending.clear();
}

class Refused extends Error {}

/** One try at joining with `c`. Resolves when the host has said yes; rejects with `Refused` if it said no. */
function connectOnce(c: Credentials): Promise<void> {
  return new Promise((resolve, reject) => {
    let settled = false;
    let socket: WebSocket;
    const fail = (e: Error) => {
      if (!settled) {
        settled = true;
        clearTimeout(timeout);
        reject(e);
      }
    };
    try {
      socket = new WebSocket(ws_url(c.address));
    } catch {
      return reject(new Error("That isn't an address: use the host's address and port, like 192.168.1.20:7373"));
    }
    const timeout = setTimeout(() => {
      fail(new Error("The host didn't answer. Check the address, and that it's sharing the log"));
      socket.close();
    }, 8000);
    let lastHeard = Date.now();
    // Only a host that answers "I'm here" can be told apart from one that has gone quiet: an older version doesn't answer.
    let answers = false;
    socket.onopen = () => socket.send(JSON.stringify({ type: "hello", pass: c.pass, operator: c.operator }));
    socket.onmessage = (e) => {
      lastHeard = Date.now();
      let m: any;
      try {
        m = JSON.parse(e.data);
      } catch {
        return;
      }
      switch (m.type) {
        case "welcome":
          clearTimeout(timeout);
          settled = true;
          ws = socket;
          hostClosed = false;
          remote.status = "connected";
          remote.attempt = 0;
          remote.error = "";
          remote.hostCall = m.host;
          remote.you = m.you;
          remote.operators = m.operators ?? [];
          clearInterval(heartbeat);
          // Say we're here, and notice if the host stops answering.
          heartbeat = setInterval(() => {
            if (answers && Date.now() - lastHeard > SILENT_MS) socket.close();
            else if (socket.readyState === WebSocket.OPEN) socket.send(JSON.stringify({ type: "ping" }));
          }, HEARTBEAT_MS);
          resolve();
          break;
        case "refused":
          fail(new Refused(m.reason ?? "The host refused"));
          socket.close();
          break;
        case "result": {
          const p = pending.get(m.id);
          if (!p) break;
          pending.delete(m.id);
          clearTimeout(p.timer);
          if ("err" in m) p.reject(new Error(m.err));
          else p.resolve(m.ok);
          break;
        }
        case "changed":
          handlers.changed?.(m.change, m.by);
          break;
        case "pong":
          answers = true;
          break;
        case "online":
          remote.operators = m.operators ?? [];
          break;
        case "reload":
          handlers.reload?.();
          break;
        case "closing":
          hostClosed = true;
          remote.error = m.reason ?? "The host stopped sharing the log";
          break;
      }
    };
    socket.onclose = () => {
      if (!settled) return fail(new Error("Couldn't reach the host. Check the address, and that the log is being shared"));
      if (ws !== socket) return;
      ws = null;
      clearInterval(heartbeat);
      failAll("The connection to the host was lost");
      dropped();
    };
  });
}

/** A connection that had been working has ended. */
function dropped() {
  if (!creds) return;
  if (hostClosed) return giveUp(remote.error || "The host stopped sharing the log");
  remote.operators = [];
  handlers.lost?.();
  void rejoin();
}

function giveUp(why: string) {
  creds = null;
  remote.status = "off";
  remote.operators = [];
  remote.attempt = 0;
  remote.error = why;
  handlers.closed?.(why);
}

/** Join again, as often as it takes, until it's let in, is refused, or the log is left. */
async function rejoin() {
  const c = creds;
  if (!c) return;
  remote.status = "reconnecting";
  remote.attempt = 0;
  for (;;) {
    remote.attempt += 1;
    const wait = RETRY_WAITS_MS[Math.min(remote.attempt - 1, RETRY_WAITS_MS.length - 1)];
    await new Promise<void>((r) => (retryTimer = setTimeout(r, wait)));
    if (creds !== c || remote.status !== "reconnecting") return;
    try {
      await connectOnce(c);
      // Back. What happened meanwhile may have been missed: ask for the log again.
      handlers.reload?.();
      return;
    } catch (e) {
      if (creds !== c) return;
      // A changed passphrase won't get better by trying again.
      if (e instanceof Refused) return giveUp(e.message);
    }
  }
}

/** Join the log shared at `address` ("192.168.1.20:7373") as `operator`. Resolves when the host has said yes. */
export async function join(address: string, pass: string, operator: string): Promise<void> {
  leave(false);
  const c: Credentials = { address: address.trim(), pass, operator };
  remote.status = "connecting";
  remote.error = "";
  remote.address = c.address;
  try {
    await connectOnce(c);
    creds = c;
  } catch (e) {
    remote.status = "off";
    remote.error = e instanceof Error ? e.message : String(e);
    throw e;
  }
}

/** Ask the host to do `cmd`: the same names and arguments as the application's own commands. */
export function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const socket = ws;
  if (remote.status === "reconnecting") return Promise.reject(new Error("Reconnecting to the host: try again in a moment"));
  if (!socket || socket.readyState !== WebSocket.OPEN || remote.status !== "connected") {
    return Promise.reject(new Error("Not joined to a shared log"));
  }
  const id = nextId++;
  return new Promise<T>((resolve, reject) => {
    const timer = setTimeout(() => {
      pending.delete(id);
      reject(new Error("The host took too long to answer"));
    }, 20000);
    pending.set(id, { resolve: resolve as (v: unknown) => void, reject, timer });
    socket.send(JSON.stringify({ type: "call", id, cmd, args }));
  });
}

/** Leave the shared log, and stop trying to rejoin it. */
export function leave(clear = true) {
  creds = null;
  clearTimeout(retryTimer);
  clearInterval(heartbeat);
  const socket = ws;
  ws = null;
  if (socket) {
    socket.onclose = null;
    socket.close();
  }
  failAll("Left the shared log");
  remote.status = "off";
  remote.operators = [];
  remote.attempt = 0;
  if (clear) remote.error = "";
}
