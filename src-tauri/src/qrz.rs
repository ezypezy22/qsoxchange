//! QRZ.com XML callsign lookups. Full details need a QRZ XML subscription;
//! free accounts get name and country only.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;

const API_URL: &str = "https://xmldata.qrz.com/xml/current/";
const LOGBOOK_URL: &str = "https://logbook.qrz.com/api";
/// Records asked for per Logbook API request.
const LOGBOOK_PAGE: usize = 250;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct QrzConfig {
    pub enabled: bool,
    pub username: String,
    pub password: String,
    /// The API key from the QRZ Logbook's settings page, for fetching confirmations.
    pub logbook_key: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct QrzInfo {
    pub call: String,
    pub name: String,
    pub city: String,
    pub state: String,
    pub country: String,
    pub grid: String,
    pub email: String,
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

#[derive(Default)]
pub struct Qrz {
    /// Held only to read or update the session and cache, never across a
    /// request, so a slow lookup doesn't hold up the next one.
    inner: Mutex<Inner>,
    /// One client for every request, so its connection to QRZ.com is reused.
    client: reqwest::Client,
}

#[derive(Default)]
struct Inner {
    /// Session key, and the credentials it was issued for.
    session: Option<(String, String, String)>,
    /// Lookups this run; `None` means QRZ has no record.
    cache: HashMap<String, Option<QrzInfo>>,
}

/// Text of the first `<tag>…</tag>` in `xml`, entity-decoded.
fn tag(xml: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = xml.find(&open)? + open.len();
    let len = xml[start..].find(&close)?;
    let text = xml[start..start + len]
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
    Some(text.trim().to_string())
}

fn parse_info(xml: &str) -> Option<QrzInfo> {
    let rec = tag(xml, "Callsign")?;
    let get = |n: &str| tag(&rec, n).unwrap_or_default();
    let name = [get("fname"), get("name")]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    Some(QrzInfo {
        call: get("call").to_ascii_uppercase(),
        name,
        city: get("addr2"),
        state: get("state"),
        country: get("country"),
        grid: get("grid"),
        email: get("email"),
        lat: get("lat").parse().ok(),
        lon: get("lon").parse().ok(),
    })
}

async fn get(client: &reqwest::Client, params: &[(&str, &str)]) -> Result<String, String> {
    let resp = client
        .get(API_URL)
        .query(params)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .map_err(|e| format!("QRZ.com: {e}"))?;
    resp.text().await.map_err(|e| format!("QRZ.com: {e}"))
}

async fn login(client: &reqwest::Client, cfg: &QrzConfig, agent: &str) -> Result<String, String> {
    if cfg.username.trim().is_empty() || cfg.password.is_empty() {
        return Err("Enter your QRZ.com username and password in Settings".into());
    }
    let xml = get(client, &[
        ("username", cfg.username.trim()),
        ("password", cfg.password.as_str()),
        ("agent", agent),
    ])
    .await?;
    match tag(&xml, "Key") {
        Some(key) if !key.is_empty() => Ok(key),
        _ => Err(format!(
            "QRZ.com login failed: {}",
            tag(&xml, "Error").unwrap_or_else(|| "no session key returned".into())
        )),
    }
}

impl Qrz {
    /// Log in and report the subscription expiry, to check the settings.
    pub async fn test(&self, cfg: &QrzConfig, agent: &str) -> Result<String, String> {
        let key = login(&self.client, cfg, agent).await?;
        {
            let mut inner = self.inner.lock().unwrap();
            inner.session = Some((cfg.username.clone(), cfg.password.clone(), key.clone()));
            inner.cache.clear();
        }
        let xml = get(&self.client, &[("s", key.as_str())]).await?;
        Ok(match tag(&xml, "SubExp") {
            Some(exp) if exp != "non-subscriber" => format!("Logged in; XML subscription expires {exp}"),
            _ => "Logged in without an XML subscription: lookups give name and country only".into(),
        })
    }

    /// The session key for `cfg`: the one held, or a new one from logging in.
    async fn key(&self, cfg: &QrzConfig, agent: &str) -> Result<String, String> {
        let held = match &self.inner.lock().unwrap().session {
            Some((u, p, k)) if *u == cfg.username && *p == cfg.password => Some(k.clone()),
            _ => None,
        };
        if let Some(k) = held {
            return Ok(k);
        }
        let k = login(&self.client, cfg, agent).await?;
        self.inner.lock().unwrap().session = Some((cfg.username.clone(), cfg.password.clone(), k.clone()));
        Ok(k)
    }

    /// Log in ahead of the first lookup, and open the connection, so the first
    /// call typed doesn't wait for both.
    pub async fn warm_up(&self, cfg: &QrzConfig, agent: &str) {
        if cfg.enabled {
            let _ = self.key(cfg, agent).await;
        }
    }

    pub async fn lookup(&self, cfg: &QrzConfig, agent: &str, call: &str) -> Result<Option<QrzInfo>, String> {
        let call = call.trim().to_ascii_uppercase();
        if let Some(hit) = self.inner.lock().unwrap().cache.get(&call) {
            return Ok(hit.clone());
        }
        for attempt in 0..2 {
            let key = self.key(cfg, agent).await?;
            let xml = get(&self.client, &[("s", key.as_str()), ("callsign", call.as_str())]).await?;
            if let Some(info) = parse_info(&xml) {
                self.inner.lock().unwrap().cache.insert(call, Some(info.clone()));
                return Ok(Some(info));
            }
            let err = tag(&xml, "Error").unwrap_or_default();
            if err.starts_with("Not found") {
                self.inner.lock().unwrap().cache.insert(call, None);
                return Ok(None);
            }
            // An expired or invalid session has no key; log in again once.
            if tag(&xml, "Key").is_some_and(|k| !k.is_empty()) || attempt == 1 {
                return Err(format!("QRZ.com: {}", if err.is_empty() { "unexpected reply" } else { &err }));
            }
            self.inner.lock().unwrap().session = None;
        }
        unreachable!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_record() {
        let xml = r#"<?xml version="1.0" ?>
<QRZDatabase version="1.34" xmlns="http://xmldata.qrz.com">
<Callsign><call>vk4abc</call><fname>Jo &amp; Sam</fname><name>Citizen</name>
<addr2>Brisbane</addr2><state>QLD</state><country>Australia</country>
<grid>QG62lm</grid><lat>-27.47</lat><lon>153.02</lon></Callsign>
<Session><Key>abc123</Key></Session></QRZDatabase>"#;
        let i = parse_info(xml).unwrap();
        assert_eq!(i.call, "VK4ABC");
        assert_eq!(i.name, "Jo & Sam Citizen");
        assert_eq!(i.city, "Brisbane");
        assert_eq!(i.grid, "QG62lm");
        assert_eq!(i.lat, Some(-27.47));
        assert_eq!(tag(xml, "Key").as_deref(), Some("abc123"));
    }

    #[test]
    fn no_record() {
        let xml = "<QRZDatabase><Session><Error>Not found: VK9ZZZ</Error><Key>k</Key></Session></QRZDatabase>";
        assert!(parse_info(xml).is_none());
        assert_eq!(tag(xml, "Error").as_deref(), Some("Not found: VK9ZZZ"));
    }
}

/// A value from a Logbook API reply: `KEY=value` pairs joined by `&`. The ADIF
/// value holds `&lt;` and the like, so a pair ends only at `&` followed by
/// another upper-case `NAME=`.
fn reply_field(reply: &str, key: &str) -> Option<String> {
    let pat = format!("{key}=");
    let start = if reply.starts_with(&pat) {
        pat.len()
    } else {
        reply.find(&format!("&{pat}"))? + pat.len() + 1
    };
    let rest = &reply[start..];
    let mut end = rest.len();
    for (i, _) in rest.match_indices('&') {
        let after = &rest[i + 1..];
        let name_len = after.bytes().take_while(|b| b.is_ascii_uppercase() || *b == b'_').count();
        if name_len > 0 && after.as_bytes().get(name_len) == Some(&b'=') {
            end = i;
            break;
        }
    }
    let raw = &rest[..end];
    let text = if raw.contains("%3C") || raw.contains("%3c") {
        percent_decode(raw)
    } else {
        raw.to_string()
    };
    Some(
        text.replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&amp;", "&"),
    )
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => match std::str::from_utf8(&bytes[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                Some(b) => {
                    out.push(b);
                    i += 3;
                    continue;
                }
                None => out.push(b'%'),
            },
            b'+' => out.push(b' '),
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A form-encoded request body.
pub fn form(pairs: &[(&str, &str)]) -> String {
    let enc = |s: &str| {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect::<String>()
    };
    pairs.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&")
}

/// Every confirmed contact in the QRZ Logbook that `key` opens, as ADIF records.
pub async fn fetch_confirmed(key: &str, agent: &str) -> Result<Vec<crate::import::Record>, String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("Enter your QRZ Logbook API key in Settings".into());
    }
    let client = reqwest::Client::new();
    let mut records = Vec::new();
    let mut after: u64 = 0;
    loop {
        let option = format!("STATUS:CONFIRMED,MAX:{LOGBOOK_PAGE},AFTERLOGID:{after}");
        let reply = client
            .post(LOGBOOK_URL)
            .header(reqwest::header::USER_AGENT, agent)
            .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(form(&[("KEY", key), ("ACTION", "FETCH"), ("OPTION", option.as_str())]))
            .timeout(std::time::Duration::from_secs(60))
            .send()
            .await
            .map_err(|e| format!("QRZ Logbook: {e}"))?
            .text()
            .await
            .map_err(|e| format!("QRZ Logbook: {e}"))?;
        if reply_field(&reply, "RESULT").as_deref() != Some("OK") {
            let reason = reply_field(&reply, "REASON").unwrap_or_default();
            // Asking past the last record (after a full page) is answered with a
            // failure saying there's nothing more; any other failure is an error,
            // not the end of the log.
            let lower = reason.to_ascii_lowercase();
            if !records.is_empty() && (lower.is_empty() || lower.contains("no ") || lower.contains("not found")) {
                break;
            }
            let partial = if records.is_empty() { String::new() } else { format!(" after {} records", records.len()) };
            return Err(format!("QRZ Logbook{partial}: {}", if reason.is_empty() { "request refused" } else { &reason }));
        }
        let page = crate::import::parse(reply_field(&reply, "ADIF").unwrap_or_default().as_bytes());
        let last = page
            .iter()
            .filter_map(|r| r.get("APP_QRZLOG_LOGID")?.parse::<u64>().ok())
            .max();
        let full = page.len() >= LOGBOOK_PAGE;
        records.extend(page);
        match last {
            Some(id) if full && id >= after => after = id + 1,
            _ => break,
        }
    }
    Ok(records)
}

#[cfg(test)]
mod logbook_tests {
    use super::*;

    #[test]
    fn reads_logbook_reply() {
        let reply = "RESULT=OK&COUNT=1&ADIF=&lt;call:6&gt;JA1ABC&lt;app_qrzlog_status:1&gt;C&lt;comment:4&gt;A&amp;B!&lt;eor&gt;&LOGIDS=12";
        assert_eq!(reply_field(reply, "RESULT").as_deref(), Some("OK"));
        assert_eq!(reply_field(reply, "LOGIDS").as_deref(), Some("12"));
        let recs = crate::import::parse(reply_field(reply, "ADIF").unwrap().as_bytes());
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0]["CALL"], "JA1ABC");
        assert_eq!(recs[0]["APP_QRZLOG_STATUS"], "C");
        assert_eq!(recs[0]["COMMENT"], "A&B!");
    }

    #[test]
    fn reads_url_encoded_reply() {
        let reply = "RESULT=OK&COUNT=1&ADIF=%3Ccall%3A4%3EW1AW%3Ceor%3E";
        let recs = crate::import::parse(reply_field(reply, "ADIF").unwrap().as_bytes());
        assert_eq!(recs[0]["CALL"], "W1AW");
    }

    #[test]
    fn percent_decoding_survives_non_ascii() {
        assert_eq!(percent_decode("5%é"), "5%é");
        assert_eq!(percent_decode("%3Ccall%3E"), "<call>");
    }
}
