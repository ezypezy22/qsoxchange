//! CQ WW, ARRL DX and Sweepstakes: points, multipliers, dupes and exchanges, with a
//! small country file of the places the tests need.
use super::engine::{Evaluation, evaluate};
use super::*;
use crate::dxcc::Cty;
use crate::export::cabrillo;
use crate::model::{LogSetup, Qso, Station};
use chrono::{DateTime, Duration, TimeZone, Utc};

const CTY: &str = "\
K,United States,291,NA,5,8,37.60,91.87,5.0,K W N AA =W1AW;
VE,Canada,1,NA,5,9,44.00,79.00,5.0,VE VA;
KH6,Hawaii,110,OC,31,61,21.12,157.48,10.0,AH6 KH6 NH6 WH6;
KL7,Alaska,6,NA,1,1,64.00,150.00,9.0,KL7 AL7 NL7 WL7;
VK,Australia,150,OC,30,59,-23.70,-132.33,-10.0,AX VI VJ VK;
ZL,New Zealand,170,OC,32,60,-41.00,-174.00,-12.0,ZL ZM;
JA,Japan,339,AS,25,45,36.40,-138.38,-9.0,JA 7J 7K;
DL,Germany,230,EU,14,28,51.00,-10.00,-1.0,DL DA DB DC DD DF DG DH DJ DK DM;
G,England,223,EU,14,27,52.77,1.47,0.0,G M 2E;
ZS,South Africa,462,AF,38,57,-29.00,-24.00,-2.0,ZS;
PY,Brazil,108,SA,11,15,-12.00,53.00,3.0,PY PP PU;
";

fn def(id: &str) -> ContestDef {
    let (defs, errors) = load_all(None);
    assert!(errors.is_empty(), "{errors:?}");
    defs.into_iter().find(|d| d.id == id).unwrap()
}

fn start() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 10, 24, 0, 0, 0).unwrap()
}

fn setup(id: &str, call: &str, sent: &str) -> LogSetup {
    LogSetup {
        contest_id: id.into(),
        start: start(),
        station: Station {
            callsign: call.into(),
            ..Default::default()
        },
        sent_number: sent.into(),
        serial_per_band: false,
        utc_offset_minutes: 0,
        location: String::new(),
        categories: Default::default(),
        bonus_bands: Default::default(),
        soapbox: String::new(),
        generic: Default::default(),
    }
}

fn qso(id: i64, minute: i64, call: &str, band: &str, mode: &str, sent: &str, rcvd: &str) -> Qso {
    Qso {
        id,
        time: start() + Duration::minutes(minute),
        call: call.into(),
        band: band.into(),
        mode: mode.into(),
        freq_khz: None,
        sent_rst: "59".into(),
        sent_nr: id.to_string(),
        sent_locator: String::new(),
        rcvd_rst: "59".into(),
        rcvd_nr: String::new(),
        rcvd_locator: String::new(),
        operator: String::new(),
        sent_exch: sent.into(),
        rcvd_exch: rcvd.into(),
        details: Default::default(),
    }
}

/// A Cabrillo line with its column padding squeezed to single spaces.
fn squeeze(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn run(d: &ContestDef, s: &LogSetup, qsos: &[Qso]) -> Evaluation {
    evaluate(d, s, qsos, &Cty::parse(CTY))
}

#[test]
fn cqww_scores_points_by_country_and_continent() {
    let d = def("cqww-ssb");
    let s = setup("cqww-ssb", "VK3AAA", "30");
    let q = [
        qso(1, 1, "JA1ABC", "20m", "PH", "30", "25"),  // another continent: 3
        qso(2, 2, "VK2XYZ", "20m", "PH", "30", "30"),  // own country: 0
        qso(3, 3, "ZL1ABC", "20m", "PH", "30", "32"),  // same continent: 1
        qso(4, 4, "DL1ABC", "20m", "PH", "30", "14"),  // 3
        qso(5, 5, "DL1ABC", "40m", "PH", "30", "14"),  // another band: not a dupe, 3
        qso(6, 6, "DL1ABC", "20m", "PH", "30", "14"),  // a dupe
    ];
    let e = run(&d, &s, &q);
    let points: Vec<f64> = e.results.iter().map(|r| r.points).collect();
    assert_eq!(points, [3.0, 0.0, 1.0, 3.0, 3.0, 0.0]);
    assert!(e.results[5].dupe && !e.results[4].dupe);
    // 20m: zones 25, 30, 32, 14 and countries Japan, Australia, NZ, Germany = 8.
    // 40m: zone 14 and Germany = 2. Ten band multipliers.
    assert_eq!(e.score.groups[0].mults, 10);
    assert_eq!(e.score.total, (3.0 + 0.0 + 1.0 + 3.0 + 3.0) * 10.0);
    // The own-country contact still counts for its zone and country.
    assert!(e.results[1].new_mult && e.results[1].mult.contains("Zone 30") && e.results[1].mult.contains("Australia"));
    assert!(!e.results[4].mult.is_empty() && e.results[4].new_mult);
}

#[test]
fn cqww_north_america_scores_two_within_the_continent() {
    let d = def("cqww-cw");
    let s = setup("cqww-cw", "W1AW", "5");
    let q = [
        qso(1, 1, "VE3ABC", "20m", "CW", "5", "5"),   // NA, other country: 2
        qso(2, 2, "K1ABC", "20m", "CW", "5", "5"),    // own country: 0
        qso(3, 3, "PY2ABC", "20m", "CW", "5", "11"),  // South America: 3
        qso(4, 4, "G3ABC", "20m", "CW", "5", "14"),   // 3
    ];
    let e = run(&d, &s, &q);
    let points: Vec<f64> = e.results.iter().map(|r| r.points).collect();
    assert_eq!(points, [2.0, 0.0, 3.0, 3.0]);
}

#[test]
fn cqww_checks_the_zone_and_the_mode() {
    let d = def("cqww-ssb");
    let s = setup("cqww-ssb", "VK3AAA", "30");
    let e = run(
        &d,
        &s,
        &[
            qso(1, 1, "JA1ABC", "20m", "PH", "30", ""),
            qso(2, 2, "JA1ABC", "15m", "PH", "30", "41"),
            qso(3, 3, "JA2ABC", "20m", "CW", "30", "25"),  // CW in the SSB contest
            qso(4, 4, "JA3ABC", "30m", "PH", "30", "25"),  // 30 m isn't a CQ WW band
        ],
    );
    assert!(e.results[0].warning.as_deref().unwrap().contains("CQ zone"));
    assert!(e.results[1].warning.as_deref().unwrap().contains("CQ zone"));
    // A contact with a bad zone still scores its points and country, not the zone.
    assert_eq!(e.results[0].points, 3.0);
    assert_eq!(e.results[0].mult, "Japan");
    assert!(e.results[2].invalid.is_some() && e.results[3].invalid.is_some());
}

#[test]
fn cqww_needs_the_country_file_to_score() {
    let d = def("cqww-ssb");
    let s = setup("cqww-ssb", "VK3AAA", "30");
    let e = evaluate(&d, &s, &[qso(1, 1, "JA1ABC", "20m", "PH", "30", "25")], &Cty::default());
    assert!(e.results[0].warning.as_deref().unwrap().contains("ountry file"));
}

#[test]
fn arrl_dx_from_the_united_states() {
    let d = def("arrl-dx-cw");
    let s = setup("arrl-dx-cw", "W1AW", "CT");
    let q = [
        qso(1, 1, "JA1ABC", "20m", "CW", "CT", "100"),
        qso(2, 2, "JA1ABC", "40m", "CW", "CT", "100"),   // another band: counts, and the country again
        qso(3, 3, "DL1ABC", "20m", "CW", "CT", "KW"),
        qso(4, 4, "K1ABC", "20m", "CW", "CT", "MA"),     // W/VE doesn't work W/VE
        qso(5, 5, "KH6ABC", "20m", "CW", "CT", "100"),   // Hawaii is DX
        qso(6, 6, "DL1ABC", "20m", "CW", "CT", ""),      // a dupe
    ];
    let e = run(&d, &s, &q);
    let points: Vec<f64> = e.results.iter().map(|r| r.points).collect();
    assert_eq!(points, [3.0, 3.0, 3.0, 0.0, 3.0, 0.0]);
    assert!(e.results[3].invalid.as_deref().unwrap().contains("DX stations only"));
    assert!(e.results[5].dupe);
    // 20m: Japan, Germany, Hawaii; 40m: Japan.
    assert_eq!(e.score.groups[0].mults, 4);
    assert_eq!(e.score.total, 12.0 * 4.0);
    assert!(e.results[0].warning.is_none());
}

#[test]
fn arrl_dx_from_australia() {
    let d = def("arrl-dx-ssb");
    let s = setup("arrl-dx-ssb", "VK3AAA", "100");
    let q = [
        qso(1, 1, "W1ABC", "20m", "PH", "100", "CT"),
        qso(2, 2, "W2ABC", "20m", "PH", "100", "CT"),   // CT again on 20m: no new multiplier
        qso(3, 3, "W3ABC", "40m", "PH", "100", "ct"),   // CT on 40 m is new
        qso(4, 4, "VE3ABC", "20m", "PH", "100", "ON"),
        qso(5, 5, "W4ABC", "20m", "PH", "100", "MD"),
        qso(6, 6, "W5ABC", "20m", "PH", "100", "DC"),   // DC is not Maryland
        qso(7, 7, "JA1ABC", "20m", "PH", "100", "100"), // DX works W/VE only
        qso(8, 8, "W6ABC", "20m", "PH", "100", "100"),  // a W station sending power
        qso(9, 9, "KL7ABC", "20m", "PH", "100", "100"), // Alaska is DX
    ];
    let e = run(&d, &s, &q);
    assert_eq!(e.results[6].invalid.as_deref(), Some("DX stations work W/VE stations only"));
    assert!(e.results[8].invalid.is_some());
    // CT (20m), CT (40m), ON, MD, DC = 5; the W6 with power has no state.
    assert_eq!(e.score.groups[0].mults, 5);
    assert!(e.results[7].warning.as_deref().unwrap().contains("state or province"));
    assert!(!e.results[1].new_mult && e.results[2].new_mult);
    // Seven contacts count: W1 W2 W3 VE3 W4 W5 W6.
    assert_eq!(e.score.total, 7.0 * 3.0 * 5.0);
}

#[test]
fn sweepstakes_scores_sections_once_for_the_contest() {
    let d = def("arrl-ss-cw");
    let mut s = setup("arrl-ss-cw", "W1AW", "A 72 CT");
    let q = [
        {
            let mut x = qso(1, 1, "K5ZD", "20m", "CW", "A 72 CT", "B 69 EMA");
            x.rcvd_nr = "1".into();
            x
        },
        {
            let mut x = qso(2, 2, "K5ZD", "40m", "CW", "A 72 CT", "B 69 EMA"); // dupe on another band
            x.rcvd_nr = "2".into();
            x
        },
        {
            let mut x = qso(3, 3, "W6AAA", "40m", "CW", "A 72 CT", "U 55 SV"); // a new section
            x.rcvd_nr = "3".into();
            x
        },
        {
            let mut x = qso(4, 4, "W6BBB", "15m", "CW", "A 72 CT", "a 20 sv"); // the same section on another band
            x.rcvd_nr = "4".into();
            x
        },
        {
            let mut x = qso(5, 5, "DL1ABC", "15m", "CW", "A 72 CT", "B 80 DX"); // DX: points, no multiplier
            x.rcvd_nr = "5".into();
            x
        },
        {
            let mut x = qso(6, 6, "W7AAA", "10m", "CW", "A 72 CT", "B 69 XX"); // not a section
            x.rcvd_nr = "6".into();
            x
        },
    ];
    let e = run(&d, &s, &q);
    assert!(e.results[1].dupe);
    let points: Vec<f64> = e.results.iter().map(|r| r.points).collect();
    assert_eq!(points, [2.0, 0.0, 2.0, 2.0, 2.0, 2.0]);
    assert_eq!(e.results[0].mult, "EMA");
    assert!(e.results[3].mult == "SV" && !e.results[3].new_mult);
    assert!(e.results[4].mult.is_empty() && e.results[4].warning.is_none());
    assert!(e.results[5].warning.as_deref().unwrap().contains("XX"));
    // EMA and SV: 2 sections, 5 counted contacts of 2 points.
    assert_eq!(e.score.groups[0].mults, 2);
    assert_eq!(e.score.total, 10.0 * 2.0);
    // QRP doubles it.
    s.categories.insert("CATEGORY-POWER".into(), "QRP".into());
    assert_eq!(run(&d, &s, &q).score.total, 40.0);
}

#[test]
fn sweepstakes_cabrillo_line() {
    let d = def("arrl-ss-ssb");
    let mut x = qso(1, 1, "K5ZD", "20m", "PH", "A 72 CT", "B 69 EMA");
    x.rcvd_nr = "17".into();
    x.sent_nr = "1".into();
    let line = squeeze(&cabrillo::qso_line(&d, "W1AW", &x));
    assert!(line.ends_with("W1AW 1 A W1AW 72 CT K5ZD 17 B K5ZD 69 EMA"), "{line}");
}

#[test]
fn cqww_and_arrl_dx_cabrillo_lines() {
    let cq = qso(1, 1, "JA1ABC", "20m", "PH", "5", "25");
    let line = squeeze(&cabrillo::qso_line(&def("cqww-ssb"), "VK3AAA", &cq));
    assert!(line.ends_with("VK3AAA 59 05 JA1ABC 59 25"), "{line}");
    let dx = qso(1, 1, "W1ABC", "20m", "PH", "100", "ct");
    let line = squeeze(&cabrillo::qso_line(&def("arrl-dx-ssb"), "VK3AAA", &dx));
    assert!(line.ends_with("VK3AAA 59 100 W1ABC 59 CT"), "{line}");
}

/// Compares the engine with a real N1MM export. Run with
/// `QSOX_ADI=file.adi QSOX_CTY=cty.csv QSOX_CALL=VK2YI QSOX_ZONE=30 QSOX_CONTEST=cqww-ssb cargo test n1mm_cqww -- --ignored --nocapture`.
#[test]
#[ignore]
fn n1mm_cqww() {
    let (Ok(adi), Ok(cty)) = (std::env::var("QSOX_ADI"), std::env::var("QSOX_CTY")) else {
        return;
    };
    let text = std::fs::read_to_string(adi).unwrap();
    let call = std::env::var("QSOX_CALL").unwrap();
    let zone = std::env::var("QSOX_ZONE").unwrap_or_default();
    let id = std::env::var("QSOX_CONTEST").unwrap_or("cqww-ssb".into());
    let body = &text[text.to_ascii_uppercase().find("<EOH>").unwrap() + 5..];
    let mut qsos = Vec::new();
    let mut n1mm: Vec<(f64, bool, bool)> = Vec::new();
    for rec in body.split("<EOR>").filter(|r| r.contains('<')) {
        let mut f = std::collections::HashMap::new();
        let mut rest = rec;
        while let Some(i) = rest.find('<') {
            let tag = &rest[i + 1..];
            let Some(j) = tag.find('>') else { break };
            let mut p = tag[..j].split(':');
            let name = p.next().unwrap().to_ascii_uppercase();
            let len: usize = p.next().and_then(|l| l.parse().ok()).unwrap_or(0);
            let val: String = tag[j + 1..].chars().take(len).collect();
            rest = &tag[j + 1 + val.len()..];
            f.insert(name, val);
        }
        let g = |k: &str| f.get(k).cloned().unwrap_or_default();
        let t = chrono::NaiveDateTime::parse_from_str(&format!("{}{}", g("QSO_DATE"), g("TIME_ON")), "%Y%m%d%H%M%S").unwrap();
        let mut q = qso(qsos.len() as i64 + 1, 0, &g("CALL"), &g("BAND").to_lowercase(), if id.ends_with("cw") { "CW" } else { "PH" }, &zone, if id.starts_with("cqww") { g("CQZ") } else { String::new() }.as_str());
        q.rcvd_nr = g("SRX");
        q.time = Utc.from_utc_datetime(&t);
        qsos.push(q);
        n1mm.push((g("APP_N1MM_POINTS").parse().unwrap_or(0.0), g("APP_N1MM_MULT1") == "1", g("APP_N1MM_MULT2") == "1"));
    }
    let d = def(&id);
    let mut s = setup(&id, &call, &zone);
    s.start = qsos[0].time.date_naive().and_hms_opt(0, 0, 0).unwrap().and_utc();
    let e = evaluate(&d, &s, &qsos, &Cty::load(std::path::Path::new(&cty)));
    let mut pts_diff: Vec<String> = Vec::new();
    let mut mult_diff: Vec<String> = Vec::new();
    let (mut n_z, mut n_c, mut n_p, mut my_p) = (0, 0, 0.0, 0.0);
    for (i, (r, n)) in e.results.iter().zip(&n1mm).enumerate() {
        n_p += n.0;
        my_p += r.points;
        n_z += n.1 as u32;
        n_c += n.2 as u32;
        let line = |what: &str| format!("#{} {} {} {what}: mine pts {} mult {:?} new {} | N1MM pts {} zone {} country {} | warn {:?} inv {:?} dupe {}", i + 1, qsos[i].call, qsos[i].band, r.points, r.mult, r.new_mult, n.0, n.1, n.2, r.warning, r.invalid, r.dupe);
        if r.points != n.0 {
            pts_diff.push(line("points"));
        }
        if r.new_mult != (n.1 || n.2) {
            mult_diff.push(line("mult"));
        }
    }
    println!("{} contacts, dupes {}, invalid {}", qsos.len(), e.score.dupes, e.score.invalid);
    println!("points: mine {my_p} N1MM {n_p}; {} contacts differ", pts_diff.len());
    for l in pts_diff.iter().take(20) {
        println!("  {l}");
    }
    println!("N1MM multipliers: zones {n_z} countries {n_c} = {}; mine {}; {} contacts differ", n_z + n_c, e.score.groups[0].mults, mult_diff.len());
    for l in mult_diff.iter().take(20) {
        println!("  {l}");
    }
    println!("score: mine {} N1MM {}", e.score.total, n_p * (n_z + n_c) as f64);
    let mut per_band: std::collections::BTreeMap<String, (u32, u32, u32)> = Default::default();
    for (i, r) in e.results.iter().enumerate() {
        let b = per_band.entry(qsos[i].band.clone()).or_default();
        b.0 += r.new_mult as u32;
        b.1 += n1mm[i].1 as u32;
        b.2 += n1mm[i].2 as u32;
    }
    println!("per band (my new mults, N1MM flag1, flag2): {per_band:?}");
    if let Ok(list) = std::env::var("QSOX_SHOW") {
        let cty = Cty::load(std::path::Path::new(&cty));
        for (i, q) in qsos.iter().enumerate().take(list.parse().unwrap_or(0)) {
            if q.band == "20m" {
                let c = cty.lookup(&q.call).map(|c| c.country).unwrap_or_default();
                println!("  .{} {} -> {} | N1MM zone {} country {} | mine {:?} new {}", i + 1, q.call, c, n1mm[i].1, n1mm[i].2, e.results[i].mult, e.results[i].new_mult);
            }
        }
    }
}

#[test]
fn oceania_dx_points_zones_and_who_can_work_whom() {
    let d = def("oceania-dx-ssb");
    let s = setup("oceania-dx-ssb", "VK3AAA", "");
    let q = [
        qso(1, 1, "VK2XYZ", "40m", "PH", "", ""),  // own country: 0 points, but its zone counts
        qso(2, 2, "ZL1ABC", "40m", "PH", "", ""),  // another Oceania country: 1
        qso(3, 3, "DL1ABC", "40m", "PH", "", ""),  // outside Oceania: 3, zone 14
        qso(4, 4, "G3ABC", "40m", "PH", "", ""),   // zone 14 again on 40m: no new multiplier
        qso(5, 5, "G3ABC", "20m", "PH", "", ""),   // zone 14 on another band counts
    ];
    let e = run(&d, &s, &q);
    let points: Vec<f64> = e.results.iter().map(|r| r.points).collect();
    assert_eq!(points, [0.0, 1.0, 3.0, 3.0, 3.0]);
    // 40m: zones 30, 32, 14; 20m: zone 14.
    assert_eq!(e.score.groups[0].mults, 4);
    // Outside Oceania, only Oceania can be worked.
    let outside = setup("oceania-dx-ssb", "DL9AAA", "");
    let e = run(&d, &outside, &[qso(1, 1, "G3ABC", "20m", "PH", "", ""), qso(2, 2, "ZL1ABC", "20m", "PH", "", "")]);
    assert!(e.results[0].invalid.as_deref().unwrap().contains("Oceania"));
    assert_eq!(e.results[1].points, 3.0);
}

/// The ADIF import as the "Import log file" button does it: contest and start from the
/// file, then the contacts into a log of that contest.
fn import_adif(bytes: &[u8], call: &str) -> (ContestDef, LogSetup, Vec<Qso>, crate::import::ImportSummary) {
    let (defs, _) = load_all(None);
    let records = crate::import::parse(bytes);
    let d = crate::import::find_contest(&defs, bytes, &records).expect("contest").clone();
    let mut s = setup(&d.id, call, "30");
    s.start = crate::import::start_of(&d, &records).unwrap();
    let (qsos, summary) = crate::import::select(&records, &d, &s, &[], None, None);
    (d, s, qsos, summary)
}

#[test]
fn imports_an_n1mm_cqww_log() {
    let adi = "ADIF Export from N1MMLogger.net\nContest Name: CQWWSSB - 2025-10-25\n<EOH>\n\
 <CALL:5>KW7MM <QSO_DATE:8>20251025 <TIME_ON:6>013301 <BAND:3>10M <STATION_CALLSIGN:5>VK2YI <FREQ:8>28.53980 <CONTEST_ID:9>CQ-WW-SSB <MODE:3>SSB <RST_RCVD:2>59 <RST_SENT:2>59 <CQZ:1>3 <STX:1>1 <EOR>\n\
 <CALL:6>DL1ABC <QSO_DATE:8>20251025 <TIME_ON:6>013350 <BAND:3>20M <STATION_CALLSIGN:5>VK2YI <MODE:3>SSB <RST_RCVD:2>59 <RST_SENT:2>59 <CQZ:2>15 <STX:1>2 <CONTEST_ID:9>CQ-WW-SSB <EOR>\n";
    let (d, s, qsos, summary) = import_adif(adi.as_bytes(), "VK2YI");
    assert_eq!(d.id, "cqww-ssb");
    assert_eq!(s.start, Utc.with_ymd_and_hms(2025, 10, 25, 0, 0, 0).unwrap());
    assert_eq!((summary.imported, summary.not_in_contest, summary.unreadable), (2, 0, 0));
    assert_eq!(qsos[0].rcvd_exch, "3");
    assert_eq!(qsos[1].rcvd_exch, "15");
    let e = run(&d, &s, &qsos);
    assert_eq!(e.score.groups[0].points, 6.0);
}

#[test]
fn finds_contests_by_name_or_id() {
    let (defs, _) = load_all(None);
    let find = |text: &str| {
        let records = crate::import::parse(text.as_bytes());
        crate::import::find_contest(&defs, text.as_bytes(), &records).map(|d| d.id.clone())
    };
    assert_eq!(find("<EOH> <CALL:3>K1A <CONTEST_ID:14>Oceania-DX-SSB <EOR>").as_deref(), Some("oceania-dx-ssb"));
    assert_eq!(find("Contest Name: ARRL-SS-CW - 2025-11-01\n<EOH> <CALL:3>K1A <EOR>").as_deref(), Some("arrl-ss-cw"));
    assert_eq!(find("<EOH> <CALL:3>K1A <CONTEST_ID:7>NO-SUCH <EOR>"), None);
    assert_eq!(find("<EOH> <CALL:3>K1A <EOR>"), None);
}

/// Imports real N1MM exports end to end. Run with
/// `QSOX_ADI=file.adi QSOX_CALL=VK2YI QSOX_ZONE=30 cargo test imports_real -- --ignored --nocapture`.
#[test]
#[ignore]
fn imports_real_n1mm_logs() {
    let (Ok(adi), Ok(cty)) = (std::env::var("QSOX_ADI"), std::env::var("QSOX_CTY")) else { return };
    let (d, mut s, qsos, summary) = import_adif(&std::fs::read(adi).unwrap(), "VK2YI");
    s.sent_number = std::env::var("QSOX_ZONE").unwrap_or_default();
    let e = evaluate(&d, &s, &qsos, &Cty::load(std::path::Path::new(&cty)));
    println!("{}: {summary:?} start {} -> score {} ({} contacts, {} dupes)", d.name, s.start, e.score.total, e.score.qsos, e.score.dupes);
}

#[test]
fn cqwpx_points_double_on_the_low_bands_and_prefixes_count_once() {
    let d = def("cqwpx-ssb");
    let s = setup("cqwpx-ssb", "VK3AAA", "");
    let q = [
        qso(1, 1, "JA1ABC", "20m", "PH", "", ""),  // another continent, high band: 3
        qso(2, 2, "JA1ABC", "40m", "PH", "", ""),  // low band: 6, and the prefix isn't new
        qso(3, 3, "ZL1ABC", "20m", "PH", "", ""),  // own continent: 1
        qso(4, 4, "ZL1ABC", "40m", "PH", "", ""),  // 2
        qso(5, 5, "VK2XYZ", "20m", "PH", "", ""),  // own country: 1 on any band
        qso(6, 6, "VK2XYZ", "40m", "PH", "", ""),  // 1
    ];
    let e = run(&d, &s, &q);
    let points: Vec<f64> = e.results.iter().map(|r| r.points).collect();
    assert_eq!(points, [3.0, 6.0, 1.0, 2.0, 1.0, 1.0]);
    // Prefixes JA1, ZL1 and VK2, each once for the contest.
    assert_eq!(e.score.groups[0].mults, 3);
    assert!(e.results[0].new_mult && !e.results[1].new_mult);
    assert_eq!(e.score.total, 14.0 * 3.0);
    // In North America, another country on the continent is 2, and 4 on the low bands.
    let na = setup("cqwpx-ssb", "W1AW", "");
    let e = run(&d, &na, &[qso(1, 1, "VE3ABC", "20m", "PH", "", ""), qso(2, 2, "VE3ABC", "40m", "PH", "", ""), qso(3, 3, "K1ABC", "20m", "PH", "", "")]);
    let points: Vec<f64> = e.results.iter().map(|r| r.points).collect();
    assert_eq!(points, [2.0, 4.0, 1.0]);
}

/// Timing of scoring a big log, as happens when a contact is logged or while typing a
/// call. Run with `QSOX_CTY=cty.csv cargo test --release timing -- --ignored --nocapture`.
#[test]
#[ignore]
fn timing_of_scoring() {
    let Ok(cty) = std::env::var("QSOX_CTY") else { return };
    let cty = Cty::load(std::path::Path::new(&cty));
    let calls = ["JA1ABC", "DL1ABC", "W1AW", "VK2XYZ", "ZL1ABC", "G3ABC", "PY2ABC", "ZS6XYZ", "VE3ABC", "K5ZD", "OK1ABC", "UA3ABC"];
    for (id, n) in [("cqww-ssb", 2_000), ("cqwpx-ssb", 20_000), ("oceania-dx-ssb", 20_000)] {
        let d = def(id);
        let s = setup(id, "VK3AAA", "30");
        let qsos: Vec<Qso> = (0..n)
            .map(|i| qso(i as i64 + 1, i as i64 / 10, &format!("{}{}", &calls[i % calls.len()][..calls[i % calls.len()].len() - 1], char::from(b'A' + (i / calls.len() % 26) as u8)), ["20m", "40m", "15m", "10m"][i % 4], "PH", "30", "14"))
            .collect();
        let t = std::time::Instant::now();
        let e = evaluate(&d, &s, &qsos, &cty);
        let full = t.elapsed();
        let t = std::time::Instant::now();
        let mut draft = qsos[0].clone();
        draft.id = -1;
        draft.call = "JA9ZZZ".into();
        let _ = super::engine::check(&d, &s, &qsos, &draft, &cty);
        println!("{id}: {n} contacts: score {:.0}; evaluate {:?}; check (per keystroke) {:?}", e.score.total, full, t.elapsed());
    }
}

/// Writes the contacts of real ADIF exports into an N1MM-style database, reads that back as an
/// N1MM+ import does, and checks it scores the same. Run with
/// `QSOX_ADI=file.adi QSOX_CTY=cty.csv QSOX_CALL=VK2YI QSOX_ZONE=30 cargo test s3db -- --ignored --nocapture`.
#[test]
#[ignore]
fn n1mm_database_scores_like_the_adif() {
    let (Ok(adi), Ok(cty)) = (std::env::var("QSOX_ADI"), std::env::var("QSOX_CTY")) else { return };
    let bytes = std::fs::read(adi).unwrap();
    let records = crate::import::parse(&bytes);
    let dir = std::env::temp_dir().join(format!("qsoxchange-s3db-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("log.s3db");
    let c = rusqlite::Connection::open(&path).unwrap();
    c.execute_batch(
        "CREATE TABLE DXLOG (TS DATETIME, Call TEXT, Freq DOUBLE, Mode TEXT, SNT TEXT, RCV TEXT, NR INTEGER, Sect TEXT, Prec TEXT, CK INTEGER, ZN INTEGER, SentNr INTEGER, Band FLOAT, Exchange1 TEXT, Operator TEXT, Name TEXT, QTH TEXT, Comment TEXT, GridSquare TEXT, ContestNR INTEGER);
         CREATE TABLE ContestInstance (ContestID INTEGER PRIMARY KEY, ContestName TEXT, StartDate DATETIME, ContestNR INT);
         CREATE TABLE Station (Call TEXT PRIMARY KEY, CQZone SMALLINT);",
    )
    .unwrap();
    let call = std::env::var("QSOX_CALL").unwrap();
    let name = records[0]["CONTEST_ID"].clone();
    c.execute("INSERT INTO Station VALUES (?1, 30)", [&call]).unwrap();
    c.execute("INSERT INTO ContestInstance (ContestName, StartDate, ContestNR) VALUES (?1, '2025-01-01 00:00:00', 1)", [&name]).unwrap();
    for r in &records {
        let g = |k: &str| r.get(k).cloned().unwrap_or_default();
        let ts = format!("{}-{}-{} {}:{}:{}", &g("QSO_DATE")[..4], &g("QSO_DATE")[4..6], &g("QSO_DATE")[6..], &g("TIME_ON")[..2], &g("TIME_ON")[2..4], &g("TIME_ON")[4..6]);
        let freq: f64 = g("FREQ").parse::<f64>().unwrap() * 100_000.0;
        c.execute(
            "INSERT INTO DXLOG (TS, Call, Freq, Mode, SNT, RCV, NR, ZN, SentNr, ContestNR) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,1)",
            rusqlite::params![ts, g("CALL"), freq, "USB", g("RST_SENT"), g("RST_RCVD"), g("SRX").parse::<i64>().unwrap_or(0), g("CQZ").parse::<i64>().unwrap_or(0), g("STX").parse::<i64>().unwrap_or(0)],
        )
        .unwrap();
    }
    drop(c);
    let read = crate::n1mm::read(&path, &dir).unwrap();
    let (defs, _) = load_all(None);
    let from_db = &read[0];
    let def = crate::import::find_contest(&defs, b"", &from_db.records).unwrap().clone();
    let mut s = setup(&def.id, &call, &std::env::var("QSOX_ZONE").unwrap_or_default());
    s.start = crate::import::start_of(&def, &from_db.records).unwrap();
    let cty = Cty::load(std::path::Path::new(&cty));
    let (a, _) = crate::import::select(&from_db.records, &def, &s, &[], None, None);
    let (b, _) = crate::import::select(&records, &def, &s, &[], None, None);
    let (ea, eb) = (evaluate(&def, &s, &a, &cty), evaluate(&def, &s, &b, &cty));
    println!("{}: database {} contacts score {}; adif {} contacts score {}", def.name, a.len(), ea.score.total, b.len(), eb.score.total);
    assert_eq!(ea.score.total, eb.score.total);
    assert_eq!(a.len(), b.len());
    std::fs::remove_dir_all(&dir).ok();
}
