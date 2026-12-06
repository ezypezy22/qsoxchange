//! ARRL Logbook of The World: contacts uploaded through TQSL (LoTW only takes logs signed with
//! the operator's certificate, which TQSL holds), and confirmations downloaded from LoTW's
//! lotwreport.adi with the operator's LoTW login.

use crate::import::{self, Record};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

const REPORT_URL: &str = "https://lotw.arrl.org/lotwuser/lotwreport.adi";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LotwConfig {
    /// The LoTW login (a callsign); empty uses the station callsign.
    pub callsign: String,
    /// The LoTW website password (not the certificate's).
    pub password: String,
    /// TQSL's Station Location to sign with: it says which callsign and where.
    pub station_location: String,
    /// TQSL itself; empty looks in the usual places.
    pub tqsl_path: String,
    /// Sign and upload each contact with TQSL as it's logged.
    pub realtime: bool,
}

/// TQSL: as set, or where its installers put it, or on the PATH.
pub fn find_tqsl(configured: &str) -> Option<PathBuf> {
    let configured = configured.trim();
    if !configured.is_empty() {
        let p = PathBuf::from(configured);
        return p.is_file().then_some(p);
    }
    let exe = if cfg!(windows) { "tqsl.exe" } else { "tqsl" };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if cfg!(windows) {
        for var in ["ProgramFiles(x86)", "ProgramFiles"] {
            if let Some(dir) = std::env::var_os(var) {
                candidates.push(PathBuf::from(dir).join("TrustedQSL").join(exe));
            }
        }
    } else if cfg!(target_os = "macos") {
        candidates.push(PathBuf::from("/Applications/TrustedQSL/tqsl.app/Contents/MacOS/tqsl"));
        candidates.push(PathBuf::from("/Applications/tqsl.app/Contents/MacOS/tqsl"));
    }
    if let Some(path) = std::env::var_os("PATH") {
        candidates.extend(std::env::split_paths(&path).map(|d| d.join(exe)));
    }
    candidates.extend(["/usr/bin", "/usr/local/bin", "/opt/homebrew/bin"].iter().map(|d| Path::new(d).join(exe)));
    candidates.into_iter().find(|p| p.is_file())
}

/// What TQSL's exit code means, from its documentation; `Ok` when the contacts are on LoTW.
fn tqsl_result(code: i32) -> Result<&'static str, String> {
    match code {
        0 => Ok("uploaded to LoTW"),
        8 => Ok("already on LoTW (nothing new to upload)"),
        9 => Ok("uploaded to LoTW (some were already there)"),
        1 => Err("TQSL: the upload was cancelled".into()),
        2 => Err("LoTW rejected the upload: check the Station Location's callsign and certificate".into()),
        3 => Err("LoTW gave an unexpected answer: try again later".into()),
        4 | 5 => Err("TQSL couldn't sign the log: check its certificate and Station Location (open TQSL to see)".into()),
        6 | 7 => Err("TQSL couldn't read the log file".into()),
        10 => Err("TQSL didn't understand the command: is it TQSL 2.0 or later?".into()),
        11 => Err("TQSL couldn't reach LoTW: check the internet connection".into()),
        n => Err(format!("TQSL stopped with error {n}")),
    }
}

/// Sign the ADIF file at `adif` with `location` and upload it, skipping contacts LoTW already
/// has. Returns what TQSL said.
pub async fn upload(tqsl: &Path, location: &str, adif: &Path) -> Result<&'static str, String> {
    let location = location.trim();
    if location.is_empty() {
        return Err("Enter TQSL's Station Location for this callsign under Settings › LoTW".into());
    }
    let mut cmd = tokio::process::Command::new(tqsl);
    // Batch mode: no date-range question, no messages, sign the contacts not already
    // uploaded, upload, and exit.
    cmd.args(["-x", "-d", "-q", "-u", "-a", "compliant", "-l", location])
        .arg(adif)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    let status = tokio::time::timeout(Duration::from_secs(600), cmd.status())
        .await
        .map_err(|_| "TQSL took more than ten minutes: is it waiting for something? Open TQSL to see".to_string())?
        .map_err(|e| format!("Couldn't run TQSL ({}): {e}", tqsl.display()))?;
    tqsl_result(status.code().unwrap_or(-1))
}

/// LoTW's report of confirmations, as records whose LoTW confirmation is in LOTW_QSL_RCVD
/// (lotwreport.adi puts it in QSL_RCVD, which elsewhere means a card).
fn as_lotw(mut records: Vec<Record>) -> Vec<Record> {
    for r in &mut records {
        if let Some(v) = r.remove("QSL_RCVD") {
            r.insert("LOTW_QSL_RCVD".into(), v);
        }
    }
    records
}

/// The date of the newest confirmation in a report (its header's APP_LoTW_LASTQSL), as
/// YYYY-MM-DD: where the next fetch can start.
fn last_qsl(report: &str) -> Option<String> {
    let header = &report[..report.to_ascii_lowercase().find("<eoh>")?];
    let at = header.to_ascii_lowercase().find("<app_lotw_lastqsl:")?;
    let rest = &header[at + "<app_lotw_lastqsl:".len()..];
    let (len, value) = rest.split_once('>')?;
    let len: usize = len.split(':').next()?.trim().parse().ok()?;
    let date: String = value.chars().take(len).take(10).collect();
    (date.len() == 10 && date.as_bytes()[4] == b'-').then_some(date)
}

/// How long LoTW can go without sending anything (making the report, or between parts of it).
const READ_TIMEOUT: Duration = Duration::from_secs(180);
/// The longest a fetch can take in all.
const WHOLE_TIMEOUT: Duration = Duration::from_secs(20 * 60);

/// A failed fetch, as a sentence: a timeout says what to try.
fn lotw_error(e: reqwest::Error) -> String {
    if e.is_timeout() {
        return format!(
            "LoTW stopped sending for {} minutes, so the fetch gave up. LoTW is often slow: try again later. \
             After one fetch that works, the next ask only for what's new, which is much quicker",
            READ_TIMEOUT.as_secs() / 60
        );
    }
    crate::http::describe("LoTW", e)
}

/// The contacts LoTW has confirmed for `login`: every one, or with `since` (YYYY-MM-DD)
/// only those confirmed since that day. Also the day to ask from next time.
pub async fn fetch_confirmations(
    login: &str,
    password: &str,
    agent: &str,
    since: Option<&str>,
    progress: &(dyn Fn(String) + Send + Sync),
) -> Result<(Vec<Record>, Option<String>), String> {
    let (login, password) = (login.trim(), password.trim());
    if login.is_empty() || password.is_empty() {
        return Err("Enter your LoTW callsign and password under Settings › LoTW".into());
    }
    progress(match since {
        Some(s) => format!("Signing in to LoTW and asking for confirmations since {s}…"),
        None => "Signing in to LoTW and asking for every confirmation…".into(),
    });
    // A first fetch for a big log can take LoTW many minutes to make and send. So there's no limit on the
    // whole of it, only on LoTW going quiet (READ_TIMEOUT), and a far one (WHOLE_TIMEOUT) so it can't hang.
    let client = reqwest::Client::builder()
        .user_agent(agent)
        .connect_timeout(Duration::from_secs(30))
        .read_timeout(READ_TIMEOUT)
        .build()
        .map_err(|e| crate::http::describe("LoTW", e))?;
    let fetch = async {
        let mut response = client
            .get(REPORT_URL)
            .query(&[
                ("login", login),
                ("password", password),
                ("qso_query", "1"),
                ("qso_qsl", "yes"),
                // Not qso_qsldetail: the station details it adds aren't used, and they make the report far bigger.
                ("qso_qslsince", since.unwrap_or("1900-01-01")),
            ])
            .send()
            .await
            .map_err(lotw_error)?;
        // LoTW takes a while to make the report (the wait above), and to send a big one: say how much has come.
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(lotw_error)? {
            body.extend_from_slice(&chunk);
            progress(format!("Downloading the LoTW report: {} KB…", body.len() / 1024));
        }
        Ok::<_, String>(body)
    };
    let body = tokio::time::timeout(WHOLE_TIMEOUT, fetch)
        .await
        .map_err(|_| format!("LoTW took more than {} minutes: try again later", WHOLE_TIMEOUT.as_secs() / 60))??;
    let reply = String::from_utf8_lossy(&body).into_owned();
    // A refused login comes back as a web page, not a report.
    if !reply.to_ascii_lowercase().contains("<eoh>") {
        let lower = reply.to_ascii_lowercase();
        return Err(if lower.contains("password") || lower.contains("username") {
            "LoTW didn't accept the callsign and password: they're the ones for the LoTW website".into()
        } else {
            "LoTW didn't send a report: try again later".into()
        });
    }
    let next = last_qsl(&reply);
    Ok((as_lotw(import::parse(reply.as_bytes())), next))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_confirmations_are_lotw_ones() {
        let report = "ARRL Logbook of the World Status Report\n<PROGRAMID:4>LoTW\n<eoh>\n\
            <CALL:5>JA1AA <BAND:3>20M <MODE:3>FT8 <QSO_DATE:8>20261101 <TIME_ON:6>101500 \
            <QSL_RCVD:1>Y <QSLRDATE:8>20261105 <eor>";
        let r = as_lotw(import::parse(report.as_bytes()));
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].get("LOTW_QSL_RCVD").map(String::as_str), Some("Y"));
        assert!(!r[0].contains_key("QSL_RCVD"));
    }

    #[test]
    fn tqsl_codes() {
        assert!(tqsl_result(0).is_ok());
        assert!(tqsl_result(8).is_ok());
        assert!(tqsl_result(9).is_ok());
        assert!(tqsl_result(2).unwrap_err().contains("rejected"));
        assert!(tqsl_result(42).unwrap_err().contains("42"));
    }

    #[test]
    fn a_set_tqsl_must_be_there() {
        assert_eq!(find_tqsl("/no/such/tqsl"), None);
    }

    #[test]
    fn reads_where_to_start_next_time() {
        let report = "ARRL Logbook of the World Status Report\n<PROGRAMID:4>LoTW\n<APP_LoTW_LASTQSL:19>2026-11-30 08:12:44\n<eoh>\n<CALL:4>W1AW<eor>";
        assert_eq!(last_qsl(report).as_deref(), Some("2026-11-30"));
        assert_eq!(last_qsl("<eoh><CALL:4>W1AW<eor>"), None);
        assert_eq!(last_qsl("no report"), None);
    }
}
