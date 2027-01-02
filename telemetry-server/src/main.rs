//! QSOXchange's anonymous check-in: how many copies are in use, and on what.
//!
//! Each copy of QSOXchange that hasn't turned it off (Settings) sends one check-in a day, when it starts: a random ID
//! it made for itself (not its callsign, name or anything in its logs), its version, the operating system and its
//! version, the processor, where it came from (GitHub, the Microsoft Store, Android) and the system's language. That
//! day's row for that ID is kept, and nothing else: no address (the asker's is used for the rate limit, in memory,
//! and forgotten), no callsign, no logs. Rows older than 400 days are deleted.
//!
//! The stats page (`<path>/stats?key=<key>`) shows the copies active today, this week and this month, new ones, and
//! each month's by system, source, version and language.
//!
//! Settings (environment):
//! - `QSOX_TELEMETRY_ADDR`: address and port to listen on (default 0.0.0.0:8082).
//! - `QSOX_TELEMETRY_DB`: the database file (default telemetry.db; /data/telemetry.db in the Docker image).
//! - `QSOX_TELEMETRY_PATH`: the path check-ins are sent to (default `/checkin`): a hard-to-guess one keeps casual
//!   probing away.
//! - `QSOX_TELEMETRY_STATS_KEY`: the key the stats page asks for. None: no stats page.
//! - `QSOX_TELEMETRY_PER_HOUR`: check-ins from one address in an hour (default 30: a club's copies share one). An
//!   IPv6 address counts by its /64, which one household or server has.
//! - `QSOX_TELEMETRY_PER_MINUTE`: check-ins from everyone together in a minute (default 600), so many addresses at
//!   once can't keep it busy.
//! - `QSOX_TELEMETRY_NEW_PER_DAY`: copies not seen before, taken in a day (default 2000), so made-up IDs can't fill
//!   the database or the numbers.
//! - `QSOX_TELEMETRY_TRUST_PROXY`: take the asker's address from the proxy's `X-Forwarded-For` (default 1).

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::extract::{ConnectInfo, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse};
use axum::routing::{get, post};
use rusqlite::{Connection, params};
use serde::Deserialize;
use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Rows are kept this many days.
const KEEP_DAYS: i64 = 400;

/// One copy's check-in, as QSOXchange sends it.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct CheckIn {
    /// A random ID the copy made for itself: 32 hex digits.
    pub id: String,
    pub version: String,
    /// windows, macos, linux, android.
    pub os: String,
    /// "Windows 11 (10.0.26100)", "macOS 15.2", "Ubuntu 24.04"...
    #[serde(default)]
    pub os_version: String,
    #[serde(default)]
    pub arch: String,
    /// github, store, android or dev.
    pub source: String,
    /// The system's language, "en-AU".
    #[serde(default)]
    pub lang: String,
}

/// Printable, short, and nothing that isn't a letter, a digit or ordinary punctuation.
fn tidy(s: &str, max: usize) -> Option<String> {
    let s = s.trim();
    (s.len() <= max && s.chars().all(|c| c.is_ascii_alphanumeric() || " .,-_()/+:".contains(c))).then(|| s.to_string())
}

impl CheckIn {
    /// The check-in as it's kept, or why it isn't.
    pub fn checked(&self) -> Result<CheckIn, &'static str> {
        let id = self.id.trim().to_ascii_lowercase();
        if id.len() != 32 || !id.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err("id");
        }
        let version = tidy(&self.version, 24).filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_digit() || c == '.')).ok_or("version")?;
        let os = self.os.trim().to_ascii_lowercase();
        if !["windows", "macos", "linux", "android", "ios"].contains(&os.as_str()) {
            return Err("os");
        }
        let source = self.source.trim().to_ascii_lowercase();
        if !["github", "store", "android", "dev"].contains(&source.as_str()) {
            return Err("source");
        }
        let lang = tidy(&self.lang, 16).filter(|l| l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).ok_or("lang")?;
        Ok(CheckIn {
            id,
            version,
            os,
            os_version: tidy(&self.os_version, 80).ok_or("os_version")?,
            arch: tidy(&self.arch, 16).ok_or("arch")?,
            source,
            lang,
        })
    }
}

pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    db.execute_batch(
        "PRAGMA journal_mode = WAL;
         CREATE TABLE IF NOT EXISTS checkin (
             day TEXT NOT NULL,
             id TEXT NOT NULL,
             version TEXT NOT NULL,
             os TEXT NOT NULL,
             os_version TEXT NOT NULL,
             arch TEXT NOT NULL,
             source TEXT NOT NULL,
             lang TEXT NOT NULL,
             PRIMARY KEY (day, id)
         );
         CREATE INDEX IF NOT EXISTS checkin_id ON checkin(id);",
    )?;
    Ok(db)
}

/// Copies first seen on `day`.
pub fn new_today(db: &Connection, day: &str) -> rusqlite::Result<i64> {
    db.query_row(
        "SELECT COUNT(*) FROM checkin c WHERE c.day = ?1 AND NOT EXISTS (SELECT 1 FROM checkin o WHERE o.id = c.id AND o.day < ?1)",
        params![day],
        |r| r.get(0),
    )
}

/// Whether `id` has checked in before `day`, or already on it.
pub fn known(db: &Connection, id: &str) -> rusqlite::Result<bool> {
    db.query_row("SELECT EXISTS (SELECT 1 FROM checkin WHERE id = ?1)", params![id], |r| r.get(0))
}

/// Keep `c` as `day`'s check-in for its ID (a second one that day replaces the first), and forget old days.
pub fn record(db: &Connection, day: &str, c: &CheckIn) -> rusqlite::Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO checkin (day, id, version, os, os_version, arch, source, lang) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![day, c.id, c.version, c.os, c.os_version, c.arch, c.source, c.lang],
    )?;
    db.execute("DELETE FROM checkin WHERE day < date(?1, ?2)", params![day, format!("-{KEEP_DAYS} days")])?;
    Ok(())
}

/// What the stats page shows.
#[derive(Debug, Default, PartialEq)]
pub struct Stats {
    pub today: i64,
    pub week: i64,
    pub month: i64,
    pub new_week: i64,
    pub new_month: i64,
    /// Over the last 30 days, each copy by what it last said: (value, copies), most first.
    pub by_os: Vec<(String, i64)>,
    pub by_system: Vec<(String, i64)>,
    pub by_source: Vec<(String, i64)>,
    pub by_version: Vec<(String, i64)>,
    pub by_lang: Vec<(String, i64)>,
    /// Copies each day for the last 30 days, oldest first.
    pub daily: Vec<(String, i64)>,
}

pub fn stats(db: &Connection, today: &str) -> rusqlite::Result<Stats> {
    let since = |days: i64| format!("-{days} days");
    let count = |days: i64| -> rusqlite::Result<i64> {
        db.query_row("SELECT COUNT(DISTINCT id) FROM checkin WHERE day > date(?1, ?2)", params![today, since(days)], |r| r.get(0))
    };
    let new_in = |days: i64| -> rusqlite::Result<i64> {
        db.query_row(
            "SELECT COUNT(*) FROM (SELECT id, MIN(day) AS first FROM checkin GROUP BY id) WHERE first > date(?1, ?2)",
            params![today, since(days)],
            |r| r.get(0),
        )
    };
    let by = |col: &str| -> rusqlite::Result<Vec<(String, i64)>> {
        let sql = format!(
            "SELECT c.{col}, COUNT(*) FROM checkin c
             JOIN (SELECT id, MAX(day) AS d FROM checkin WHERE day > date(?1, '-30 days') GROUP BY id) m ON c.id = m.id AND c.day = m.d
             GROUP BY c.{col} ORDER BY 2 DESC, 1"
        );
        let mut st = db.prepare(&sql)?;
        st.query_map(params![today], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    };
    let mut st = db.prepare("SELECT day, COUNT(*) FROM checkin WHERE day > date(?1, '-30 days') GROUP BY day ORDER BY day")?;
    let daily = st.query_map(params![today], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
    Ok(Stats {
        today: db.query_row("SELECT COUNT(*) FROM checkin WHERE day = ?1", params![today], |r| r.get(0))?,
        week: count(7)?,
        month: count(30)?,
        new_week: new_in(7)?,
        new_month: new_in(30)?,
        by_os: by("os")?,
        by_system: by("os_version")?,
        by_source: by("source")?,
        by_version: by("version")?,
        by_lang: by("lang")?,
        daily,
    })
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// The stats as a page: plain, readable on a phone.
pub fn page(s: &Stats) -> String {
    let table = |title: &str, rows: &[(String, i64)]| {
        let total: i64 = rows.iter().map(|r| r.1).sum::<i64>().max(1);
        let body: String = rows
            .iter()
            .map(|(v, n)| {
                let pct = n * 100 / total;
                format!("<tr><td>{}</td><td class=n>{n}</td><td><span class=bar style=\"width:{pct}%\"></span></td></tr>", esc(if v.is_empty() { "(not said)" } else { v }))
            })
            .collect();
        format!("<h2>{title}</h2><table>{body}</table>")
    };
    let peak = s.daily.iter().map(|d| d.1).max().unwrap_or(1).max(1);
    let daily: String = s
        .daily
        .iter()
        .map(|(d, n)| format!("<tr><td>{}</td><td class=n>{n}</td><td><span class=bar style=\"width:{}%\"></span></td></tr>", esc(d), n * 100 / peak))
        .collect();
    format!(
        "<!doctype html><meta charset=utf-8><meta name=viewport content=\"width=device-width,initial-scale=1\"><title>QSOXchange in use</title>\
         <style>body{{font:15px system-ui,sans-serif;margin:16px auto;max-width:720px;padding:0 16px;color:#222}}\
         .big{{display:flex;gap:12px;flex-wrap:wrap}}.big div{{border:1px solid #ccc;border-radius:8px;padding:10px 14px}}\
         .big b{{font-size:1.6rem;display:block}}table{{border-collapse:collapse;width:100%}}td{{padding:3px 6px;border-bottom:1px solid #eee}}\
         td.n{{text-align:right;width:4em}}.bar{{display:inline-block;height:10px;background:#c97a1f;border-radius:3px}}\
         h2{{font-size:1rem;margin-top:22px}}@media(prefers-color-scheme:dark){{body{{background:#16181c;color:#ddd}}td{{border-color:#2a2d33}}.big div{{border-color:#444}}}}</style>\
         <h1>QSOXchange in use</h1>\
         <div class=big><div><b>{}</b>today</div><div><b>{}</b>this week</div><div><b>{}</b>this month</div><div><b>{}</b>new this week</div><div><b>{}</b>new this month</div></div>\
         <p>Copies that checked in (each a random ID, once a day), by what each last said in the last 30 days.</p>\
         {}{}{}{}{}<h2>Each day</h2><table>{daily}</table>",
        s.today,
        s.week,
        s.month,
        s.new_week,
        s.new_month,
        table("Systems", &s.by_os),
        table("Source", &s.by_source),
        table("Versions", &s.by_version),
        table("Languages", &s.by_lang),
        table("System versions", &s.by_system),
    )
}

/// Where a check-in comes from, for the limit: the address, or an IPv6 address's /64 (one household or server has
/// all of one, so counting each address would let it past).
fn source(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => {
            let mut o = v6.octets();
            o[8..].fill(0);
            IpAddr::from(o)
        }
        v4 => v4,
    }
}

/// Check-ins from one place in the last hour, and from everyone in the last minute: a flood from one place, or from
/// many at once, is turned away.
struct Limit {
    per_hour: usize,
    per_minute: usize,
    seen: HashMap<IpAddr, VecDeque<Instant>>,
    recent: VecDeque<Instant>,
    /// When the places seen were last tidied: once a minute, not on every check-in.
    tidied: Option<Instant>,
}

impl Limit {
    fn new(per_hour: usize, per_minute: usize) -> Self {
        Limit { per_hour, per_minute, seen: HashMap::new(), recent: VecDeque::new(), tidied: None }
    }

    fn allow(&mut self, ip: IpAddr, now: Instant) -> bool {
        let (hour, minute) = (Duration::from_secs(3600), Duration::from_secs(60));
        let old = |t: &mut VecDeque<Instant>, within: Duration| {
            while t.front().is_some_and(|&x| now.duration_since(x) > within) {
                t.pop_front();
            }
        };
        old(&mut self.recent, minute);
        if self.recent.len() >= self.per_minute {
            return false;
        }
        if self.tidied.is_none_or(|t| now.duration_since(t) > minute) {
            self.seen.retain(|_, t| {
                old(t, hour);
                !t.is_empty()
            });
            self.tidied = Some(now);
        }
        let times = self.seen.entry(source(ip)).or_default();
        old(times, hour);
        if times.len() >= self.per_hour {
            return false;
        }
        times.push_back(now);
        self.recent.push_back(now);
        true
    }
}

struct App {
    db: Mutex<Connection>,
    limit: Mutex<Limit>,
    new_per_day: i64,
    stats_key: Option<String>,
    trust_proxy: bool,
}

fn client_ip(headers: &HeaderMap, peer: SocketAddr, trust_proxy: bool) -> IpAddr {
    if trust_proxy
        && let Some(ip) = headers
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit(',').next())
            .and_then(|v| v.trim().parse().ok())
    {
        return ip;
    }
    peer.ip()
}

fn today() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}

async fn check_in(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: String,
) -> impl IntoResponse {
    let ip = client_ip(&headers, peer, app.trust_proxy);
    if !app.limit.lock().unwrap_or_else(|e| e.into_inner()).allow(ip, Instant::now()) {
        return StatusCode::TOO_MANY_REQUESTS;
    }
    let Ok(c) = serde_json::from_str::<CheckIn>(&body).map_err(|_| "json").and_then(|c| c.checked()) else {
        return StatusCode::BAD_REQUEST;
    };
    let db = app.db.lock().unwrap_or_else(|e| e.into_inner());
    let day = today();
    // A copy not seen before, past the day's share of new ones: turned away, so made-up IDs can't fill the database.
    if !known(&db, &c.id).unwrap_or(false) && new_today(&db, &day).unwrap_or(0) >= app.new_per_day {
        return StatusCode::TOO_MANY_REQUESTS;
    }
    match record(&db, &day, &c) {
        Ok(()) => StatusCode::NO_CONTENT,
        Err(e) => {
            eprintln!("couldn't keep a check-in: {e}");
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

#[derive(Deserialize)]
struct KeyQuery {
    #[serde(default)]
    key: String,
}

/// The same, without saying how far it matched.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

async fn stats_page(State(app): State<Arc<App>>, Query(q): Query<KeyQuery>) -> impl IntoResponse {
    let Some(key) = &app.stats_key else { return (StatusCode::NOT_FOUND, Html(String::new())) };
    if !same(&q.key, key) {
        return (StatusCode::NOT_FOUND, Html(String::new()));
    }
    match stats(&app.db.lock().unwrap_or_else(|e| e.into_inner()), &today()) {
        Ok(s) => (StatusCode::OK, Html(page(&s))),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Html(esc(&e.to_string()))),
    }
}

/// The path check-ins go to: from the setting, with a leading slash and none at the end, or `/checkin`.
fn checkin_path() -> String {
    let p = std::env::var("QSOX_TELEMETRY_PATH").unwrap_or_default();
    let p = p.trim().trim_end_matches('/');
    if p.is_empty() || !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '/') {
        return "/checkin".into();
    }
    if p.starts_with('/') { p.to_string() } else { format!("/{p}") }
}

#[tokio::main]
async fn main() {
    let addr = std::env::var("QSOX_TELEMETRY_ADDR").unwrap_or_else(|_| "0.0.0.0:8082".into());
    let db_path = std::env::var("QSOX_TELEMETRY_DB").unwrap_or_else(|_| "telemetry.db".into());
    let db = open(&db_path).unwrap_or_else(|e| {
        eprintln!("can't open {db_path}: {e}");
        std::process::exit(1);
    });
    let stats_key = std::env::var("QSOX_TELEMETRY_STATS_KEY").ok().filter(|k| k.trim().len() >= 12).map(|k| k.trim().to_string());
    let setting = |name: &str, default: usize| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default);
    let per_hour = setting("QSOX_TELEMETRY_PER_HOUR", 30);
    let per_minute = setting("QSOX_TELEMETRY_PER_MINUTE", 600);
    let new_per_day = setting("QSOX_TELEMETRY_NEW_PER_DAY", 2000) as i64;
    let trust_proxy = std::env::var("QSOX_TELEMETRY_TRUST_PROXY").map(|v| v != "0").unwrap_or(true);
    let path = checkin_path();
    let app = Arc::new(App {
        db: Mutex::new(db),
        limit: Mutex::new(Limit::new(per_hour, per_minute)),
        new_per_day,
        stats_key: stats_key.clone(),
        trust_proxy,
    });
    let router = Router::new()
        .route(&path, post(check_in))
        .route(&format!("{path}/stats"), get(stats_page))
        .route("/health", get(|| async { "ok" }))
        // A check-in is a few hundred bytes: anything much bigger is turned away before it's read.
        .layer(DefaultBodyLimit::max(2048))
        .with_state(app);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap_or_else(|e| {
        eprintln!("can't listen on {addr}: {e}");
        std::process::exit(1);
    });
    eprintln!(
        "QSOXchange check-ins on {addr}{path}, kept in {db_path}; stats page {}",
        if stats_key.is_some() { "on" } else { "off (set QSOX_TELEMETRY_STATS_KEY, 12 characters or more)" }
    );
    axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: &str, version: &str, os: &str, source: &str) -> CheckIn {
        CheckIn {
            id: id.into(),
            version: version.into(),
            os: os.into(),
            os_version: "Windows 11".into(),
            arch: "x86_64".into(),
            source: source.into(),
            lang: "en-AU".into(),
        }
    }

    #[test]
    fn only_what_it_should_be_is_kept() {
        let good = c("0123456789ABCDEF0123456789abcdef", "27.1.2", "Windows", "store");
        let k = good.checked().unwrap();
        assert_eq!((k.id.as_str(), k.os.as_str()), ("0123456789abcdef0123456789abcdef", "windows"));
        assert_eq!(c("VK2YI", "27.1.2", "windows", "store").checked(), Err("id"), "a callsign isn't an ID");
        assert_eq!(c("0123456789abcdef0123456789abcdef", "27.1.2<script>", "windows", "store").checked(), Err("version"));
        assert_eq!(c("0123456789abcdef0123456789abcdef", "27.1.2", "amiga", "store").checked(), Err("os"));
        assert_eq!(c("0123456789abcdef0123456789abcdef", "27.1.2", "linux", "ebay").checked(), Err("source"));
        let mut long = good.clone();
        long.os_version = "x".repeat(81);
        assert_eq!(long.checked(), Err("os_version"));
    }

    #[test]
    fn counts_copies_by_day_week_and_month() {
        let db = open(":memory:").unwrap();
        let a = c(&"a".repeat(32), "27.1.1", "windows", "store");
        let b = c(&"b".repeat(32), "27.1.2", "macos", "github");
        let mut a2 = a.clone();
        a2.version = "27.1.2".into();
        record(&db, "2027-01-01", &a).unwrap();
        record(&db, "2027-01-20", &a2).unwrap(); // updated since
        record(&db, "2027-01-20", &a2).unwrap(); // twice in a day: once
        record(&db, "2027-01-25", &b).unwrap();
        let s = stats(&db, "2027-01-25").unwrap();
        assert_eq!((s.today, s.week, s.month), (1, 2, 2));
        assert_eq!((s.new_week, s.new_month), (1, 2), "b is new this week; a since the 1st");
        assert_eq!(s.by_version, [("27.1.2".to_string(), 2)], "each copy by what it last said");
        assert_eq!(s.by_os, [("macos".to_string(), 1), ("windows".to_string(), 1)]);
        let html = page(&s);
        assert!(html.contains("QSOXchange in use") && html.contains("27.1.2"));
        // A year and more later, the old days are gone.
        record(&db, "2028-03-01", &b).unwrap();
        let left: i64 = db.query_row("SELECT COUNT(*) FROM checkin", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 1);
    }

    #[test]
    fn a_flood_from_one_address_is_turned_away() {
        let mut l = Limit::new(3, 100);
        let ip: IpAddr = "192.0.2.1".parse().unwrap();
        let now = Instant::now();
        assert!((0..3).all(|_| l.allow(ip, now)));
        assert!(!l.allow(ip, now));
        assert!(l.allow("192.0.2.2".parse().unwrap(), now));
        // An IPv6 /64 is one place, however many addresses it uses.
        let v6 = |n: u16| IpAddr::from([0x2001, 0xdb8, 0, 1, 0, 0, 0, n]);
        assert!((1..=3).all(|n| l.allow(v6(n), now)));
        assert!(!l.allow(v6(4), now), "a fourth address in the same /64");
        // And everyone together: past the minute's share, nobody gets in.
        let mut l = Limit::new(30, 5);
        assert!((1..=5).all(|n| l.allow(IpAddr::from([192, 0, 2, n]), now)));
        assert!(!l.allow("198.51.100.1".parse().unwrap(), now));
        assert!(l.allow("198.51.100.1".parse().unwrap(), now + Duration::from_secs(61)), "a minute later");
    }

    #[test]
    fn counts_the_copies_new_each_day() {
        let db = open(":memory:").unwrap();
        record(&db, "2027-01-01", &c(&"a".repeat(32), "27.1.2", "windows", "store")).unwrap();
        record(&db, "2027-01-02", &c(&"a".repeat(32), "27.1.2", "windows", "store")).unwrap();
        record(&db, "2027-01-02", &c(&"b".repeat(32), "27.1.2", "windows", "store")).unwrap();
        assert_eq!(new_today(&db, "2027-01-02").unwrap(), 1, "a was seen the day before");
        assert!(known(&db, &"a".repeat(32)).unwrap() && !known(&db, &"c".repeat(32)).unwrap());
    }
}
