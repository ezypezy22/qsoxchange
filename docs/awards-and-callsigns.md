# Awards, and operators with more than one callsign

A plan for an awards section like DXKeeper's Check Progress, and for logging under more than one of your own callsigns.
Phase 1 of the awards is built, with WAS, IOTA and the DX Marathon from phase 2; the rest is still a plan.

## Awards

### Phase 1: from what the log already holds (built)

**Awards** in the title bar (general logs) opens one window with a card per award: a bar to the next level, confirmed and worked
counts, and for the award chosen, its progress by mode and band, and a claim list.

| Award | Sponsor | Counts | From |
| --- | --- | --- | --- |
| DXCC | ARRL | current DXCC entities; 100, then 150, 200, 250, 275, 300 and up by 5, Honor Roll, #1 Honor Roll | the contact's DXCC number |
| CQ WAZ | CQ | the 40 CQ zones | the contact's own `CQZ` if it has one, otherwise its call's prefix in the country file (VK6 is zone 29) |
| Worked All Continents | IARU | NA, SA, EU, AF, AS, OC | the country file |
| CQ WPX | CQ | prefixes; 400 mixed, 300 for each mode, then by 50 to 1000 and 100 after | the call, as the WPX contest works it out |
| Worked All States | ARRL | the 50 states; Alaska and Hawaii by their DXCC entity, Washington DC for Maryland | the contact's `STATE` |
| IOTA | IOTA | island groups; 100, then by 100 to 700, and 750 (to check); QSL cards to start with | the contact's `IOTA` |
| DX Marathon | CQ | DXCC entities and CQ zones *worked* in a calendar year, no confirmation needed (Marathon's extra countries beyond DXCC aren't counted yet) | the DXCC number and zone |
| VUCC | ARRL | 4-character grid squares, on each band from 6 m to 10 GHz | the received locator |
| Grid squares | (a report) | grid squares on HF, 6 m, 2 m and 70 cm, with no levels | the received locator |

- **Confirmations** each award accepts are ticked to start with (LoTW and cards for these), and can be changed per award: LoTW,
  QSL card, eQSL, QRZ.com.
- **Progress**: every unit (or, for prefixes and grids, every one worked) by band, W for worked and ✓ for confirmed. Filter by
  mode class (Mixed, Phone, CW, Data), one mode (FT8), band, and what's not confirmed or not worked.
- **Claim list**: each confirmed unit with the first contact that confirms it (on a band, for a per-band award), and how. **Copy as
  CSV** for a spreadsheet or an application.
- **More DXCC…** opens the DXCC window, which keeps the Challenge, 5-Band DXCC and countries over time.

The awards are worked out in the window from the log's rows (`src/lib/awards.ts`, tested in `tests/awards.test.ts`), as the DXCC
window already was. The backend change was zones: rows used to take the zones of the contact's country as a whole, so every VK
contact was zone 30. Now they take the call's own entry in the country file, and a `CQZ` or `ITUZ` the contact carries (from an
import) over that.

The levels are from each sponsor's published rules as we understand them. **Check them against the current rules** before anyone
relies on them for an application.

A contact's state and IOTA reference are kept with its other ADIF fields (`STATE`, `IOTA`): they come in from imports, a
contact logged with QRZ.com lookups on keeps QRZ.com's state, and the edit window has boxes for both (**Look up on QRZ** fills a
blank state). An edit only changes them if their boxes were changed.

### Phase 2: awards that need more about each contact

USA-CA (US counties), WAJA and JCC (Japan), RDA (Russian districts), WAB, SOTA and POTA, and the WIA's awards. (WAS and IOTA,
first planned here, are built.)

These need the other station's state, county, IOTA reference, SOTA or POTA reference and so on, stored with each contact:

- **Imports** already keep them (`STATE`, `CNTY`, `IOTA`, `SOTA_REF`, `POTA_REF`, …) among a contact's other ADIF fields; the rows
  would need to carry them to the window.
- **QRZ.com lookups** would fill them in when a contact is logged, as the state already is. QRZ.com's XML gives the county, IOTA
  and zones too; we read only the name, city, state and grid today.
- **The edit window** would need boxes for them.

Before writing the WIA awards, take their rules from the WIA itself.

### Phase 3: applying, and needs while operating

- **Realtime**: "needed for WAZ zone 18" on the entry line's check line and on spots, and an awards filter for the DX cluster, as
  DXCC already has.
- **LoTW award credits**: what ARRL has already granted (LoTW's `APP_LoTW_CREDIT_GRANTED`), so the claim list leaves those out.
- **Award files**: define awards in TOML files, as contests are, so a club's award can be added without a release. Phase 1 keeps
  them in `awards.ts` as data, which can move to files once the shape has settled.

## More than one callsign

Some operators log under two callsigns: a contest call as well as their own, a call in another country, or an old call and a new one.

### What we have today

- Each log has one station callsign (`LogSetup.station.callsign`), and ADIF export stamps every contact with it. An imported
  `STATION_CALLSIGN` is kept with the contact but not used.
- The online logbooks are set up once: one QRZ Logbook API key, one Club Log token, one LoTW Station Location. Each of those belongs
  to a single callsign.

So today, two calls means two logs, and the second call's uploads need the settings changed by hand.

### Station profiles (proposed)

A **station profile** for each of your callsigns, as DXKeeper's "my QTHs" and Log4OM's station profiles do:

- the callsign, grid, DXCC entity, and where awards need it, state and county;
- that call's **LoTW Station Location**, **Club Log token** and **QRZ Logbook key**.

Each contact records the profile it was made under. The title bar shows the active profile and switches it; the entry line shows
which call you're on. Uploads go to the account for each contact's call.

**Moving to it**: existing contacts get their log's callsign as their profile; an import with `STATION_CALLSIGN` uses it (making a
profile for a call it hasn't seen); the profile's grid becomes the contact's `MY_GRIDSQUARE` where it hasn't one.

### Awards across callsigns

Most awards let you count contacts from any of your calls, as long as they were all made from the same DXCC entity; some also limit
how far apart your locations can be (VUCC, within a 200 km circle; WAS, near one place). So each award would offer **all my calls in
this country** or **one call**, from the profiles' entities and grids. Check each award's rules on this.

### Questions to settle

- Are the calls in one country (a contest call) or two (a VK and a ZL call)? One country is a profile switch; two need awards kept
  apart by entity.
- One log per call, or one log for all of them with profiles? Profiles are recommended: a log per call makes every award and upload
  combine logs.
