# Multi-station shared logging

Running QSOXchange on several computers against **one** contest log: a multi-operator station.

## How to use it

On the computer that will keep the log (the **host**):

1. Open the log, then choose **Share log…**, give it a passphrase of at least eight characters, and press **Start sharing**.
2. It shows the address the others type, like `192.168.1.20:7373`. Your computer's firewall may ask whether to let QSOXchange
   accept connections: say yes.

On each of the other computers:

1. Choose **Join shared log…**, type the host's address and passphrase, and your own callsign (it's put on each contact you make).
2. You then see the host's log. Logging, editing, deleting, the QTC window and the dupe checks all work on it, and every computer
   sees the others' contacts as they're made.

Each computer keeps its **own radio, voice keyer and DX cluster**. The host keeps the log, scores it, checks dupes and gives out the
serial numbers, so two operators can't send the same one. Contacts are stamped with the operator's callsign.

A joined computer can't open or make another log, import or export, or make the Cabrillo file: the host does those, from its own copy.
Pop-out panels aren't available while joined. The connection isn't encrypted, so use it on a network you trust, or over a VPN such as
Tailscale. To stop, the host opens the same window (the button reads **Sharing (2)** once others have joined) and presses
**Stop sharing**; a joined computer chooses **Leave**.

## How it works (see `src-tauri/src/shared.rs`)

- The host runs a small WebSocket server. A joining computer says hello with the passphrase and its callsign, then sends `call`
  messages with the same command names and arguments the application's own screens use (`log_qso`, `check_qso`, `update_qso`,
  `delete_qso`, `delete_qsos`, `qtc_offer`, `qtc_send`, `get_log`, `scp_lookup`) and nothing else.
- The host does the work, then sends everyone else the small change the screen already takes (a contact and what its scoring touched,
  with the new score), so a long log stays quick. If the log changes as a whole (another is opened, the setup is edited) they ask for
  it again.
- The joined computer's front end sends these commands to the host instead of running them locally (`src/lib/remote.svelte.ts` and the
  `routed` function in `src/lib/api.ts`).

## Not built yet

- A joined computer can't log while it is disconnected: it rejoins by itself, but a contact entered meanwhile is refused, not kept to send later.
- Same-band warnings when two operators call the same station at once (the host's dupe check does see each contact the moment it is
  made).
- A host that fails, or handing the log to another computer.
- Encryption, and finding hosts by themselves (you type the address).
- Editing the setup (categories, the exchange you send) from a joined computer, and running the pop-out panels there.

---

# Design notes (written before it was built)


Typical use: multi-op field day or club station, each PC on a **different band**.

## What we have today

- One `.qsox` SQLite file, opened by a single process ([`src-tauri/src/store.rs`](../src-tauri/src/store.rs)).
- QSOs are loaded into memory (`OpenLog.qsos`); scoring and dupes are recomputed in Rust on each change ([`src-tauri/src/contest/engine.rs`](../src-tauri/src/contest/engine.rs)).
- No multi-writer, no sync, and no station identity beyond the QSO `operator` field.

Putting the file on a network share and opening it from two PCs will not work reliably (locking, stale in-memory state, serial races).

## Contest reality

| Concern | Different bands | Same band |
| --- | --- | --- |
| Dupes / rework | Usually independent | Must see each other’s QSOs live |
| Serials | Often per-band already | One series needs a single allocator |
| Score | Needs the full combined log | Same |
| Rig | Per PC | Per PC |

Design for **multi-op, multi-band first**; same-band is the harder edge case.

## Options

```mermaid
flowchart TB
  subgraph bad [Avoid as primary]
    smb["Shared .qsox on SMB/NFS"]
  end
  subgraph ok [Viable]
    host["Host PC = log server\nothers = thin clients"]
    sync["Event sync\nappend QSO ops to shared store"]
  end
  smb -->|"fragile locks / stale UI"| fail[Corruption or missed dupes]
  host --> lan[LAN WebSocket or HTTP]
  sync --> lan
```

### 1. Shared file on a network drive — not the main design

SQLite over SMB/NFS is a known footgun. Possible only as a desperate “export only” path, not for live multi-op.

### 2. Host / clients on the LAN — best fit for QSOXchange

- One PC **owns** the `.qsox` (or runs a small local service).
- Other PCs connect as clients: log QSOs, receive score/dupe updates, keep their own radio link.
- The host runs the existing contest engine; clients are UI + rig + “submit QSO”.

**Pros:** one writer, correct serials/dupes/score, reuses today’s model.  
**Cons:** host must stay up; need discovery (e.g. mDNS) and basic LAN auth.

### 3. Peer sync of QSO events — more flexible, more work

Each PC writes locally; append-only events merge (by id/time). The engine re-runs on the merged set.

**Pros:** no single host.  
**Cons:** serial allocation and conflict UX get hard; overkill if one shack PC can be the host.

## Recommended direction

**LAN host + clients**, with these rules:

1. **Open** — “Share this log on the LAN” on the host; others “Join shared log…”.
2. **Writes** — only the host inserts/updates/deletes; clients send commands.
3. **Reads** — host pushes log version / delta (aligned with sending less of the log to the UI).
4. **Serials** — host allocates; per-band serial contests stay simple; a global series stays consistent.
5. **Operator** — each client sets an operator call; stamped on QSOs.
6. **Band** — each client follows its own radio; UI can highlight “your band” vs the full log.
7. **Offline** — if the host drops, clients queue or go read-only (decide explicitly when building).

## What not to do early

- Don’t make “shared folder `.qsox`” the product promise.
- Don’t split into one file per band and merge only at Cabrillo time — live dupes and score suffer.
- Don’t require cloud or internet for a field-day LAN.

## Phases after v1.0

1. **Doc + spike** — host command API: `log_qso` / `get_view` over localhost, then LAN.
2. **MVP** — two clients, different bands, live dupes + serials + score; operator field.
3. **Hardening** — reconnect, host failover story, same-band warnings, setup locked to the host.
4. **Optional** — read-only “scoreboard” tablet.

## Open decisions (when this is picked up)

- UDP/mDNS discovery vs paste `host:port`.
- Whether setup (categories, sent exchange) is host-only.
- Whether clients may edit/delete any QSO or only their own.
- Cabrillo/ADIF only from the host, or from any client as a pull.
