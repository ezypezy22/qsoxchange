// Joining a log that another computer is sharing (a multi-operator station). The host owns the log; this computer asks
// it for the contacts and sends it each new one over a WebSocket, and the host says what changes. See src-tauri/src/shared.rs.

import type { Changed } from "./api";

export type RemoteStatus = "off" | "connecting" | "connected";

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
}>({ status: "off", address: "", hostCall: "", you: "", operators: [], error: "" });

type Pending = { resolve: (v: unknown) => void; reject: (e: Error) => void; timer: ReturnType<typeof setTimeout> };

let ws: WebSocket | null = null;
let nextId = 1;
const pending = new Map<number, Pending>();

/** What the page wants to hear about. */
export const handlers: {
  /** Another operator (or the host) changed the log. */
  changed?: (change: Changed, by: string) => void;
  /** The log is a different one, or too much changed to follow: ask for it again. */
  reload?: () => void;
  /** The connection ended: the host stopped sharing, or the network dropped. */
  closed?: (why: string) => void;
} = {};

const ws_url = (address: string) => (/^wss?:\/\//.test(address) ? address : `ws://${address.trim()}`);

function failAll(why: string) {
  for (const p of pending.values()) {
    clearTimeout(p.timer);
    p.reject(new Error(why));
  }
  pending.clear();
}

/** Join the log shared at `address` ("192.168.1.20:7373") as `operator`. Resolves when the host has said yes. */
export function join(address: string, pass: string, operator: string): Promise<void> {
  leave(false);
  remote.status = "connecting";
  remote.error = "";
  remote.address = address.trim();
  return new Promise((resolve, reject) => {
    let settled = false;
    const fail = (why: string) => {
      if (!settled) {
        settled = true;
        remote.status = "off";
        remote.error = why;
        reject(new Error(why));
      }
    };
    let socket: WebSocket;
    try {
      socket = new WebSocket(ws_url(address));
    } catch {
      return fail("That isn't an address: use the host's address and port, like 192.168.1.20:7373");
    }
    ws = socket;
    const timeout = setTimeout(() => {
      fail("The host didn't answer. Check the address, and that it's sharing the log");
      socket.close();
    }, 8000);
    socket.onopen = () => socket.send(JSON.stringify({ type: "hello", pass, operator }));
    socket.onmessage = (e) => {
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
          remote.status = "connected";
          remote.hostCall = m.host;
          remote.you = m.you;
          remote.operators = m.operators ?? [];
          resolve();
          break;
        case "refused":
          clearTimeout(timeout);
          fail(m.reason ?? "The host refused");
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
        case "online":
          remote.operators = m.operators ?? [];
          break;
        case "reload":
          handlers.reload?.();
          break;
        case "closing":
          remote.error = m.reason ?? "The host stopped sharing the log";
          break;
      }
    };
    socket.onclose = () => {
      clearTimeout(timeout);
      const was = remote.status;
      if (ws === socket) ws = null;
      failAll("The connection to the host was lost");
      if (!settled) fail("Couldn't reach the host. Check the address, and that the log is being shared");
      else if (was === "connected") {
        const why = remote.error || "The connection to the host was lost";
        remote.status = "off";
        remote.operators = [];
        remote.error = why;
        handlers.closed?.(why);
      }
    };
  });
}

/** Ask the host to do `cmd`: the same names and arguments as the application's own commands. */
export function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const socket = ws;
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

/** Leave the shared log. */
export function leave(clear = true) {
  const socket = ws;
  ws = null;
  if (socket) {
    socket.onclose = null;
    socket.close();
  }
  failAll("Left the shared log");
  remote.status = "off";
  remote.operators = [];
  if (clear) remote.error = "";
}
