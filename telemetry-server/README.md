# QSOXchange check-ins

How many copies of QSOXchange are in use, and on what. Each copy that hasn't turned it off (**About › Say anonymously
that this copy is in use**) sends one check-in a day, a little after it starts:

```json
{"id": "5f0c…(32 hex digits)", "version": "27.1.2", "os": "windows", "os_version": "Windows (Version 10.0.26100.2605)",
 "arch": "x86_64", "source": "store", "lang": "en-AU"}
```

The ID is random, made by that copy for itself (`checkin.json` beside its settings), and is made again if the check-in
is turned off and on. Nothing else is sent: no callsign, no position, nothing from the logs. The server keeps that
day's row for the ID, and no addresses (the asker's is held in memory for the hour's rate limit only). Rows older than
400 days are deleted.

The app is given this server's address as the `QSOX_TELEMETRY_URL` secret in `release.yml`
(`https://chat.example.org/checkin-xxxxxxxxxx`), so it's compiled in but never in the source; a build without it
sends nothing.

## Run it

Beside the chat server, behind the same proxy:

```sh
docker build --pull -t qsoxchange-telemetry .
docker volume create qsoxchange-telemetry
docker run -d --name qsoxchange-telemetry --restart unless-stopped \
  --read-only --cap-drop ALL --security-opt no-new-privileges \
  --memory 128m --cpus 0.5 --pids-limit 100 \
  --log-opt max-size=10m --log-opt max-file=3 \
  -v qsoxchange-telemetry:/data \
  -e QSOX_TELEMETRY_PATH=/checkin-xxxxxxxxxx \
  -e QSOX_TELEMETRY_STATS_KEY=a-long-random-key \
  -p 127.0.0.1:8082:8082 qsoxchange-telemetry
```

| Setting | Default | What it is |
|---|---|---|
| `QSOX_TELEMETRY_ADDR` | `0.0.0.0:8082` | Address and port to listen on |
| `QSOX_TELEMETRY_DB` | `telemetry.db` (`/data/telemetry.db` in the image) | The SQLite file |
| `QSOX_TELEMETRY_PATH` | `/checkin` | The path check-ins are sent to. One hard to guess keeps casual probing away. Letters, digits, `-`, `_` and `/` |
| `QSOX_TELEMETRY_STATS_KEY` | none | The stats page's key, 12 characters or more. Without it there's no stats page |
| `QSOX_TELEMETRY_PER_HOUR` | `30` | Check-ins from one address in an hour (a club's copies can share one). An IPv6 address counts by its /64 |
| `QSOX_TELEMETRY_PER_MINUTE` | `600` | Check-ins from everyone together in a minute, so many addresses at once can't keep it busy |
| `QSOX_TELEMETRY_NEW_PER_DAY` | `2000` | Copies not seen before, taken in a day, so made-up IDs can't fill the database or the numbers. Raise it if a release brings more |
| `QSOX_TELEMETRY_TRUST_PROXY` | `1` | Take the asker's address from the proxy's `X-Forwarded-For`. `0` if it's reached without the proxy |

`GET /health` answers `ok`. A request over 2 KB is turned away before it's read.

The check-in address is compiled into the app, so anyone with a copy can find it: the path keeps casual scanners
away, not a determined person. The limits above are what stop a flood; the stats key is what keeps the numbers
private.

## Behind HTTPS

In the chat server's `Caddyfile`, with the same path as `QSOX_TELEMETRY_PATH`:

```
chat.example.org {
    handle /checkin-xxxxxxxxxx* {
        reverse_proxy 127.0.0.1:8082
    }
    handle {
        reverse_proxy 127.0.0.1:8080
    }
}
```

Keep 8082 closed to the internet.

## The numbers

`https://chat.example.org/checkin-xxxxxxxxxx/stats?key=a-long-random-key`: copies active today, in the last 7 and 30
days, new ones, and the last 30 days by system, source (GitHub, Store, Android), version, language and system version,
with each day's count. A wrong key or none is a 404.

Or ask the database: `sqlite3 telemetry.db "SELECT os, COUNT(DISTINCT id) FROM checkin WHERE day > date('now','-30 days') GROUP BY os"`.
