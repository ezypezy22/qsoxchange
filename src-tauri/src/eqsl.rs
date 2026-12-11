//! eQSL.cc: sending contacts (its ADIF upload) and fetching the eQSLs others have sent you (its inbox).
//!
//! eQSL has no API keys: each request carries the eQSL username and password, as eQSL's own pages for
//! programs describe (ImportADIF.cfm, DownloadInBox.cfm). Its replies are web pages, read here for their
//! "Result:", "Warning:" and "Error:" lines and the inbox file's link. A failed request's address is never
//! shown: it holds the password.

use crate::import::Record;
use crate::model::Qso;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const SITE: &str = "https://www.eqsl.cc";
const PAGES: &str = "https://www.eqsl.cc/qslcard/";
/// Contacts in one upload: eQSL reads each file whole, and a big one can time out.
pub const BATCH: usize = 250;

/// eQSL's mark on an inbox record that the sender's account is Authenticity Guaranteed. Kept with the contact.
pub const AG_FIELD: &str = "APP_EQSL_AG";
/// The ADIF field that tells eQSL which of the account's QTHs a contact was made from.
pub const QTH_FIELD: &str = "APP_EQSL_QTH_NICKNAME";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct EqslConfig {
    /// The eQSL.cc username: usually the callsign.
    pub username: String,
    /// The eQSL.cc password.
    pub password: String,
    /// Which of the account's QTHs (locations) contacts are from: needed when it has more than one.
    pub qth_nickname: String,
    /// Send each contact to eQSL as it's logged.
    pub realtime: bool,
}

impl EqslConfig {
    fn check(&self) -> Result<(), String> {
        if self.username.trim().is_empty() {
            return Err("Enter your eQSL.cc username (usually your callsign) in Settings › eQSL".into());
        }
        if self.password.is_empty() {
            return Err("Enter your eQSL.cc password in Settings › eQSL".into());
        }
        Ok(())
    }

    /// Whether everything eQSL needs is filled in.
    pub fn ready(&self) -> bool {
        self.check().is_ok()
    }

    fn user(&self) -> String {
        self.username.trim().to_ascii_uppercase()
    }
}

fn client(timeout: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(crate::commands::qrz_agent())
        .timeout(timeout)
        .build()
        .map_err(|e| format!("eQSL: {}", e.without_url()))
}

/// Whether this contact has been sent to eQSL.
pub fn was_sent(q: &Qso) -> bool {
    q.details.eqsl_sent.eq_ignore_ascii_case("Y")
}

/// Mark a contact as sent to eQSL, today.
pub fn mark_sent(q: &mut Qso) {
    q.details.eqsl_sent = "Y".into();
    q.details.adif.insert("EQSL_QSLSDATE".into(), chrono::Utc::now().format("%Y%m%d").to_string());
}

/// Whether eQSL says the station that sent this contact's eQSL is Authenticity Guaranteed.
pub fn is_ag(q: &Qso) -> bool {
    q.details.adif.get(AG_FIELD).is_some_and(|v| v.eq_ignore_ascii_case("Y"))
}

/// A reply page as plain lines of text: tags dropped, each <BR>, <P> or <LI> a new line.
fn page_lines(html: &str) -> Vec<String> {
    let mut text = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        text.push_str(&rest[..open]);
        let Some(close) = rest[open..].find('>') else {
            rest = "";
            break;
        };
        let tag = rest[open + 1..open + close].trim_start_matches('/').to_ascii_lowercase();
        if ["br", "p", "li", "tr", "div", "h1", "h2", "h3"].iter().any(|t| tag == *t || tag.starts_with(&format!("{t} "))) {
            text.push('\n');
        }
        rest = &rest[open + close + 1..];
    }
    text.push_str(rest);
    text.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect()
}

/// eQSL's "Error:" line, if the page has one: what it says, without the label.
fn error_in(lines: &[String]) -> Option<String> {
    lines.iter().find_map(|l| {
        let i = l.to_ascii_lowercase().find("error:")?;
        Some(l[i + 6..].trim().to_string()).filter(|s| !s.is_empty())
    })
}

/// A sentence for eQSL's error: the usual ones in plain words.
fn explain(error: &str) -> String {
    let e = error.to_ascii_lowercase();
    if e.contains("password") || e.contains("no match on eqsl_user") || e.contains("no such username") {
        "eQSL didn't accept the username and password: check them in Settings › eQSL".into()
    } else if e.contains("qth") || e.contains("nickname") {
        format!("eQSL: {error}. If your eQSL account has more than one QTH, enter its nickname in Settings › eQSL")
    } else {
        format!("eQSL: {error}")
    }
}

/// What an upload did: eQSL's "Result:" line, and the contacts it turned down.
#[derive(Debug, Default, PartialEq)]
pub struct Uploaded {
    pub added: usize,
    pub of: usize,
    /// Contacts eQSL already had.
    pub duplicates: usize,
    /// Contacts eQSL turned down for another reason: (call, YYYYMMDD) and why.
    pub rejected: Vec<(String, String, String)>,
}

/// Read an upload's reply page.
fn read_upload(html: &str) -> Result<Uploaded, String> {
    let lines = page_lines(html);
    let result = lines.iter().find_map(|l| {
        let i = l.to_ascii_lowercase().find("result:")?;
        let words: Vec<&str> = l[i + 7..].split_whitespace().collect();
        // "Result: 3 out of 4 records added"
        match words.as_slice() {
            [added, "out", "of", of, ..] => Some((added.parse().ok()?, of.parse().ok()?)),
            _ => None,
        }
    });
    let Some((added, of)) = result else {
        if let Some(e) = error_in(&lines) {
            return Err(explain(&e));
        }
        let said: String = lines.join(" ").chars().take(200).collect();
        return Err(format!("eQSL's reply wasn't understood: {said}"));
    };
    let mut up = Uploaded { added, of, ..Default::default() };
    for l in lines.iter().filter(|l| l.to_ascii_lowercase().contains("warning:")) {
        if l.to_ascii_lowercase().contains("duplicate") {
            up.duplicates += 1;
        } else if let Some(r) = rejected_contact(l) {
            up.rejected.push(r);
        }
    }
    Ok(up)
}

/// The contact a warning is about, from eQSL's "Warning: Y=2026 M=12 D=08 VK2ABC 20M SSB Bad record: …".
fn rejected_contact(line: &str) -> Option<(String, String, String)> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let num = |p: &str| words.iter().find_map(|w| w.strip_prefix(p)).and_then(|v| v.parse::<u32>().ok());
    let (y, m, d) = (num("Y=")?, num("M=")?, num("D=")?);
    let at = words.iter().position(|w| w.starts_with("D="))?;
    let call = words.get(at + 1)?.to_ascii_uppercase();
    let why = line.split_once("Bad record:").map_or(line, |(_, w)| w).trim().to_string();
    Some((call, format!("{y:04}{m:02}{d:02}"), why))
}

/// Send an ADIF file (header and records) to eQSL. Contacts it already has are counted, not refused.
pub async fn upload(cfg: &EqslConfig, adif: String) -> Result<Uploaded, String> {
    cfg.check()?;
    let file = reqwest::multipart::Part::text(adif)
        .file_name("qsoxchange.adi")
        .mime_str("text/plain")
        .map_err(|e| format!("eQSL: {e}"))?;
    let form = reqwest::multipart::Form::new()
        .text("EQSL_USER", cfg.user())
        .text("EQSL_PSWD", cfg.password.clone())
        .part("Filename", file);
    let reply = client(Duration::from_secs(120))?
        .post(format!("{PAGES}ImportADIF.cfm"))
        .multipart(form)
        .send()
        .await
        .map_err(|e| format!("eQSL: {}", e.without_url()))?;
    let status = reply.status().as_u16();
    let body = reply.text().await.map_err(|e| format!("eQSL: {}", e.without_url()))?;
    if !(200..300).contains(&status) {
        return Err(format!("eQSL: error {status}"));
    }
    read_upload(&body)
}

/// The inbox file's address on a DownloadInBox reply page, or what the page says instead.
fn inbox_link(html: &str) -> Result<Option<String>, String> {
    let lower = html.to_ascii_lowercase();
    let mut from = 0;
    while let Some(i) = lower[from..].find("href=") {
        let start = from + i + 5;
        let quote = html[start..].chars().next();
        let (value_start, end) = match quote {
            Some(q @ ('"' | '\'')) => (start + 1, html[start + 1..].find(q).map(|e| start + 1 + e)),
            _ => (start, html[start..].find(|c: char| c.is_whitespace() || c == '>').map(|e| start + e)),
        };
        let Some(end) = end else { break };
        let link = html[value_start..end].trim();
        if link.to_ascii_lowercase().ends_with(".adi") {
            let url = if link.starts_with("http") {
                link.to_string()
            } else if let Some(path) = link.strip_prefix('/') {
                format!("{SITE}/{path}")
            } else if let Some(path) = link.strip_prefix("../") {
                format!("{SITE}/{path}")
            } else {
                format!("{PAGES}{link}")
            };
            return Ok(Some(url));
        }
        from = end;
    }
    let lines = page_lines(html);
    if let Some(e) = error_in(&lines) {
        return Err(explain(&e));
    }
    let text = lines.join(" ").to_ascii_lowercase();
    if text.contains("no log entries") || text.contains("no qsls") || text.contains("nothing") {
        return Ok(None);
    }
    let said: String = lines.join(" ").chars().take(200).collect();
    Err(format!("eQSL's reply wasn't understood: {said}"))
}

/// An inbox record as a confirmation: what the contact was, that eQSL confirms it, and whether AG.
fn as_confirmation(rec: &Record) -> Record {
    let mut out = Record::new();
    for k in ["CALL", "QSO_DATE", "TIME_ON", "BAND", "FREQ", "MODE"] {
        if let Some(v) = rec.get(k) {
            out.insert(k.into(), v.clone());
        }
    }
    out.insert("EQSL_QSL_RCVD".into(), "Y".into());
    if rec.get(AG_FIELD).is_some_and(|v| v.eq_ignore_ascii_case("Y")) {
        out.insert(AG_FIELD.into(), "Y".into());
    }
    out
}

/// The eQSLs sent to you, received by eQSL since `since` (YYYYMMDD), or all of them, as confirmations.
pub async fn fetch_inbox(
    cfg: &EqslConfig,
    since: Option<&str>,
    progress: &(dyn Fn(String) + Send + Sync),
) -> Result<Vec<Record>, String> {
    cfg.check()?;
    let http = client(Duration::from_secs(300))?;
    let mut query = vec![("UserName", cfg.user()), ("Password", cfg.password.clone())];
    if !cfg.qth_nickname.trim().is_empty() {
        query.push(("QTHNickname", cfg.qth_nickname.trim().to_string()));
    }
    if let Some(s) = since {
        query.push(("RcvdSince", s.to_string()));
    }
    progress("Asking eQSL for your inbox…".into());
    let page = http
        .get(format!("{PAGES}DownloadInBox.cfm"))
        .query(&query)
        .send()
        .await
        .map_err(|e| format!("eQSL: {}", e.without_url()))?
        .text()
        .await
        .map_err(|e| format!("eQSL: {}", e.without_url()))?;
    let Some(url) = inbox_link(&page)? else {
        return Ok(Vec::new());
    };
    progress("Downloading the inbox file…".into());
    let bytes = http
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("eQSL: {}", e.without_url()))?
        .bytes()
        .await
        .map_err(|e| format!("eQSL: {}", e.without_url()))?;
    Ok(crate::import::parse(&bytes).iter().map(as_confirmation).collect())
}

/// Check the username and password by asking for today's inbox: what eQSL says, as a sentence.
pub async fn test(cfg: &EqslConfig) -> Result<String, String> {
    let today = chrono::Utc::now().format("%Y%m%d").to_string();
    let n = fetch_inbox(cfg, Some(&today), &|_| {}).await?.len();
    Ok(format!(
        "Signed in to eQSL as {}{}: {n} {} today",
        cfg.user(),
        if cfg.qth_nickname.trim().is_empty() { String::new() } else { format!(" ({})", cfg.qth_nickname.trim()) },
        if n == 1 { "eQSL" } else { "eQSLs" }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_upload_reply_is_read_for_its_result_and_warnings() {
        let html = "<HTML><BODY>Received: qsoxchange.adi<BR>\
            Warning: Y=2026 M=12 D=08 VK2ABC 20M SSB Bad record: Duplicate<BR>\
            Warning: Y=2026 M=12 D=09 JA1XYZ 40M CW Bad record: Date out of range<BR>\
            Result: 3 out of 5 records added<BR></BODY></HTML>";
        let up = read_upload(html).unwrap();
        assert_eq!((up.added, up.of, up.duplicates), (3, 5, 1));
        assert_eq!(up.rejected, vec![("JA1XYZ".into(), "20261209".into(), "Date out of range".into())]);
    }

    #[test]
    fn an_upload_error_says_what_to_fix() {
        let e = read_upload("<P>Error: No match on eQSL_User/eQSL_Pswd for date 20261208</P>").unwrap_err();
        assert!(e.contains("username and password"), "{e}");
        let e = read_upload("<html>Something else entirely</html>").unwrap_err();
        assert!(e.starts_with("eQSL's reply wasn't understood"), "{e}");
    }

    #[test]
    fn the_inbox_page_gives_its_file_or_says_why_not() {
        let page = r#"<HTML>Your ADIF log file has been built<BR><LI><A HREF="../downloadedfiles/abc123.adi">.ADI file</A></HTML>"#;
        assert_eq!(inbox_link(page).unwrap().as_deref(), Some("https://www.eqsl.cc/downloadedfiles/abc123.adi"));
        assert_eq!(inbox_link(r#"<a href='/x/y.ADI'>"#).unwrap().as_deref(), Some("https://www.eqsl.cc/x/y.ADI"));
        assert_eq!(inbox_link("<HTML>You have no log entries</HTML>").unwrap(), None);
        let e = inbox_link("<HTML>Error: No such Username/Password found</HTML>").unwrap_err();
        assert!(e.contains("username and password"), "{e}");
        let e = inbox_link("<HTML>Error: Multiple QTH nicknames: specify one</HTML>").unwrap_err();
        assert!(e.contains("nickname in Settings"), "{e}");
    }

    #[test]
    fn an_inbox_record_is_an_eqsl_confirmation_and_nothing_else() {
        let rec: Record = [
            ("CALL", "JA1XYZ"),
            ("QSO_DATE", "20261208"),
            ("TIME_ON", "1010"),
            ("BAND", "20M"),
            ("MODE", "SSB"),
            ("QSL_SENT", "Y"),
            ("QSL_SENT_VIA", "E"),
            ("APP_EQSL_AG", "Y"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let c = as_confirmation(&rec);
        assert_eq!(c.get("EQSL_QSL_RCVD").map(String::as_str), Some("Y"));
        assert_eq!(c.get(AG_FIELD).map(String::as_str), Some("Y"));
        assert!(!c.contains_key("QSL_SENT") && !c.contains_key("QSL_RCVD"), "not a paper card");
    }
}
