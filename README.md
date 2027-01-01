# QSOXchange

**A contest, DX and portable-activation logger for amateur radio, for Windows, macOS, Linux and Android.**

One database for every log, from a weekend contest to years of everyday DX, with POTA, WWFF and SOTA activations that
work offline in the field, and a phone app that logs at the park and hands the log to the computer at home.

| Your computer | Get it |
| --- | --- |
| **Windows** | **[From the Microsoft Store](https://apps.microsoft.com/detail/9NSB8G11CD1V)** (recommended): signed, so it installs without a warning, and the Store keeps it up to date. The installer (`.exe` or `.msi`) is on the [Releases page](https://github.com/ezypezy22/qsoxchange/releases/latest) too. |
| **macOS** | The universal `.dmg` from the [Releases page](https://github.com/ezypezy22/qsoxchange/releases/latest). |
| **Linux** | The `.deb`, `.rpm` or AppImage from the [Releases page](https://github.com/ezypezy22/qsoxchange/releases/latest). |
| **Android** | The `.apk` from the [Releases page](https://github.com/ezypezy22/qsoxchange/releases/latest), on the phone or tablet (Android 8 or later). |

Copies from the Releases page update themselves, and the phone app says when there's a new one. Free, and open source
under the GPL.

- **How to use it:** the [user guide on the wiki](https://github.com/ezypezy22/qsoxchange/wiki).
- **What's changed:** the [CHANGELOG](CHANGELOG.md).
- **Problems and ideas:** [Issues](https://github.com/ezypezy22/qsoxchange/issues), or **Report a problem** in the app,
  which fills in what's needed (with passwords and keys left out).
- **Supporting it:** QSOXchange is free and will stay free; [here's how you can help](#supporting-qsoxchange).

![QSOXchange's main window: the band spectrum with spots, the entry line and keyer, the log, and the DXCC, band,
conditions and grey line panels](docs/images/main-window.png)

## Highlights

- **Over 70 contests with live scoring**, worldwide, Oceania, North American, European and Asian, with dupe
  checking, Super Check Partial, an N1MM+-style keyer and Enter Sends Messages.
- **Park and summit activations** (POTA, WWFF / VKFF, SOTA, SiOTA, ZLOTA, WWBOTA): park details and maps kept for the
  field, spot yourself as you start, park-to-park and summit-to-summit, and the upload files each program takes.
- **A phone app for the field:** log with your thumb, see who's spotting you, chat, and send the log home to your main
  logger, which does the uploads.
- **Your station, connected:** radio control (Hamlib, FLRig, TCI, FlexRadio), WSJT-X and JTDX, rotators (including the
  microHAM ARCO over the network) and motorised antennas.
- **A storm watch that protects the station:** a warning before a thunderstorm or strong gust reaches you, and, if you
  want, antennas disconnected at a 4O3A Antenna Genius and power switched off at TP-Link Tapo plugs before it arrives.
- **Every award in one place:** DXCC, WAZ, WAS, WPX, IOTA, VUCC, the WIA awards and more, from QRZ.com, Club Log, LoTW
  and eQSL confirmations.

<table>
  <tr>
    <td width="70%"><img src="docs/images/park-activation.png" alt="A park activation: the park's details and map, progress toward a valid activation for each park, and park spots to hunt"></td>
    <td width="30%"><img src="docs/images/side-panels.png" alt="The side panels: the rotator's compass, the DX cluster, DXpeditions on the air, and contests coming up"></td>
  </tr>
  <tr>
    <td>A park activation (POTA and WWFF together): the park and its map, kept for the field, how far to a valid activation, and park spots.</td>
    <td>The rotator, the DX cluster, DXpeditions and contests coming up.</td>
  </tr>
</table>

## What it does

### Logging
- **One database for all your logs:** a `.qsodb` file (SQLite) with everyday logging and each contest as a log of its
  own. Every contact is on disk as soon as it's logged, with its own ID that goes with it wherever it's copied, and a
  deleted contact or log can be brought back. The database is backed up when it's opened, hourly while it changes, and
  on closing.
- **General logging and DX:** every ADIF band and mode. As you type a call, it shows the station's country, zones and
  whether it's new for you (overall, on the band or on the mode), with the name and QTH from QRZ.com or HamQTH and your
  other logs. A call that doesn't look like one is asked about before it's logged.
- **Awards:** DXCC, CQ WAZ, WAC, CQ WPX, WAS, IOTA, DX Marathon, VUCC, POTA and WWFF parks hunted, and the WIA awards
  (WIA DXCC, Oceania, VK call areas, Grid Square, Islands of Australia and more): how far along you are, and what to
  claim. A year in review, too.
- **Online logbooks:** QRZ.com lookups and the QRZ Logbook, Club Log, LoTW (through TQSL) and eQSL: uploads as you log
  or in a batch, and confirmations fetched back.
- **Import and export:** ADIF (from any logger; extra fields are kept), N1MM+, Cabrillo 3.0 (checked before it's
  saved) and score sheets.

### Activations
- **Park activations:** POTA, WWFF / VKFF, AUSParks, SiOTA silos, ZLOTA and WWBOTA bunkers. Park details and maps kept
  on the device for the field, two-fers and more, progress toward each activation, spot yourself as you start (POTA,
  ParksnPeaks, WWBOTA), park spots to hunt, and the upload files pota.app and the WWFF log manager take.
- **Summit activations:** SOTA logs with your summit's reference checked as you type, progress toward the four
  contacts that activate it, summit-to-summit contacts, summit spots from ParksnPeaks, and the ADIF the SOTA database
  takes.

### Contests
- Live dupe checking with each contest's rules, points, multipliers and running score, Super Check Partial
  (MASTER.SCP, your log and N+1), rate and pace, missing multipliers, and QTCs (WAE).
- **Over 70 contests built in.** Worldwide: CQ WW DX (CW, SSB, RTTY), CQ WPX (CW, SSB, RTTY), CQ 160 (CW, SSB), WW
  Digi DX, IARU HF World Championship, International FT Challenge, Stew Perry Topband, and the weekly CWops CWT, K1USN
  SST and ICWC MST.
- **Australia and Oceania:** WIA Remembrance Day, John Moyle Memorial Field Day, Ross Hull Memorial, VHF-UHF Field
  Day, Trans-Tasman Low-Band, Harry Angel Memorial 80m Sprint and VK Shires; ALARA; Oceania DX (CW, SSB); Asia-Pacific
  Sprint; and NZART's Jock White Memorial Field Day, Memorial Contest, Sangster Shield, VHF DX Weekend, VHF Field Day,
  VHF Low Band and Microwave.
- **North America:** ARRL DX (CW, SSB), Sweepstakes (CW, Phone), 10 Meter, 160-Meter, RTTY Roundup, International
  Digital and Field Day; the North American QSO Party (CW, SSB, RTTY) and the NCCC Sprint.
- **Europe:** WAE DX (CW, SSB, RTTY), RSGB IOTA and Commonwealth (BERU), EU DX, Russian DX, King of Spain (CW, SSB),
  REF (CW, SSB), UBA DX (CW, SSB), Scandinavian Activity (CW, SSB), Worked All Germany, PACC, SP DX, HA DX, LZ DX, 9A
  DX, YUDX, Holyland DX and WW PMC (Peace Messenger Cities).
- **Asia:** All Asian DX (CW, Phone) and JIDX (CW, SSB).
- A **generic contest** for events that aren't listed, and your own contest definitions (below).
- **Multi-operator:** several computers on one log, over the network.

### Phones and tablets (Android)
- **A logging screen made for a thumb:** a number row for calls, commands typed in the call box (a band, a frequency,
  a power), several calls at once for a pile-up, and Undo.
- **In the field:** where you are from the phone's location, the parks near you, who's spotting you (people and the
  RBN), the radio over Bluetooth (IC-705) or USB, and the storm watch for where you are.
- **Chat** with other QSOXchange stations, as the same station as your computer.
- **Field loggers:** pair a phone, tablet or laptop with your main logger once (with a code on both screens), and the
  log goes home over the network or as a file. Each contact comes over once, and the main logger does the uploads.
  [How to set it up](docs/field-computers.md).

### Station
- **Radio control:** any radio Hamlib supports (QSOXchange runs `rigctld` for you), FLRig, TCI (ExpertSDR, Thetis and
  others) and FlexRadio over the network, shared with WSJT-X or JTDX.
- **Keyer** on F1–F12, as in N1MM+: recorded voice messages, and CW sent by the radio or a K1EL WinKeyer, with CQ
  repeat and Enter Sends Messages.
- **Rotators:** Hamlib (rotctld), PstRotator, or a GS-232A controller on the network such as the microHAM ARCO, with a
  compass to point and turn. **Antenna controllers:** UltraBeam and SteppIR, following the radio.
- **WSJT-X and JTDX:** their contacts are logged here as they're made.
- **Protecting the station** when a storm comes: antenna switches (4O3A Antenna Genius; UltimaRF) disconnected and
  TP-Link Tapo plugs switched off, on a button on the warning or by themselves when the storm is close. Never while a
  radio is transmitting, and put back only when you say.

  <img src="docs/images/storm-watch.png" width="480" alt="A storm watch warning with buttons to disconnect the antennas and switch the power off, and when that will be done by itself">

### On screen
- **DX cluster** with filters, the Reverse Beacon Network and PSK Reporter, an alert when you're spotted, and a
  DXpedition ticker.
- **Band spectrum** with a waterfall, a **world map** (spots, contacts, greyline, aurora, who hears you), conditions,
  and **Mission control**, a full-screen dashboard for a second screen.
- **Storm watch:** a notification and a banner before a thunderstorm or a strong gust reaches your QTH, from the
  forecast.
- **Chat** between QSOXchange users: rooms, your own rooms (open or locked), private messages, and who's online.
- Minimal, Standard and Advanced views, panels you can move, hide or pop out into their own windows, dark and light
  themes, and touch-screen sizing.

## Supporting QSOXchange

QSOXchange is free, and will stay free. **Making it does cost money**, though, every month and every year, and I'm
asking for a little help with three things:

- **Signing the macOS app** (yearly). An Apple Developer membership lets the Mac app be signed and notarised, so macOS
  opens it without warning that it's from an unidentified developer.
- **Signing the Windows installer** (monthly or yearly). A code-signing certificate from Microsoft, so Windows
  SmartScreen stops warning about "an unrecognised app" when you install or update.
- **The AI tools used to develop it** (monthly). Much of QSOXchange's new work, its fixes and its testing are done
  with AI coding assistants, which are paid by subscription.

If QSOXchange is useful to you, the price of a takeaway dinner on **[Ko-fi](https://ko-fi.com/ezypezy)** makes a
real difference. Every tip goes to these costs.

### 🎯 Goals

What your support is working towards, one at a time:

| Goal | Progress |
| --- | --- |
| **Signing the Mac app:** no more "unidentified developer" warning | `█░░░░░░░░░` 13% |
| **Signing the Windows installer:** no more SmartScreen warning | `░░░░░░░░░░` waiting its turn |
| **Keeping the development tools running:** every month | `░░░░░░░░░░` waiting its turn |

Each goal reached is announced in the release notes, with thanks to everyone who got it there.

### 📻 Supporters

Every supporter is on the air here, at their power level:

| Level | Who |
| --- | --- |
| 🔴 **DXpedition**: a monthly Ko-fi membership, kept up for a year | *the first DXpedition is still to sail* |
| 🟠 **Kilowatt**: a monthly Ko-fi membership | *be the first on the band* |
| 🟡 **100 Watts**: more than one tip | *be the first on the band* |
| 🟢 **QRP**: a tip | **VK3IK** Chris |

**To appear here, put your callsign in your Ko-fi message.** Leave it out to stay anonymous: every tip counts just the
same. Support is thanks, never a key: every feature of QSOXchange is for everyone.

Not able to tip? Reporting bugs, suggesting features and telling other hams about QSOXchange help just as much.

## Privacy

Your logs, settings and keys stay on your computer or phone, and go only where you send them (QRZ, LoTW, Club Log, a
cloud folder, the chat). Once a day QSOXchange also says, anonymously, that a copy is in use: a random ID it made for
itself, its version, the system and its version, where it came from (GitHub, the Store, Android) and the system's
language. No callsign, no position, nothing from your logs. It shows how many use QSOXchange and on what, and which
languages are wanted. Turn it off in **About**, and the ID is forgotten. The server is [telemetry-server/](telemetry-server/).

## About

QSOXchange is a fork of [OpenVKCL](https://github.com/zl2brg/openvkcl) by Simon Eatough, ZL2BRG, itself in the spirit of
VKCL by Mike VK3AVV (SK). It keeps OpenVKCL's contests and adds to them on its own release schedule, with
contributions from others (thanks to everyone credited in the release notes). It's built with
[Tauri 2](https://tauri.app) (a Rust backend) and Svelte.

## Moving from OpenVKCL

- **Logs:** each operator has one database (by default
  `Documents/QSOXchange/QSOXchange.qsodb`) that holds all their logs. To keep using a log from
  OpenVKCL (`.ovkcl`) or from QSOXchange before databases (`.qsox`), use **Import log file…** in
  the log chooser (or double-click the file): it's added to your database as a new log, and the
  file is left as it was.
- **Settings:** the first time QSOXchange runs, it copies OpenVKCL's settings, country file,
  MASTER.SCP, voice keyer recordings and custom contests into its own settings folder.
  OpenVKCL's folder is left as it was, so both can be used.

## Contest definitions

Contest rules live in TOML files in [`src-tauri/contests`](src-tauri/contests) and are built
into the app. To change a rule without rebuilding, or to add a contest, put a `.toml` file in
the app's `contests` folder; a file with the same `id` as a built-in contest replaces it:

| Platform | Folder |
| --- | --- |
| Windows | `%APPDATA%\com.qsoxchange.app\contests\` |
| macOS | `~/Library/Application Support/com.qsoxchange.app/contests/` |
| Linux | `~/.config/com.qsoxchange.app/contests/` |

What the files can say is in [Custom contests](https://github.com/ezypezy22/qsoxchange/wiki/Custom-Contests)
on the wiki, and how distance-scored contests turn a pair of locators into points is in
[Radial distance scoring](docs/radial-distance-scoring.md). **Check the current rules before
each contest:** they change from year to year.

## Development

Prerequisites: Rust (stable), Node.js 20 or later, and on Linux the WebKitGTK 4.1 development
packages (see the [Tauri prerequisites](https://tauri.app/start/prerequisites/)).

```sh
npm install
npm run tauri dev                    # run the app with hot reload
npm test                             # the frontend's tests
npx svelte-check --threshold error   # type-check the frontend
cd src-tauri && cargo test           # the backend's tests
npm run tauri build                  # build an installer for this platform
```

Windows builds bundle Hamlib from `src-tauri/hamlib/`: copy `rigctld.exe`, `rotctld.exe`, the
`.dll` files and the licence files from the
[Hamlib Windows release](https://github.com/Hamlib/Hamlib/releases) there first (the release
workflow does this itself).

The chat server is in [`chat-server`](chat-server), with its own
[README](chat-server/README.md) for running it (Docker or Rust) behind HTTPS.

### Android

The phone and tablet app is the same code with a field view for activations (`FieldView.svelte`), built by
Tauri's Android tooling. It needs a JDK 17, the Android SDK and NDK (`ANDROID_HOME`, `NDK_HOME`, `JAVA_HOME`), and
the Rust Android targets (`rustup target add aarch64-linux-android`).

```sh
npm run android:debug     # a debug APK (large, debuggable: chrome://inspect reaches its web view)
npm run android:release   # the signed release APK, for 64-bit ARM phones and tablets (Android 8 or later)
```

The APKs land in `src-tauri/gen/android/app/build/outputs/apk/universal/`. A release build is signed with the
key named in `src-tauri/gen/android/keystore.properties` (`storeFile`, `keyAlias`, `password`), which is kept out
of git, or on a build server with `QSOX_ANDROID_KEYSTORE`, `QSOX_ANDROID_KEY_ALIAS` and
`QSOX_ANDROID_KEY_PASSWORD`; without one, the release APK is unsigned. Keep the key and its password backed up:
an update installs over an older copy only if it's signed with the same key.

The release workflow builds the APK with every tag and puts it on the release. It takes the key from two
repository secrets, made once from the key file and its password:

```sh
base64 -i ~/.android/qsoxchange-release.jks | gh secret set ANDROID_KEYSTORE
grep '^password=' src-tauri/gen/android/keystore.properties | cut -d= -f2- | gh secret set ANDROID_KEY_PASSWORD
```

### Releases

Pushing a `v*` tag builds the Windows and Linux installers and the Android APK
([`release.yml`](.github/workflows/release.yml)) and attaches them to a draft release.
`gh workflow run release.yml --ref <tag> -f platforms=android` builds the APK again on its own.
`gh workflow run release.yml --ref <tag> -f platforms=macos` adds the universal macOS build.

The release also carries the update files and `latest.json`, which installed copies read from
the latest published release to update themselves. They're signed with the updater key: its
public half is in `tauri.conf.json`, and the private half goes in the repository secret
`TAURI_SIGNING_PRIVATE_KEY` (without it, the release build fails). Publish a release under its
`v*` tag, marked as the latest, or installed copies won't find it.

macOS builds are signed ad hoc, not notarised, so macOS warns the first time one is opened.

### Platform notes

- **macOS:** Big Sur (11.0) or later. The frontend is built for ES2020 (and Safari 14 for CSS),
  so Big Sur's WebKit can run it.
- **Linux:** the same ES2020 frontend, on WebKitGTK 4.1. The packaged app appears under the
  **Hamradio** menu where there is one (KDE with `extra-xdg-menus`), otherwise under Internet.
- **Windows:** WebView2, Chrome 105 or later.
- **Android:** 8.0 or later, 64-bit ARM phones and tablets.

## Licence

© 2026 VK2YI and contributors. Based on [OpenVKCL](https://github.com/zl2brg/openvkcl),
by Simon Eatough (ZL2BRG).

QSOXchange is free software: you can redistribute it and/or modify it under the terms of the
GNU General Public License as published by the Free Software Foundation, either version 3 of
the License, or (at your option) any later version. It is distributed in the hope that it will
be useful, but WITHOUT ANY WARRANTY; see [LICENSE](LICENSE) for details.

The Windows installer includes Hamlib's `rigctld` and `rotctld`, which are licensed under the
GNU LGPL and GPL; their licence files are installed alongside them.
