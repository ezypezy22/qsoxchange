//! Timings, run by hand: how long start-up's loading and a big general log's work take.
//! `cargo test --lib perf -- --ignored --nocapture`. Nothing is asserted; they print.

use crate::commands::{AppState, check_qso_inner, log_qso_inner, start_log};
use crate::db::Database;
use crate::model::{LogSetup, Qso, QsoInput, Station};
use chrono::{Duration, TimeZone, Utc};
use std::path::PathBuf;
use std::time::Instant;

/// QSOXchange's own settings folder on this computer, if it has one.
fn real_config() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var("APPDATA").ok()?).join("com.qsoxchange.app");
    dir.join("cty.csv").is_file().then_some(dir)
}

fn time<T>(what: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let out = f();
    println!("{:>8.1} ms  {what}", t.elapsed().as_secs_f64() * 1000.0);
    out
}

#[test]
#[ignore]
fn perf_startup_loading() {
    let Some(dir) = real_config() else {
        println!("no settings folder with cty.csv: skipped");
        return;
    };
    time("contests (with code lists)", || crate::contest::load_with_lists(Some(&dir.join("contests")), Some(&dir)));
    time("country file", || crate::dxcc::Cty::load(&dir.join("cty.csv")));
    time("MASTER.SCP", || crate::scp::Scp::load(&dir.join("MASTER.SCP")));
    time("settings", || crate::settings::Settings::load(&dir.join("settings.json")));
    time("the whole AppState", || AppState::new(&dir, &std::env::temp_dir()));
}

#[test]
#[ignore]
fn perf_big_general_log() {
    let Some(real) = real_config() else {
        println!("no settings folder with cty.csv: skipped");
        return;
    };
    // A scratch settings folder with the real country file, and a scratch database.
    let base = std::env::temp_dir().join(format!("qsox-perf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let config = base.join("config");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::copy(real.join("cty.csv"), config.join("cty.csv")).unwrap();
    let state = AppState::new(&config, &base);
    let calls: Vec<String> = std::fs::read_to_string(real.join("MASTER.SCP"))
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| l.trim().to_string())
        .take(20_000)
        .collect();
    assert!(!calls.is_empty(), "MASTER.SCP is needed for callsigns");

    let n: usize = std::env::var("QSOX_PERF_QSOS").ok().and_then(|v| v.parse().ok()).unwrap_or(50_000);
    let setup = LogSetup {
        contest_id: "general".into(),
        start: Utc.with_ymd_and_hms(2015, 1, 1, 0, 0, 0).unwrap(),
        station: Station { callsign: "VK2YI".into(), locator: "QF56od".into(), ..Default::default() },
        sent_number: String::new(),
        serial_per_band: false,
        utc_offset_minutes: 600,
        location: String::new(),
        categories: Default::default(),
        bonus_bands: Default::default(),
        soapbox: String::new(),
        generic: Default::default(),
    };
    let bands = ["160m", "80m", "40m", "30m", "20m", "17m", "15m", "12m", "10m", "6m"];
    let modes = ["SSB", "CW", "FT8"];
    let qsos: Vec<(Qso, bool)> = (0..n)
        .map(|i| {
            let q = Qso {
                id: 0,
                time: setup.start + Duration::minutes(i as i64 * 97),
                call: calls[(i * 7919) % calls.len()].clone(),
                band: bands[i % bands.len()].into(),
                mode: modes[i % modes.len()].into(),
                freq_khz: None,
                sent_rst: "59".into(),
                sent_nr: String::new(),
                sent_locator: String::new(),
                rcvd_rst: "59".into(),
                rcvd_nr: String::new(),
                rcvd_locator: String::new(),
                operator: String::new(),
                sent_exch: String::new(),
                rcvd_exch: String::new(),
                details: Default::default(),
            };
            (q, false)
        })
        .collect();
    let db_path = base.join("perf.qsodb");
    let mut db = Database::create(&db_path).unwrap();
    let id = time(&format!("writing {n} contacts"), || db.import("Perf", &setup, &qsos).unwrap());
    let db = Database::open(&db_path).unwrap();

    time("reading the contacts from the database", || db.open_log(id).unwrap().0.qsos().unwrap());
    let view = time("opening the log (read, countries, rows)", || start_log(&state, &db, id).unwrap());
    time("opening it again (countries now stored)", || start_log(&state, &db, id).unwrap());
    let json = time("the rows as JSON (what's sent to the window)", || serde_json::to_string(&view).unwrap());
    println!("            {:.1} MB of JSON", json.len() as f64 / 1e6);

    let input = |call: &str| QsoInput {
        time: None,
        call: call.into(),
        band: "20m".into(),
        mode: "SSB".into(),
        freq_khz: Some(14_200.0),
        sent_rst: "59".into(),
        rcvd_rst: "59".into(),
        rcvd_nr: String::new(),
        sent_exch: String::new(),
        rcvd_exch: String::new(),
        rcvd_locator: String::new(),
        name: String::new(),
        qth: String::new(),
        comment: String::new(),
    };
    let worked = calls[7919 % calls.len()].clone();
    for partial in [&worked[..2], &worked[..worked.len() - 1], worked.as_str()] {
        time(&format!("checking a call as it's typed: {partial}"), || check_qso_inner(&state, input(partial)).unwrap());
    }
    let logged = time("logging a contact", || log_qso_inner(&state, None, input("VK9XX"), None, true).unwrap());
    let json = serde_json::to_string(&logged).unwrap();
    println!("            {:.1} kB sent back for it", json.len() as f64 / 1e3);
    time("logging another", || log_qso_inner(&state, None, input("VK9XY"), None, true).unwrap());
    // QSOX_PERF_KEEP: keep the database there, to open in the app.
    if let Ok(keep) = std::env::var("QSOX_PERF_KEEP") {
        drop(db);
        drop(state);
        std::fs::copy(&db_path, &keep).unwrap();
        println!("            kept as {keep}");
    }
    std::fs::remove_dir_all(&base).ok();
}
