//! Club Log (clublog.org): sending contacts as they're logged or the whole log
//! at once, and fetching the log back for its QSL confirmations.
//!
//! Club Log needs an API key for each program that uses it, issued by its
//! helpdesk, and an application password from the account's settings.

use crate::import::Record;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const BASE: &str = "https://clublog.org";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ClubLogConfig {
    /// Send each contact to Club Log as it's logged.
    pub realtime: bool,
    pub email: String,
    /// An application password from Club Log's settings, not the account password.
    pub password: String,
    /// The log's callsign on Club Log.
    pub callsign: String,
    pub api_key: String,
}

impl ClubLogConfig {
    /// Whether everything Club Log needs is filled in.
    pub fn ready(&self) -> bool {
        self.check().is_ok()
    }

    fn check(&self) -> Result<(), String> {
        let missing: Vec<&str> = [
            ("email", &self.email),
            ("application password", &self.password),
            ("callsign", &self.callsign),
        ]
        .into_iter()
        .filter(|(_, v)| v.trim().is_empty())
        .map(|(name, _)| name)
        .collect();
        if !missing.is_empty() {
            return Err(format!("Enter your Club Log {}", missing.join(", ")));
        }
        if self.api_key.trim().is_empty() {
            return Err("Club Log needs an API key issued to QSOXchange, which it doesn't have yet. \
                        Use Import confirmations file… with a log downloaded from clublog.org instead"
                .into());
        }
        Ok(())
    }

    fn fields(&self) -> [(&'static str, String); 3] {
        [
            ("email", self.email.trim().to_string()),
            ("password", self.password.clone()),
            ("api", self.api_key.trim().to_string()),
        ]
    }
}

fn client() -> reqwest::Client {
    reqwest::Client::new()
}

/// Club Log's reply as an error, for anything but success.
async fn checked(resp: reqwest::Response) -> Result<String, String> {
    let status = resp.status();
    let text = resp.text().await.map_err(|e| format!("Club Log: {e}"))?;
    if status.is_success() {
        return Ok(text);
    }
    // Club Log's errors are often a whole HTML page: keep only short plain text.
    let detail = text.trim();
    let detail = if detail.contains('<') || detail.len() > 120 { "" } else { detail };
    Err(match status.as_u16() {
        403 => "Club Log refused the login: it needs an API key issued to QSOXchange, plus your email and application password".into(),
        _ if detail.is_empty() => format!("Club Log: {status}"),
        _ => format!("Club Log: {status} {detail}"),
    })
}

/// Send one contact, as an ADIF record. A contact Club Log already has is fine.
pub async fn send_qso(cfg: &ClubLogConfig, adif_record: &str) -> Result<(), String> {
    cfg.check()?;
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    let fields = cfg.fields();
    for (k, v) in &fields {
        pairs.push((k, v));
    }
    pairs.push(("callsign", cfg.callsign.trim()));
    pairs.push(("adif", adif_record));
    let resp = client()
        .post(format!("{BASE}/realtime.php"))
        .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(crate::qrz::form(&pairs))
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| format!("Club Log: {e}"))?;
    checked(resp).await.map(|_| ())
}

/// Send a whole ADIF file. Club Log adds it to the log it has, skipping
/// contacts it already holds, and processes it in the background.
pub async fn send_log(cfg: &ClubLogConfig, adif: String) -> Result<String, String> {
    cfg.check()?;
    let mut form = reqwest::multipart::Form::new()
        .text("callsign", cfg.callsign.trim().to_string())
        .text("clear", "0");
    for (k, v) in cfg.fields() {
        form = form.text(k, v);
    }
    let file = reqwest::multipart::Part::text(adif)
        .file_name("qsoxchange.adi")
        .mime_str("text/plain")
        .map_err(|e| e.to_string())?;
    let resp = client()
        .post(format!("{BASE}/putlogs.php"))
        .multipart(form.part("file", file))
        .timeout(Duration::from_secs(300))
        .send()
        .await
        .map_err(|e| format!("Club Log: {e}"))?;
    let reply = checked(resp).await?;
    Ok(if reply.trim().is_empty() { "Club Log accepted the log".into() } else { reply.trim().to_string() })
}

/// The log Club Log holds for the callsign, with its QSL and LoTW status.
pub async fn fetch_log(cfg: &ClubLogConfig) -> Result<Vec<Record>, String> {
    cfg.check()?;
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    let fields = cfg.fields();
    for (k, v) in &fields {
        pairs.push((k, v));
    }
    pairs.push(("call", cfg.callsign.trim()));
    let resp = client()
        .post(format!("{BASE}/getadif.php"))
        .header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(crate::qrz::form(&pairs))
        .timeout(Duration::from_secs(300))
        .send()
        .await
        .map_err(|e| format!("Club Log: {e}"))?;
    let text = checked(resp).await?;
    Ok(crate::import::parse(text.as_bytes()))
}
