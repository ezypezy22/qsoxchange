# QSOXchange

A cross-platform (Windows, Linux, macOS) contest and DX logger for amateur radio.

QSOXchange is a fork of [OpenVKCL](https://github.com/zl2brg/openvkcl) by Simon
Eatough, ZL2BRG, itself in the spirit of VKCL by Mike VK3AVV (SK). It keeps
OpenVKCL's contests and adds to them on its own release schedule.

Built with [Tauri 2](https://tauri.app) (Rust backend) and Svelte.
Changes are listed in [CHANGELOG](CHANGELOG.md).

**How to use it is in the [user guide on the wiki](https://github.com/ezypezy22/qsoxchange/wiki)**:
installing, logging, DX and contests, radio, keyer and rotator control, and
keyboard shortcuts.

## Moving from OpenVKCL

- **Logs:** each operator has one database (a `.qsodb` file, by default
  `Documents/QSOXchange/QSOXchange.qsodb`) that holds all their logs: everyday
  logging and each contest get a log of their own in it. Starting QSOXchange asks
  you to open your database, then to choose a log in it. To keep using a log from
  before databases (`.qsox`) or from OpenVKCL (`.ovkcl`), use **Import log file…**
  (or double-click it): it's added to your database as a new log, and the file
  itself is left exactly as it was.
- **Settings:** the first time QSOXchange runs, it copies OpenVKCL's settings,
  country file, MASTER.SCP, voice keyer recordings and custom contests into its
  own settings folder. OpenVKCL's folder is left as it was, so both can be used.

## Features

- WIA contests: Remembrance Day, Trans-Tasman Low-Band, Harry Angel Sprint,
  John Moyle Memorial Field Day and the VHF-UHF Field Days. Where the rules
  restart serial numbers at 001 on each band, choosing that category ticks
  "Separate serial numbers on each band": any multi-operator entry in the
  VHF-UHF Field Day, multi-two and multi-multi in John Moyle, and multi-multi
  in Trans-Tasman. Single-operator entries keep one series, as do multi-single
  entries in John Moyle and Trans-Tasman.
- WIA VK Shires: shire codes checked against the WIA's own shire list, which
  you can replace whenever the WIA publishes a new one (see
  [VK Shires](#vk-shires)), CQ zones from stations outside VK, and shires and
  zones counted as multipliers on each band and mode.
- NZART HF contests: Jock White Memorial Field Day, Memorial Contest and
  Sangster Shield, with their one-hour (or half-hour) periods, separate serial
  numbers per band, and branch-number multipliers.
- NZART VHF-UHF-SHF-EHF contests: DX Weekend, Low Band, Microwave and Field Day,
  with hourly periods, the Table 1 distance scores, points per km above 70 cm,
  and the machine-mode, QRP and field-station multipliers. Microwave bands are
  labelled in GHz in the UI (`1.2G`, `2.3G`, …); Cabrillo still uses the same
  band designators.
- Live dupe checking with each contest's re-work rules (time intervals, time
  blocks, new grid square), points, multipliers and running score. When a
  station is a dupe, the wait is shown as “in 60 mins” (and counts down), and
  each contact in the log shows a ⏱ countdown beside the call until that
  station can be worked again on that band and mode. Click a column header to
  sort the log; use **Search log** (Ctrl+F / ⌘F) to find a callsign.
- Distance scoring from 6, 8 or 10-character Maidenhead locators.
- A generic contest for events that are not in the list, such as QRP Hours, a
  sprint whose exchange is the air temperature, or the VK shires contest. You
  name it, set the length and bands, and choose the exchange: nothing, a
  serial, a grid locator, or a text field. RST is optional. Nothing is a dupe
  and nothing is scored; the side panel counts contacts, and Cabrillo lists
  that count as the claimed score.
- General logging for everyday operating and DX chasing: no contest rules, ADIF
  modes (SSB, CW, FT8, FT4, …) on every band from 2190m up, name, QTH, comment
  and QSL card / LoTW / eQSL status for each contact. As you type a call it
  shows the station's DXCC country and zones and whether it's a new country, or
  new on this band or mode, for you; the side panel counts countries worked and
  confirmed overall, by band and by phone/CW/data. Filter the log, the counts
  and ADIF exports by date (e.g. from 1 January 2026). Countries come from the
  cty.csv country file: download it from **Lookups…**.
- A DX cluster in general logs, showing only spots of countries you've never
  worked (or, if you choose, also countries new on the spotted band), from
  the last 10 minutes to 2 hours. Clicking one puts the call, band and mode
  on the entry line. It logs in to the WA9PIE network (hrd.wa9pie.net:8000)
  with your callsign by default; change the cluster or login under **Lookups…**.
- ADIF import into any log: contacts already in the log are skipped, and a
  contest log only takes contacts from the contest period on its bands and modes.
  An optional date range imports part of a large file. Other ADIF fields (power,
  LoTW dates, …) are kept and written back out on export.
- Cabrillo 3.0 export with the contest names vklogchecker.com expects, plus ADIF
  and a per-band CSV score sheet (distance, claimed points and running total
  for each contact).
- Radio control for any radio Hamlib supports (just pick the model and serial
  port), FLRig, TCI (cudaSDR, ExpertSDR, Thetis) or a FlexRadio over the
  network: band, mode and frequency follow the radio.
- A keyer on F1–F12, as in N1MM, with Run and Search & Pounce sets of
  messages. In phone modes it plays recorded messages to the radio's sound
  input with PTT through the radio connection (or its VOX); in CW it sends
  typed messages as Morse. F1 is CQ, and **Alt+R** repeats it after a pause
  (**Ctrl+R** sets it) until you type a call or press **Esc**, which also
  stops transmitting. **Ctrl+Shift+F-key** records a voice message from the
  microphone; **Shift+F-key** plays the other set's key and **Alt+U**
  switches sets. Set it up under **Keyer…**.
- CW messages use N1MM's macros: `*` is your call, `!` the call on the entry
  line, `#` the serial number and `{EXCH}` the exchange you send (599 goes
  out as 5NN). They're sent by the radio's own keyer, through Hamlib (most
  Icom, Kenwood, Yaesu and Elecraft radios), FLRig 1.4 or later, TCI or a
  FlexRadio (CWX), or by a K1EL WinKeyer on a serial port. **PgUp** and
  **PgDn** change the speed.
- WSJT-X and JTDX: contacts logged there are logged in the open log here too,
  with their time, band, mode, reports and grid square. Turn it on under
  **Settings › WSJT-X** and point WSJT-X's UDP Server at it (127.0.0.1,
  port 2237, or a multicast address such as 224.0.0.1 to share it with
  JTAlert or GridTracker).
- Backups of your database: a whole copy when it's opened, every hour while
  it's open and when QSOXchange closes (whenever it has changed), the last 20
  kept, in a Backups folder beside the database or one you choose. **Back up
  now** is under **Settings › Backups**.
- Updates: QSOXchange looks for a new version when it starts (and from
  **About**), and installs it and restarts when you click **Update**.
- Super Check Partial: matching calls from MASTER.SCP and your log, plus N+1
  (one character different) suggestions, as you type. Download the latest
  MASTER.SCP from **Lookups…** or import your own file. MASTER.SCP and the
  cty.csv country file also download in the background at startup when missing
  or more than a week old, and the VK Shires list when missing.
- QRZ.com lookups: name, location and grid for each callsign (needs a QRZ.com
  XML subscription for more than name and country).
- Opening a log in a newer QSOXchange adds any new columns without bumping the
  file version, so older app versions can still open it.
- Dark appearance by default, with a light theme one click away (the sun/moon
  icon at the top right).
- All of an operator's logs are in a single SQLite database (`.qsodb`); every
  contact is written to disk as soon as it's logged. Deleted contacts and logs
  stay in the file, hidden, so a mistaken delete can be recovered.

## Using it

1. **Open your database**, then **New log** - give the log a name, pick the contest,
   start time, your callsign and exchange details,
   or **General logging (DX)** for an everyday logbook.
   WIA contests that use an overlay offer Youth, Rookie and YL as well as none.
   Contests with local-time scoring (Remembrance Day's 01:00-06:00 triple points)
   also ask for your time zone during the contest; it defaults to this computer's
   offset on the contest date, so change it if your PC clock is set to UTC or
   you're operating away from home.
   Choosing one of those categories ticks "Separate serial numbers on each
   band". Changing back to a category that uses one series clears the tick.
   The box can still be changed by hand until the category changes again, and
   opening an existing log leaves its saved choice alone.
2. Type a callsign. The status line shows DUPE, points and new multipliers as you type.
   Super Check Partial matches appear underneath (calls already in the log are
   highlighted; click one to use it), with the QRZ.com details when enabled.
3. **Space** moves to the next exchange field, **Enter** logs, **Esc** clears.
   RST sent is shown before RST received. In a contest, Space and Tab go from
   the call to RST sent, then RST received, then the serial, number and locator. In a general log
   it goes call, RST sent, RST received, name, then comment. **Tab** does the
   same (and also works in name and comment, where Space types a space), but
   stops on the **Log** button after the last field; **Shift+Tab** goes back.
   Both wrap round to the call.
   Without a radio connected, **Alt+Up/Down** changes band and **Alt+Left/Right** changes mode.
   Tick **Enter time** to log a contact at a chosen time. A time more than a
   minute ahead is marked as in the future.
4. Double-click a contact in the log to edit it, or right-click for Edit /
   Delete (delete asks for a second click to confirm). The same future-time
   warning appears when editing. Click the clock to show times in UTC or local
   time; the log and exports always use UTC. The sun/moon icon next to it
   switches between dark and light appearance.
5. **Cabrillo…** previews the log and saves it for upload to
   [vklogchecker.com](https://www.vklogchecker.com).
6. **Score sheet** writes per-band log sheets (CSV) with the period, points,
   running total and new multipliers for each contact, plus a band and mode
   summary - what the Jock White Field Day summary sheet and the NZART VHF
   contests ask for. For the VHF contests, email it with your station details
   and signed declaration to vhfcontest@nzart.org.nz within two weeks. To claim
   the multipliers, tick the bands you ran QRP on and set *Station* to PORTABLE
   (field station) in the setup.
7. **About** shows the version, licence and author details.

In contests that exchange an NZART branch number, the branch box fills in from
your last contact with that station, so you only type it once.

### VK Shires

VK stations send RS(T) and their shire code (e.g. `59 BU4`); stations outside
VK send RS(T) and their CQ zone (e.g. `59 32`). The codes come from the WIA's
official list (**Shire.db3**, the same file VKCL uses), which changes from time
to time, so QSOXchange reads the WIA's own file rather than keeping a copy. It
downloads in the background the first time QSOXchange starts, and is kept with
MASTER.SCP and the country file. When the WIA publishes a new list, update it
under **Lookups…**: **Download latest** fetches it from the
[VK Shires page](https://www.wia.org.au/members/contests/wavks/), and
**Import file…** takes a copy you've been sent. A file that isn't a shire list
leaves the old one in place, and a new list is used straight away.

With the list in place, the Shire/Zone box shows the shire's name (or "CQ zone
32") as you type, and warns about a code that isn't on the list: the WIA
deducts points for those, and they don't count as multipliers. Type part of a
code or a place name (`bu`, `bunda`) to get a list of matching shires: arrows
choose, Enter, Space or Tab takes one. The setup dialog checks your own shire
code the same way. Without the file, any code is accepted and counted, and the
entry line says the list is missing.

Rovers choose **ROVER** as the station category. When you move, click
**Moved…** next to Sent on the entry line and choose the new shire; contacts from
then on send it. Each shire you operate from counts its multipliers again, and
stations can work you again once you're in a new shire (likewise, a rover you
work from a new shire isn't a dupe). A contact less than 5 minutes after the last
one from a different shire is flagged, as the rules require that gap. The rules
also require at least two shires.

### Radio control

QSOXchange talks to the radio through one of:

- **A radio on a USB or serial port** - pick the radio model (any radio
  [Hamlib](https://hamlib.github.io) supports), the serial port and baud rate.
  QSOXchange runs Hamlib's `rigctld` for you while connected and restarts it if
  the radio is switched off and on. `rigctld` is included in the Windows
  installer; on Linux the `.deb`/`.rpm` pull in Hamlib (or
  `sudo apt install libhamlib-utils`), and on macOS install it with
  `brew install hamlib`. On Linux your user needs to be in the `dialout` group
  to open serial ports.
- **A rigctld you run yourself** (default port 4532), e.g. on another computer:
  `rigctld -m 3073 -r /dev/ttyUSB0 -s 19200`.
- **FLRig** (default port 12345).
- **TCI**, the WebSocket interface built into SDR software: cudaSDR (default
  port 50001), ExpertSDR (40001) or Thetis. Enable the TCI server in the SDR
  program. The SDR pushes frequency and mode changes as they happen, and each
  logged contact is marked on its band display (turn this off in **Radio…**).
- **FlexRadio** 6000, 8000 and Aurora series, directly over the network with
  the SmartSDR API (port 4992); no SmartSDR CAT or DAX needed, so it works on
  macOS and Linux too. **Find radios** fills in the radio's address. QSOXchange
  follows the transmit slice (SmartSDR or another client must have a slice
  open) and can mark logged contacts as spots on the panadapter. With no slice
  open it stays connected and shows that in the header. On a Mac, allow
  QSOXchange under System Settings → Privacy & Security → Local Network the
  first time.

Choose **Radio…** and connect. The connection is remembered and re-established
when the app starts.

On Linux, the packaged app appears under the **Hamradio** menu where that
submenu exists (KDE with `extra-xdg-menus`), otherwise under Internet.

## Contest definitions

How the five distance-scored contests turn a locator pair into points is
described in [Radial distance scoring](docs/radial-distance-scoring.md).
A post-v1.0 sketch for several PCs sharing one log is in
[Multi-station shared logging](docs/multi-station-logging.md).
The other contests award fixed points.

Contest rules live in TOML files in [`src-tauri/contests`](src-tauri/contests)
and are built into the app. To change a rule without rebuilding, or to add a
contest, put a `.toml` file in the app's `contests` folder; a file with the same
`id` as a built-in contest replaces it:

| Platform | Folder |
| --- | --- |
| Linux | `~/.config/com.qsoxchange.app/contests/` |
| Windows | `%APPDATA%\com.qsoxchange.app\contests\` |
| macOS | `~/Library/Application Support/com.qsoxchange.app/contests/` |

Check the current WIA and NZART rules before each contest; they change from
year to year.

The NZART contests assume the usual NZ daylight-saving dates: periods start at
04:00 UTC on the Saturday (17:00 NZDT), and the Low Band contest's Sunday period
is widened to cover the end of daylight saving overnight. NZART also accepts
latitude and longitude; QSOXchange only uses locators, so use 8 characters above
2.4 GHz, where the rules ask for about 1 km precision.

## Development

Prerequisites: Rust (stable), Node.js 20+, and on Linux the WebKitGTK 4.1
development packages (see the [Tauri prerequisites](https://tauri.app/start/prerequisites/)).

```sh
npm install
npm run tauri dev        # run the app with hot reload
npm run check            # type-check the frontend
cd src-tauri && cargo test
npm run tauri build      # build an installer for this platform
```

Windows builds bundle Hamlib from `src-tauri/hamlib/`: copy `rigctld.exe`, the
`.dll` files and the licence files from the
[Hamlib Windows release](https://github.com/Hamlib/Hamlib/releases) there first
(the release workflow does this automatically).

Pushing a `v*` tag to GitHub builds installers for all three platforms
(`.github/workflows/release.yml`) and attaches them to a draft release.
macOS builds need an Apple Developer ID to be signed and notarised; unsigned
builds will show a security warning when opened.

The release also carries the update files and `latest.json`, which installed
copies read (from the latest published release) to update themselves. They're
signed with the updater key: its public half is in `tauri.conf.json`, and the
private half goes in the repository secret `TAURI_SIGNING_PRIVATE_KEY`.
Without that secret the release build fails. Installed copies can only fetch
updates while the releases can be downloaded without signing in to GitHub.

### Platform notes

- **macOS:** Big Sur (11.0) or later. The app uses the system WKWebView; older
  releases that advertised 10.13 could install on Big Sur/Monterey but showed a
  black window because the frontend was built for Safari 16.4+. Release builds
  now target ES2020 (and Safari 14 for CSS) so Big Sur's WebKit can run them.
  Windows installers still target Chrome 105 (WebView2).
- **Linux:** Same ES2020 frontend target as macOS (webkit2gtk). Needs WebKitGTK
  4.1 to build and run.
- **Windows:** WebView2 / Chrome 105 build target; unchanged by the macOS fix.

## Licence

© 2026 VK2YI and contributors. Based on [OpenVKCL](https://github.com/zl2brg/openvkcl),
by Simon Eatough (ZL2BRG).

QSOXchange is free software: you can redistribute it and/or modify it under the
terms of the GNU General Public License as published by the Free Software
Foundation, either version 3 of the License, or (at your option) any later
version. It is distributed in the hope that it will be useful, but WITHOUT ANY
WARRANTY; see [LICENSE](LICENSE) for details.

The Windows installer includes Hamlib's `rigctld`, which is licensed under the
GNU LGPL and GPL; its licence files are installed alongside it.
