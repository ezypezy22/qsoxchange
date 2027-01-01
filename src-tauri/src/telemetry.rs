//! The anonymous check-in: once a day, a little after starting, QSOXchange says to its own server
//! (telemetry-server/) that a copy is in use, and on what. On unless it's turned off (About).
//!
//! What's sent: a random ID this copy made for itself (kept in `checkin.json` beside the settings, and not made from
//! the callsign, the computer or anything in the logs), QSOXchange's version, the operating system and its version,
//! the processor, where this copy came from (GitHub, the Microsoft Store, Android) and the system's language. Nothing
//! else: no callsign, no position, no logs. The server keeps a row a day per ID and no addresses.
//!
//! The server's address isn't written here: the release build is given it (the QSOX_TELEMETRY_URL secret, in
//! release.yml), so a build without it (yours, the tests) sends nothing.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

const TELEMETRY_URL: &str = match option_env!("QSOX_TELEMETRY_URL") {
    Some(url) => url,
    None => "",
};

/// This copy's ID, and the day it last checked in.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    id: String,
    #[serde(default)]
    day: String,
}

#[derive(Debug, Serialize, PartialEq)]
struct CheckIn<'a> {
    id: &'a str,
    version: &'a str,
    os: &'a str,
    os_version: String,
    arch: &'a str,
    source: &'a str,
    lang: String,
}

fn new_id() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("the system's random numbers");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.chars().all(|c| c.is_ascii_hexdigit())
}

/// The operating system's name, as the server knows them.
fn os() -> &'static str {
    match std::env::consts::OS {
        "macos" => "macos",
        "windows" => "windows",
        "android" => "android",
        "ios" => "ios",
        _ => "linux",
    }
}

/// Printable, short, and only what the server takes.
fn tidy(s: &str, max: usize) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric() || " .,-_()/+:".contains(*c)).take(max).collect::<String>().trim().to_string()
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let mut c = std::process::Command::new(cmd);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = c.output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// The system's version: "Windows (10.0.26100)", "macOS 15.2", "Ubuntu 24.04.1 LTS", "Android 15".
fn os_version() -> String {
    let v = match std::env::consts::OS {
        "macos" => run("sw_vers", &["-productVersion"]).map(|v| format!("macOS {v}")),
        "windows" => run("cmd", &["/C", "ver"]).map(|v| v.replace("Microsoft Windows", "Windows").replace("[Version ", "(").replace(']', ")")),
        "android" => run("getprop", &["ro.build.version.release"]).map(|v| format!("Android {v}")),
        _ => std::fs::read_to_string("/etc/os-release").ok().and_then(|t| {
            t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map(|v| v.trim_matches('"').to_string())
        }),
    };
    tidy(&v.unwrap_or_default(), 80)
}

/// "en-AU", from the web view's `navigator.language`: letters, digits and dashes only.
fn lang(l: &str) -> String {
    l.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(16).collect()
}

fn source(s: &str) -> &'static str {
    match s {
        "store" => "store",
        "android" => "android",
        _ if cfg!(debug_assertions) => "dev",
        _ => "github",
    }
}

/// Check in, if this build has a server and today's hasn't been sent. `source` is "store", "android" or "github".
pub async fn check_in(config_dir: &Path, source_name: &str, language: &str) -> Result<bool, String> {
    if TELEMETRY_URL.is_empty() {
        return Ok(false);
    }
    check_in_to(TELEMETRY_URL, config_dir, source_name, language, &chrono::Utc::now().format("%Y-%m-%d").to_string()).await
}

async fn check_in_to(url: &str, config_dir: &Path, source_name: &str, language: &str, today: &str) -> Result<bool, String> {
    let path = config_dir.join("checkin.json");
    let mut kept: Kept = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if !valid_id(&kept.id) {
        kept = Kept { id: new_id(), day: String::new() };
    }
    if kept.day == today {
        return Ok(false);
    }
    let body = CheckIn {
        id: &kept.id,
        version: crate::commands::VERSION,
        os: os(),
        os_version: os_version(),
        arch: std::env::consts::ARCH,
        source: source(source_name),
        lang: lang(language),
    };
    let client = crate::http::builder().timeout(Duration::from_secs(15)).build().map_err(|e| e.to_string())?;
    let r = client.post(url).json(&body).send().await.map_err(|e| crate::http::describe("The check-in", e))?;
    if !r.status().is_success() {
        return Err(format!("The check-in: the server said {}", r.status()));
    }
    kept.day = today.to_string();
    std::fs::write(&path, serde_json::to_string(&kept).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Forget this copy's ID: a new one is made if it's turned on again.
pub fn forget(config_dir: &Path) {
    let _ = std::fs::remove_file(config_dir.join("checkin.json"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_nothing_without_a_server() {
        assert!(option_env!("QSOX_TELEMETRY_URL").is_some() || TELEMETRY_URL.is_empty());
    }

    #[test]
    fn what_is_sent_is_only_what_the_server_takes() {
        assert!(valid_id(&new_id()));
        assert_ne!(new_id(), new_id());
        assert_eq!(lang("en-AU<x>"), "en-AUx");
        assert_eq!(source("store"), "store");
        assert_eq!(source("anything"), if cfg!(debug_assertions) { "dev" } else { "github" });
        assert_eq!(tidy("macOS 15.2 \"x\"", 80), "macOS 15.2 x");
        assert!(!os_version().contains('"'));
    }

    #[tokio::test]
    async fn once_a_day_with_the_same_id() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/checkin", listener.local_addr().unwrap());
        let got = std::thread::spawn(move || {
            let mut bodies = Vec::new();
            for _ in 0..2 {
                let (mut s, _) = listener.accept().unwrap();
                let mut buf = vec![0u8; 8192];
                let mut text = String::new();
                while !text.contains("\r\n\r\n") || !text.trim_end().ends_with('}') {
                    let n = s.read(&mut buf).unwrap();
                    if n == 0 {
                        break;
                    }
                    text.push_str(&String::from_utf8_lossy(&buf[..n]));
                }
                s.write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                bodies.push(text.split("\r\n\r\n").nth(1).unwrap_or("").to_string());
            }
            bodies
        });
        let dir = std::env::temp_dir().join(format!("qsox-checkin-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(check_in_to(&url, &dir, "store", "en-AU", "2027-01-01").await, Ok(true));
        assert_eq!(check_in_to(&url, &dir, "store", "en-AU", "2027-01-01").await, Ok(false), "once a day");
        assert_eq!(check_in_to(&url, &dir, "store", "en-AU", "2027-01-02").await, Ok(true));
        let bodies = got.join().unwrap();
        let a: serde_json::Value = serde_json::from_str(&bodies[0]).unwrap();
        let b: serde_json::Value = serde_json::from_str(&bodies[1]).unwrap();
        assert_eq!(a["id"], b["id"], "the same copy, the same ID");
        assert_eq!((a["source"].as_str(), a["lang"].as_str()), (Some("store"), Some("en-AU")));
        let keys: Vec<_> = a.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys.len(), 7, "nothing more than the seven: {keys:?}");
        forget(&dir);
        assert!(!dir.join("checkin.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
