# QSOXchange chat server

The chat that QSOXchange connects to: four rooms (General, DX, HF, VHF/UHF)
where stations running QSOXchange talk, with who's online. One small program,
no database: the last 200 messages in each room are kept in memory, so they're
gone when it restarts.

Stations sign in with their callsign only, so anyone can claim any call.

## Run it

With Rust installed:

```sh
cargo build --release
QSOX_CHAT_ADDR=0.0.0.0:8080 ./target/release/qsoxchange-chat
```

Or with Docker:

```sh
docker build -t qsoxchange-chat .
docker run -d --name qsoxchange-chat --restart unless-stopped -p 127.0.0.1:8080:8080 qsoxchange-chat
```

| Setting             | Default        | What it is                     |
|---------------------|----------------|--------------------------------|
| `QSOX_CHAT_ADDR`    | `0.0.0.0:8080` | Address and port to listen on  |
| `QSOX_CHAT_HISTORY` | `200`          | Messages kept in each room     |
| `QSOX_CHAT_MAX_CONNECTIONS` | `500`  | Stations connected at once; more are refused |

`GET /health` answers `ok`, for uptime checks.

## Put it behind HTTPS

QSOXchange connects with `wss://`, so put the server behind a proxy that
handles TLS. With [Caddy](https://caddyserver.com), which gets the certificate
itself, the whole `Caddyfile` is:

```
chat.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

Then in QSOXchange, under Settings → Chat, turn chat on and set the server to
`wss://chat.example.org/ws`.

## Protocol

JSON text frames over a WebSocket at `/ws`.

From the station:

- `{"type":"hello","call":"VK2YI"}` first, within 10 seconds.
- `{"type":"say","room":"dx","text":"3B9KW 21025 CW"}`: up to 500 characters,
  at most 5 messages in 10 seconds.

From the server:

- `welcome`: `you` (the callsign), `rooms` (`id`, `name`), `history` (recent
  messages) and `online` (callsigns).
- `message`: `id`, `room`, `call`, `text`, `time` (Unix milliseconds).
- `online`: `calls`, whenever someone connects or leaves.
- `error`: `text`.
