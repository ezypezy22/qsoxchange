//! Club Log (clublog.org), through its REST API: sending contacts as they're logged
//! or the whole log at once, and fetching which contacts LoTW has confirmed.
//!
//! Each operator makes their own API token under Settings → API on clublog.org and
//! pastes it in; it goes in an `Authorization: Bearer` header. There is no
//! application key and no password: the token is all there is, and it only reaches
//! callsigns on the account that made it.

use crate::import::Record;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

const API: &str = "https://clublog.org/api/v1";
/// Pages of 500 contacts, at most: a ceiling so a fault can't loop for ever.
const MAX_PAGES: usize = 200;
const PAGE: usize = 500;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ClubLogConfig {
    /// Send each contact to Club Log as it's logged.
    pub realtime: bool,
    /// An API token from Club Log's Settings, on the API tab: it starts `cl_`. Files
    /// from before tokens called this the API key.
    #[serde(alias = "api_key")]
    pub token: String,
    /// The callsign of the log on Club Log, which has to be on the token's account.
    pub callsign: String,
}

/// Set when Club Log refuses the token, so a real-time send isn't repeated for every
/// contact: Club Log blocks addresses that keep sending refused requests.
static REFUSED: AtomicBool = AtomicBool::new(false);

/// Settings changed or the token tested: try sending again.
pub fn reset_refused() {
    REFUSED.store(false, Ordering::Relaxed);
}

impl ClubLogConfig {
    fn check(&self) -> Result<(), String> {
        let token = self.token.trim();
        if token.is_empty() {
            return Err("Paste your Club Log API token: on clublog.org, Settings, API, Create token".into());
        }
        if !token.starts_with("cl_") {
            return Err("That isn't a Club Log API token: they start with cl_ (an old application key won't do). \
                        Make one on clublog.org under Settings, API"
                .into());
        }
        if self.callsign.trim().is_empty() {
            return Err("Enter the callsign of your log on Club Log".into());
        }
        Ok(())
    }

    /// Whether everything Club Log needs is filled in, and it hasn't refused the token.
    pub fn ready(&self) -> bool {
        self.check().is_ok() && !REFUSED.load(Ordering::Relaxed)
    }

    fn call(&self) -> String {
        self.callsign.trim().to_ascii_uppercase()
    }
}

fn client(timeout: Duration) -> Result<reqwest::Client, String> {
    // Club Log asks every program to say who it is, and bans those that don't.
    reqwest::Client::builder()
        .user_agent(crate::commands::qrz_agent())
        .timeout(timeout)
        .build()
        .map_err(|e| format!("Club Log: {}", e.without_url()))
}

/// What a failed reply says, as a sentence: Club Log's own message where it gives one.
fn api_error(status: u16, body: &str, retry_after: Option<&str>) -> String {
    let message = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_string))
        .filter(|m| !m.is_empty());
    match status {
        401 => "Club Log didn't accept the token: check it was copied whole, or make a new one on clublog.org under Settings, API".into(),
        403 => format!(
            "Club Log refused it: {}",
            message.unwrap_or_else(|| "that callsign isn't on the account that made the token".into())
        ),
        409 => "Club Log already has this exact file: it was sent in the last three days".into(),
        429 => format!(
            "Club Log asks you to wait {} seconds before sending more",
            retry_after.unwrap_or("a few")
        ),
        _ => match message {
            Some(m) => format!("Club Log: {m}"),
            None => format!("Club Log: error {status}"),
        },
    }
}

/// Send `req` with the token; the status and body of the reply, or Club Log's error as text.
async fn send(cfg: &ClubLogConfig, req: reqwest::RequestBuilder) -> Result<(u16, String), String> {
    send_status(cfg, req).await.map_err(|(_, e)| e)
}

/// As `send`, with the status of a failure too (0 when Club Log wasn't reached).
async fn send_status(cfg: &ClubLogConfig, req: reqwest::RequestBuilder) -> Result<(u16, String), (u16, String)> {
    let resp = req
        .bearer_auth(cfg.token.trim())
        .send()
        .await
        .map_err(|e| (0, format!("Club Log: {}", e.without_url())))?;
    let status = resp.status().as_u16();
    let retry = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(str::to_string);
    let body = resp.text().await.map_err(|e| (0, format!("Club Log: {}", e.without_url())))?;
    if (200..300).contains(&status) {
        return Ok((status, body));
    }
    if status == 401 || status == 403 {
        REFUSED.store(true, Ordering::Relaxed);
    }
    Err((status, api_error(status, &body, retry.as_deref())))
}

/// Check the token and that the callsign is on its account.
pub async fn test(cfg: &ClubLogConfig) -> Result<String, String> {
    cfg.check()?;
    let http = client(Duration::from_secs(20))?;
    // Reading one contact of the log proves both: the token, and the callsign being the account's.
    reset_refused();
    send(cfg, http.get(format!("{API}/logs/{}/qsos?limit=1", cfg.call()))).await?;
    // Today's use, when Club Log says: only extra, so a fault there (it has failed on its own) doesn't fail the test.
    let used = match send(cfg, http.get(format!("{API}/me/usage?days=1"))).await {
        Ok((_, usage)) => serde_json::from_str::<Value>(&usage)
            .ok()
            .filter(|v| v["today"].is_object())
            .map(|v| {
                format!(
                    " Today: {} of {} requests, {} of {} contact uploads.",
                    v["today"]["general"]["used"], v["today"]["general"]["limit"], v["today"]["qso_uploads"]["used"], v["today"]["qso_uploads"]["limit"]
                )
            })
            .unwrap_or_default(),
        Err(_) => String::new(),
    };
    Ok(format!("Club Log accepted the token, and {} is on the account.{used}", cfg.call()))
}

/// The ADIF field that says a contact has been sent to Club Log.
pub const SENT_FIELD: &str = "CLUBLOG_QSO_UPLOAD_STATUS";

/// Whether this contact has been sent to Club Log.
pub fn was_sent(q: &crate::model::Qso) -> bool {
    q.details.adif.get(SENT_FIELD).is_some_and(|v| v.eq_ignore_ascii_case("Y"))
}

/// Mark these contacts as sent to Club Log, today.
pub fn mark_sent(q: &mut crate::model::Qso) {
    q.details.adif.insert(SENT_FIELD.into(), "Y".into());
    q.details.adif.insert("CLUBLOG_QSO_UPLOAD_DATE".into(), chrono::Utc::now().format("%Y%m%d").to_string());
}

/// Send one contact, as an ADIF record. One Club Log already has is fine.
pub async fn send_qso(cfg: &ClubLogConfig, adif_record: &str) -> Result<(), String> {
    cfg.check()?;
    if REFUSED.load(Ordering::Relaxed) {
        return Err("Club Log refused the token earlier: fix it in Settings, then try again".into());
    }
    let http = client(Duration::from_secs(20))?;
    let body = serde_json::json!({ "call": cfg.call(), "adif": adif_record });
    let req = http
        .post(format!("{API}/qso"))
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body.to_string());
    send(cfg, req).await.map(|_| ())
}

/// Send a whole ADIF file. Club Log adds it to the log it has, skipping contacts it
/// already holds, and imports it in the background; this waits a little for the result.
pub async fn send_log(cfg: &ClubLogConfig, adif: String) -> Result<String, String> {
    cfg.check()?;
    let http = client(Duration::from_secs(300))?;
    let file = reqwest::multipart::Part::bytes(adif.into_bytes())
        .file_name("qsoxchange.adi")
        .mime_str("text/plain")
        .map_err(|e| e.to_string())?;
    let form = reqwest::multipart::Form::new().part("file", file);
    let (_, reply) = send(cfg, http.post(format!("{API}/logs/{}/uploads", cfg.call())).multipart(form)).await?;
    let queued: Value = serde_json::from_str(&reply).unwrap_or(Value::Null);
    let Some(id) = queued["upload_id"].as_i64().map(|i| i.to_string()).or_else(|| queued["upload_id"].as_str().map(str::to_string)) else {
        // A test-mode token checks the file but doesn't queue it.
        return Ok("Club Log checked the file (a test token doesn't store it)".into());
    };
    // Importing is queued behind other work: look a few times for the result.
    for _ in 0..30 {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let (_, status) = send(cfg, http.get(format!("{API}/logs/{}/uploads/{id}?limit=1", cfg.call()))).await?;
        let v: Value = serde_json::from_str(&status).unwrap_or(Value::Null);
        if v["status"].as_str() == Some("finished") {
            return Ok(import_summary(&v));
        }
    }
    Ok(format!("Club Log has the file and is importing it: it will be in your log shortly (upload {id})"))
}

/// "Club Log has your log: 120 new, 9,000 already there, 2 problems."
fn import_summary(v: &Value) -> String {
    let n = |k: &str| v[k].as_i64().unwrap_or(0);
    let mut s = format!("Club Log has your log: {} new, {} already there", n("accepted"), n("duplicates"));
    if n("faults") > 0 {
        s.push_str(&format!(", {} it couldn't use", n("faults")));
    }
    s.push('.');
    s
}

/// A band as Club Log names it (metres, bar 70, 23 and 13 which are centimetres) as ADIF.
fn band_name(b: &str) -> String {
    match b.trim() {
        "70" | "23" | "13" => format!("{}cm", b.trim()),
        b if b.chars().all(|c| c.is_ascii_digit() || c == '.') => format!("{b}m"),
        b => b.to_string(),
    }
}

/// Marks a record as a contact Club Log holds (so it's been sent there).
pub const ON_CLUBLOG: &str = "APP_QSOX_ON_CLUBLOG";

/// Every contact in one page of Club Log's contacts or LoTW states, as ADIF records marked as
/// on Club Log, with LoTW's state as ADIF has it where the page gives one, and the cursor for
/// the next page. `S` is uploaded to LoTW, `C` matched and `G` verified (both confirmed).
fn states_in(page: &Value) -> (Vec<Record>, Option<String>) {
    let mut out = Vec::new();
    for q in page["qsos"].as_array().into_iter().flatten() {
        let lotw = q["lotw"].as_str().unwrap_or_default();
        let (Some(call), Some(when), Some(band)) = (q["dxcall"].as_str(), q["qsodate"].as_str(), q["band"].as_str()) else {
            continue;
        };
        // 2020-03-18T07:26:15Z
        let digits: String = when.chars().filter(char::is_ascii_digit).collect();
        if digits.len() < 12 {
            continue;
        }
        let mut r = Record::new();
        r.insert("CALL".into(), call.to_string());
        r.insert("QSO_DATE".into(), digits[..8].to_string());
        r.insert("TIME_ON".into(), digits[8..].chars().take(6).collect());
        r.insert("BAND".into(), band_name(band));
        r.insert("MODE".into(), q["mode"].as_str().unwrap_or_default().to_string());
        r.insert(ON_CLUBLOG.into(), "Y".into());
        if matches!(lotw, "S" | "C" | "G") {
            r.insert("LOTW_QSL_SENT".into(), "Y".into());
        }
        if matches!(lotw, "C" | "G") {
            r.insert("LOTW_QSL_RCVD".into(), "Y".into());
        }
        out.push(r);
    }
    let next = page["next_cursor"].as_str().filter(|c| !c.is_empty()).map(str::to_string);
    (out, next)
}

/// What a fetch brought: the records, how many contacts Club Log couldn't send and were stepped
/// past, and why it stopped early if it did (what came before is still good).
pub struct Fetched {
    pub records: Vec<Record>,
    pub skipped: usize,
    pub stopped: Option<String>,
}

/// Every contact in the log on Club Log, as ADIF records: first the whole list (so each is
/// marked as on Club Log), then the ones LoTW has a state for. A page is 500 contacts, so a
/// log of 30,000 takes some 70 of Club Log's 500 requests a day.
pub async fn fetch_log(cfg: &ClubLogConfig, progress: &(dyn Fn(String) + Send + Sync)) -> Result<Fetched, String> {
    cfg.check()?;
    let http = client(Duration::from_secs(60))?;
    let call = cfg.call();
    let mut budget = SKIP_BUDGET;
    let mut all = fetch_pages(cfg, &http, "qsos", &mut budget, progress, &|n| {
        format!("Downloading {call}'s log from Club Log: {n} contacts so far…")
    })
    .await?;
    // The LoTW matches even if the list stopped early: they're the confirmations.
    let matches = fetch_pages(cfg, &http, "lotw-state", &mut budget, progress, &|n| {
        format!("Downloading Club Log's LoTW matches: {n} so far…")
    })
    .await;
    match matches {
        Ok(mut m) => {
            all.records.append(&mut m.records);
            all.skipped += m.skipped;
            all.stopped = match (all.stopped.take(), m.stopped) {
                (Some(a), Some(b)) => Some(format!("{a}; and its LoTW matches: {b}")),
                (a, b) => a.or(b.map(|b| format!("its LoTW matches: {b}"))),
            };
        }
        Err(e) if all.records.is_empty() => return Err(e),
        Err(e) => all.stopped = Some(format!("{}its LoTW matches: {e}", all.stopped.map(|s| format!("{s}; ")).unwrap_or_default())),
    }
    Ok(all)
}

/// The requests a fetch may spend finding its way past contacts Club Log can't send, of the 500 a day.
const SKIP_BUDGET: usize = 80;
/// The contacts a fetch steps past before it gives up: more than this and something else is wrong.
const MOST_SKIPPED: usize = 3;
/// A smaller page, for when Club Log keeps failing on big ones.
const SMALL_PAGE: usize = 100;
/// A fetch stops when Club Log says this few of the day's 500 requests are left: some are kept for sending contacts.
const KEEP_FOR_TODAY: u64 = 50;
/// What Club Log last said was left of the day's requests, and the UTC day it said it: day × 1,000,000 + left.
/// Nothing (0) until it has said; a day before today counts as a full allowance again.
static DAY_LEFT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn utc_day() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400)
}

/// The day's requests left, if Club Log said so today.
fn day_left() -> Option<u64> {
    let v = DAY_LEFT.load(Ordering::Relaxed);
    (v != 0 && v / 1_000_000 == utc_day()).then_some(v % 1_000_000)
}

/// One page of `/logs/{call}/{what}`: at most `limit` contacts after `cursor`. Club Log allows 60
/// requests a minute: near the end of a minute's allowance this waits for the next, and when Club
/// Log asks for a pause (429) it takes it and asks again.
async fn page(
    cfg: &ClubLogConfig,
    http: &reqwest::Client,
    what: &str,
    cursor: Option<&str>,
    limit: usize,
    say: &(dyn Fn(String) + Send + Sync),
) -> Result<Value, (u16, String)> {
    let mut url = format!("{API}/logs/{}/{what}?limit={limit}", cfg.call());
    if let Some(c) = cursor {
        url.push_str(&format!("&cursor={c}"));
    }
    for _ in 0..4 {
        let resp = http
            .get(&url)
            .bearer_auth(cfg.token.trim())
            .send()
            .await
            .map_err(|e| (0, crate::http::describe("Club Log", e)))?;
        let status = resp.status().as_u16();
        let number = |name: &str| resp.headers().get(name).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
        let (retry_after, remaining, reset) = (number("retry-after"), number("x-ratelimit-remaining"), number("x-ratelimit-reset"));
        if let Some(left) = number("x-ratelimit-remaining-day") {
            DAY_LEFT.store(utc_day() * 1_000_000 + left.min(999_999), Ordering::Relaxed);
        }
        let body = resp.text().await.map_err(|e| (0, crate::http::describe("Club Log", e)))?;
        if status == 429 {
            let wait = retry_after.unwrap_or(20).clamp(1, 65);
            say(format!("Club Log asks for a pause: going on in {wait} s…"));
            tokio::time::sleep(Duration::from_secs(wait)).await;
            continue;
        }
        if (200..300).contains(&status) {
            if remaining.is_some_and(|r| r <= 2) {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                let wait = reset.map_or(30, |r| r.saturating_sub(now)).min(65) + 1;
                say(format!("Keeping to Club Log's 60 requests a minute: going on in {wait} s…"));
                tokio::time::sleep(Duration::from_secs(wait)).await;
            }
            return serde_json::from_str(&body).map_err(|_| (0, "Club Log's reply wasn't what was expected".to_string()));
        }
        if status == 401 || status == 403 {
            REFUSED.store(true, Ordering::Relaxed);
        }
        return Err((status, api_error(status, &body, retry_after.map(|r| r.to_string()).as_deref())));
    }
    Err((429, "Club Log kept asking for a pause: try again in a few minutes".into()))
}

/// Every page of `/logs/{call}/{what}`, as records. A fault on Club Log's side is waited out and
/// asked again, then in smaller pages, then stepped past (`step_past`); if it still won't go on,
/// what came before is kept and the reason given. An error before anything came is an error.
async fn fetch_pages(
    cfg: &ClubLogConfig,
    http: &reqwest::Client,
    what: &str,
    budget: &mut usize,
    say: &(dyn Fn(String) + Send + Sync),
    so_far: &(dyn Fn(usize) -> String + Send + Sync),
) -> Result<Fetched, String> {
    let mut records = Vec::new();
    let mut cursor: Option<String> = None;
    let mut skipped = 0;
    let mut size = PAGE;
    let stopped = |records: Vec<Record>, skipped, message: String| {
        if records.is_empty() {
            Err(message)
        } else {
            let n = records.len();
            Ok(Fetched { records, skipped, stopped: Some(format!("{message} (after {n} contacts)")) })
        }
    };
    for _ in 0..MAX_PAGES * (PAGE / SMALL_PAGE) {
        if let Some(left) = day_left().filter(|&l| l < KEEP_FOR_TODAY) {
            return stopped(
                records,
                skipped,
                format!("only {left} of Club Log's 500 requests are left today, kept for sending contacts: fetch again tomorrow"),
            );
        }
        say(so_far(records.len()));
        let mut reply = page(cfg, http, what, cursor.as_deref(), size, say).await;
        for wait in [3, 10, 30] {
            if !matches!(reply, Err((status, _)) if status >= 500) {
                break;
            }
            say(format!("Club Log had a fault after {} contacts: asking again in {wait} s…", records.len()));
            tokio::time::sleep(Duration::from_secs(wait)).await;
            // The last try, and the rest of the list, in smaller pages: Club Log finds them easier.
            if wait == 30 {
                size = SMALL_PAGE;
            }
            reply = page(cfg, http, what, cursor.as_deref(), size, say).await;
        }
        let v = match reply {
            Ok(v) => v,
            // Club Log fails on something here every time: take what it can send, and go past the rest.
            Err((status, message)) if status >= 500 && skipped < MOST_SKIPPED => {
                say(format!("Club Log fails on a contact after {}: looking for a way past it…", records.len()));
                match step_past(cfg, http, what, cursor.clone(), &mut records, budget, say).await {
                    Step::Past(next) => {
                        skipped += 1;
                        cursor = Some(next);
                        continue;
                    }
                    Step::End => break,
                    Step::Stuck => return stopped(records, skipped, message),
                }
            }
            Err((_, message)) => return stopped(records, skipped, message),
        };
        let (mut found, next) = states_in(&v);
        records.append(&mut found);
        match next {
            Some(n) => cursor = Some(n),
            None => break,
        }
    }
    Ok(Fetched { records, skipped, stopped: None })
}

enum Step {
    /// Past the contact Club Log can't send: go on from here.
    Past(String),
    /// Everything after it came in: the list is done.
    End,
    /// Out of requests to spend, or not a fault in one contact.
    Stuck,
}

/// Club Log's cursor is the last contact's id (`qsoid`), in base64, and a page holds the
/// contacts after it. When a page fails every time, smaller pages from the same place take
/// the contacts before the one it can't send; then the smallest id to start after that
/// works, found by doubling and halving, steps past that one contact.
async fn step_past(
    cfg: &ClubLogConfig,
    http: &reqwest::Client,
    what: &str,
    mut cursor: Option<String>,
    records: &mut Vec<Record>,
    budget: &mut usize,
    say: &(dyn Fn(String) + Send + Sync),
) -> Step {
    // Smaller and smaller pages, up to the contact that fails on its own.
    let ok = |budget: &mut usize| {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        true
    };
    for limit in [100, 20, 5, 1] {
        loop {
            if !ok(budget) {
                return Step::Stuck;
            }
            match page(cfg, http, what, cursor.as_deref(), limit, say).await {
                Ok(v) => {
                    let (mut found, next) = states_in(&v);
                    records.append(&mut found);
                    match next {
                        Some(n) => cursor = Some(n),
                        None => return Step::End,
                    }
                }
                Err((status, _)) if status >= 500 => break,
                Err(_) => return Step::Stuck,
            }
        }
    }
    // The contact after `last` fails. Find the smallest id to start after that works: that's its id.
    let last = cursor.as_deref().and_then(cursor_id).unwrap_or(0);
    let works = async |after: u64, budget: &mut usize| -> Option<bool> {
        if !ok(budget) {
            return None;
        }
        match page(cfg, http, what, Some(&cursor_of(after)), 1, say).await {
            Ok(_) => Some(true),
            Err((status, _)) if status >= 500 => Some(false),
            Err(_) => None,
        }
    };
    let mut lo = last;
    let mut step = 1u64;
    let mut hi;
    loop {
        hi = last.saturating_add(step);
        match works(hi, budget).await {
            Some(true) => break,
            Some(false) => lo = hi,
            None => return Step::Stuck,
        }
        if step > u64::MAX / 4 {
            return Step::Stuck;
        }
        step *= 2;
    }
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        match works(mid, budget).await {
            Some(true) => hi = mid,
            Some(false) => lo = mid,
            None => return Step::Stuck,
        }
    }
    Step::Past(cursor_of(hi))
}

/// The contact id in a cursor (base64 of its digits).
fn cursor_id(cursor: &str) -> Option<u64> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bits = 0u32;
    let mut n = 0;
    let mut out = Vec::new();
    for c in cursor.trim_end_matches('=').bytes() {
        bits = (bits << 6) | ALPHABET.iter().position(|&a| a == c)? as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    std::str::from_utf8(&out).ok()?.parse().ok()
}

/// The cursor for the contacts after id `id`.
fn cursor_of(id: u64) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = id.to_string().into_bytes();
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let v = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[((v >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the real Club Log, with a token in CLUBLOG_TOKEN and a log's call in CLUBLOG_CALL:
    /// `cargo test -- --ignored fetches_a_real_log`. It spends some of the token's 500 requests a day.
    #[test]
    #[ignore]
    fn fetches_a_real_log() {
        let (Ok(token), Ok(call)) = (std::env::var("CLUBLOG_TOKEN"), std::env::var("CLUBLOG_CALL")) else {
            return;
        };
        let cfg = cfg(&token, &call);
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let said = std::sync::Mutex::new(Vec::new());
        let got = rt.block_on(fetch_log(&cfg, &|s| said.lock().unwrap().push(s))).unwrap();
        println!("{} records, {} skipped, stopped {:?}, {} progress lines", got.records.len(), got.skipped, got.stopped, said.lock().unwrap().len());
        assert!(!got.records.is_empty());
        assert_eq!(got.stopped, None);
    }

    #[test]
    fn a_cursor_is_the_last_contacts_id() {
        // As Club Log sends them: the id's digits in base64.
        assert_eq!(cursor_id("Nzc3MTgwMjQz"), Some(777180243));
        assert_eq!(cursor_of(777180243), "Nzc3MTgwMjQz");
        for id in [0, 7, 42, 999, 1234, 777180512, u64::MAX] {
            assert_eq!(cursor_id(&cursor_of(id)), Some(id));
        }
        assert_eq!(cursor_id("not a cursor!"), None);
    }

    fn cfg(token: &str, call: &str) -> ClubLogConfig {
        ClubLogConfig { realtime: true, token: token.into(), callsign: call.into() }
    }

    #[test]
    fn needs_a_token_and_a_callsign() {
        assert!(cfg("cl_abc", "VK2YI").check().is_ok());
        assert!(cfg("", "VK2YI").check().unwrap_err().contains("Paste your Club Log API token"));
        // The old application key, 40 hex digits, isn't a token.
        assert!(cfg("0beec7b5ea3f0fdbc95d0dd47f3c5bc275da8a33", "VK2YI").check().unwrap_err().contains("start with cl_"));
        assert!(cfg("cl_abc", " ").check().unwrap_err().contains("callsign"));
        assert!(cfg("cl_abc", "vk2yi").call() == "VK2YI");
    }

    #[test]
    fn reads_an_old_settings_file() {
        // Before tokens: the key field held what's now the token, and a password was kept.
        let old: ClubLogConfig =
            serde_json::from_str(r#"{"realtime":true,"email":"a@b.c","password":"secret","callsign":"VK2YI","api_key":"cl_abc"}"#).unwrap();
        assert_eq!(old.token, "cl_abc");
        // The password isn't kept: it's not a field any more.
        assert!(!serde_json::to_string(&old).unwrap().contains("secret"));
    }

    #[test]
    fn explains_failures() {
        let body = r#"{"error":{"code":"forbidden","message":"VK2XX is not a callsign on this account","details":null}}"#;
        assert!(api_error(401, "", None).contains("didn't accept the token"));
        assert!(api_error(403, body, None).contains("VK2XX is not a callsign on this account"));
        assert!(api_error(409, "", None).contains("already has this exact file"));
        assert!(api_error(429, "", Some("300")).contains("300 seconds"));
        assert_eq!(api_error(422, r#"{"error":{"code":"unprocessable","message":"Unknown band","details":null}}"#, None), "Club Log: Unknown band");
        assert_eq!(api_error(500, "<html>", None), "Club Log: error 500");
    }

    #[test]
    fn names_bands_the_adif_way() {
        assert_eq!(band_name("20"), "20m");
        assert_eq!(band_name("160"), "160m");
        assert_eq!(band_name("70"), "70cm");
        assert_eq!(band_name("23"), "23cm");
        assert_eq!(band_name("20m"), "20m");
    }

    #[test]
    fn takes_every_contact_from_a_page_of_lotw_states() {
        // The shape Club Log sends, checked against a real reply.
        let page: Value = serde_json::from_str(
            r#"{"qsos":[
                {"qsoid":1,"dxcall":"JA1PRR","qsodate":"2020-03-18T07:26:15Z","band":"20","mode":"FT8","lotw":"S"},
                {"qsoid":2,"dxcall":"JG1TGQ","qsodate":"2020-03-18T07:27:15Z","band":"20","mode":"FT8","lotw":"C"},
                {"qsoid":3,"dxcall":"BG5HKI","qsodate":"2020-03-18T07:42:00Z","band":"70","mode":"CW","lotw":"G"},
                {"qsoid":4,"dxcall":"VK2ABC","qsodate":"2020-03-18T08:00:00Z","band":"40","mode":"SSB","lotw":null}
            ],"next_cursor":"Nzc3MTgxNTky"}"#,
        )
        .unwrap();
        let (records, next) = states_in(&page);
        assert_eq!(next.as_deref(), Some("Nzc3MTgxNTky"));
        // All four are on Club Log; S is uploaded to LoTW, C and G confirmed, none not sent there.
        assert_eq!(records.len(), 4);
        assert!(records.iter().all(|r| r[ON_CLUBLOG] == "Y"));
        fn lotw(r: &Record) -> (Option<&str>, Option<&str>) {
            (r.get("LOTW_QSL_SENT").map(String::as_str), r.get("LOTW_QSL_RCVD").map(String::as_str))
        }
        assert_eq!(lotw(&records[0]), (Some("Y"), None));
        assert_eq!(lotw(&records[1]), (Some("Y"), Some("Y")));
        assert_eq!(lotw(&records[3]), (None, None));
        assert_eq!(records[1]["CALL"], "JG1TGQ");
        assert_eq!((records[1]["QSO_DATE"].as_str(), records[1]["TIME_ON"].as_str()), ("20200318", "072715"));
        assert_eq!(records[2]["BAND"], "70cm");
        let (none, end) = states_in(&serde_json::json!({"qsos": []}));
        assert!(none.is_empty() && end.is_none());
    }

    #[test]
    fn summarises_an_import() {
        let v = serde_json::json!({"status":"finished","accepted":120,"duplicates":9000,"faults":2});
        assert_eq!(import_summary(&v), "Club Log has your log: 120 new, 9000 already there, 2 it couldn't use.");
    }
}
