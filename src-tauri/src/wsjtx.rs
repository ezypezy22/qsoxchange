//! WSJT-X (and JTDX, MSHV) integration: listens for the UDP messages they send, and passes
//! each contact they log on to the page, which logs it as if it had been typed in.
//!
//! The protocol is WSJT-X's NetworkMessage.hpp: Qt `QDataStream` fields, big-endian.

use crate::import::{self, Record};
use crate::lock::LockExt;
use crate::{bands, callsign, geo, modes};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter};

pub const QSO_EVENT: &str = "wsjtx-qso";
pub const STATUS_EVENT: &str = "wsjtx-status";

const MAGIC: u32 = 0xADBC_CBDA;
const HEARTBEAT: u32 = 0;
const CLOSE: u32 = 6;
const LOGGED_ADIF: u32 = 12;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WsjtxConfig {
    pub enabled: bool,
    /// The address WSJT-X sends to (Settings › Reporting › UDP Server): 127.0.0.1 on
    /// the same computer, or a multicast group such as 224.0.0.1 shared with other programs.
    pub address: String,
    pub port: u16,
}

impl Default for WsjtxConfig {
    fn default() -> Self {
        WsjtxConfig {
            enabled: false,
            address: "127.0.0.1".into(),
            port: 2237,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct WsjtxStatus {
    pub listening: bool,
    /// The program last heard from, e.g. "WSJT-X" or "JTDX".
    pub program: Option<String>,
    pub error: Option<String>,
}

/// A contact WSJT-X logged, for the page to log.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WsjtxQso {
    pub time: DateTime<Utc>,
    pub call: String,
    pub band: String,
    /// The ADIF mode as a general log keeps it, e.g. "FT8" or "FT4".
    pub mode: String,
    /// The same as a contest log keeps it: "DG" (or "RY" for RTTY).
    pub contest_mode: String,
    pub freq_khz: Option<f64>,
    pub sent_rst: String,
    pub rcvd_rst: String,
    pub locator: String,
    pub name: String,
    pub comment: String,
    /// What was sent and received in a contest mode (WSJT-X's FT8/FT4 contest exchanges).
    pub sent_exch: String,
    pub rcvd_exch: String,
    pub rcvd_nr: String,
    pub program: String,
}

/// Reads the fields of one datagram in turn.
struct Reader<'a> {
    bytes: &'a [u8],
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        if self.bytes.len() < n {
            return None;
        }
        let (head, rest) = self.bytes.split_at(n);
        self.bytes = rest;
        Some(head)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// A `QByteArray` of UTF-8: its length, or 0xFFFFFFFF for none, then the bytes.
    fn utf8(&mut self) -> Option<String> {
        match self.u32()? {
            0xFFFF_FFFF => Some(String::new()),
            n => self.take(n as usize).map(|b| String::from_utf8_lossy(b).into_owned()),
        }
    }
}

#[derive(Debug, PartialEq)]
enum Message {
    /// A program says it's there; its id names it.
    Heartbeat(String),
    /// A program is closing.
    Closed(String),
    /// A contact was logged: the program, and the contact as an ADIF record.
    Logged(String, String),
    Other,
}

fn decode(datagram: &[u8]) -> Option<Message> {
    let mut r = Reader { bytes: datagram };
    if r.u32()? != MAGIC {
        return None;
    }
    let _schema = r.u32()?;
    let kind = r.u32()?;
    let id = r.utf8()?;
    Some(match kind {
        HEARTBEAT => Message::Heartbeat(id),
        CLOSE => Message::Closed(id),
        LOGGED_ADIF => Message::Logged(id, r.utf8()?),
        _ => Message::Other,
    })
}

fn get(rec: &Record, name: &str) -> String {
    rec.get(name).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// The record in a Logged ADIF message. WSJT-X sends a header before it; without one, the
/// parser is given an empty header so it starts at the record.
fn logged_record(adif: &str) -> Option<Record> {
    let has_header = adif.to_ascii_uppercase().contains("<EOH>");
    let text = if has_header { adif.to_string() } else { format!("<EOH>{adif}") };
    import::parse(text.as_bytes()).into_iter().next()
}

/// The contact in a logged ADIF record, if it has what a contact needs.
fn to_qso(rec: &Record, program: &str) -> Option<WsjtxQso> {
    let call = callsign::normalize(&get(rec, "CALL"));
    if !callsign::is_plausible(&call) {
        return None;
    }
    let time = import::time_of(rec)?;
    let freq_khz = rec.get("FREQ").and_then(|f| f.trim().parse::<f64>().ok()).map(|mhz| mhz * 1000.0);
    let band = rec
        .get("BAND")
        .and_then(|b| bands::by_name(b))
        .or_else(|| freq_khz.and_then(bands::from_khz))?
        .name
        .to_string();
    let mode = modes::from_adif(&get(rec, "MODE"), &get(rec, "SUBMODE"));
    if mode.is_empty() {
        return None;
    }
    Some(WsjtxQso {
        time,
        call,
        band,
        contest_mode: modes::contest(&mode).to_string(),
        mode,
        freq_khz,
        sent_rst: get(rec, "RST_SENT"),
        rcvd_rst: get(rec, "RST_RCVD"),
        locator: geo::normalize_locator(&get(rec, "GRIDSQUARE")),
        name: get(rec, "NAME"),
        comment: get(rec, "COMMENT"),
        sent_exch: get(rec, "STX_STRING"),
        rcvd_exch: get(rec, "SRX_STRING"),
        rcvd_nr: get(rec, "SRX"),
        program: program.to_string(),
    })
}

/// A UDP socket on `port`, joined to the group if `address` is a multicast one. It's
/// shared (address reuse), so other programs can listen to the same multicast group.
fn bind(address: &str, port: u16) -> Result<tokio::net::UdpSocket, String> {
    use socket2::{Domain, Protocol, Socket, Type};
    let ip: Ipv4Addr = address
        .trim()
        .parse()
        .map_err(|_| format!("\"{address}\" isn't an IPv4 address such as 127.0.0.1 or 224.0.0.1"))?;
    let fail = |e: std::io::Error| {
        if e.kind() == std::io::ErrorKind::AddrInUse {
            format!(
                "UDP port {port} is in use by another program (JTAlert, GridTracker or another logger). In WSJT-X, \
                 set the UDP Server to a multicast address such as 224.0.0.1 and use that here, so they can share it"
            )
        } else {
            format!("Can't listen for WSJT-X on UDP port {port}: {e}")
        }
    };
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP)).map_err(fail)?;
    socket.set_reuse_address(true).map_err(fail)?;
    #[cfg(unix)]
    if ip.is_multicast() {
        socket.set_reuse_port(true).map_err(fail)?;
    }
    // A multicast group is received on the port at any address; a unicast one only at its own.
    let local = if ip.is_multicast() { Ipv4Addr::UNSPECIFIED } else { ip };
    socket.bind(&SocketAddr::from((local, port)).into()).map_err(fail)?;
    if ip.is_multicast() {
        socket
            .join_multicast_v4(&ip, &Ipv4Addr::UNSPECIFIED)
            .map_err(|e| format!("Can't join the multicast group {ip}: {e}"))?;
    }
    socket.set_nonblocking(true).map_err(fail)?;
    let std: std::net::UdpSocket = socket.into();
    tokio::net::UdpSocket::from_std(std).map_err(|e| e.to_string())
}

#[derive(Default)]
pub struct Wsjtx {
    task: Mutex<Option<JoinHandle<()>>>,
    status: Arc<Mutex<WsjtxStatus>>,
}

fn publish(app: &AppHandle, shared: &Mutex<WsjtxStatus>, status: WsjtxStatus) {
    let mut cur = shared.guard();
    if *cur != status {
        *cur = status.clone();
        let _ = app.emit(STATUS_EVENT, status);
    }
}

impl Wsjtx {
    /// Listen as `cfg` says, in place of any listening already.
    pub fn start(&self, app: AppHandle, cfg: WsjtxConfig) {
        if let Some(h) = self.task.guard().take() {
            h.abort();
        }
        let shared = self.status.clone();
        if !cfg.enabled {
            publish(&app, &shared, WsjtxStatus::default());
            return;
        }
        let socket = match bind(&cfg.address, cfg.port) {
            Ok(s) => s,
            Err(e) => {
                publish(&app, &shared, WsjtxStatus { error: Some(e), ..Default::default() });
                return;
            }
        };
        publish(&app, &shared, WsjtxStatus { listening: true, ..Default::default() });
        let handle = tauri::async_runtime::spawn(async move {
            let mut buf = vec![0u8; 65_536];
            loop {
                let n = match socket.recv_from(&mut buf).await {
                    Ok((n, _)) => n,
                    Err(e) => {
                        // Windows reports an ICMP "port unreachable" for an earlier send as a
                        // receive error; nothing is wrong with listening.
                        eprintln!("WSJT-X: {e}");
                        continue;
                    }
                };
                let heard = |program: Option<String>| WsjtxStatus { listening: true, program, error: None };
                match decode(&buf[..n]) {
                    Some(Message::Heartbeat(id)) => publish(&app, &shared, heard(Some(id))),
                    Some(Message::Closed(_)) => publish(&app, &shared, heard(None)),
                    Some(Message::Logged(id, adif)) => {
                        match logged_record(&adif).and_then(|r| to_qso(&r, &id)) {
                            Some(q) => {
                                let _ = app.emit(QSO_EVENT, q);
                            }
                            None => eprintln!("WSJT-X: couldn't read the contact it logged: {adif}"),
                        }
                        publish(&app, &shared, heard(Some(id)));
                    }
                    Some(Message::Other) | None => {}
                }
            }
        });
        *self.task.guard() = Some(handle);
    }

    pub fn status(&self) -> WsjtxStatus {
        self.status.guard().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn utf8(out: &mut Vec<u8>, s: &str) {
        out.extend_from_slice(&(s.len() as u32).to_be_bytes());
        out.extend_from_slice(s.as_bytes());
    }

    fn datagram(kind: u32, id: &str, rest: &[&str]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&MAGIC.to_be_bytes());
        out.extend_from_slice(&3u32.to_be_bytes());
        out.extend_from_slice(&kind.to_be_bytes());
        utf8(&mut out, id);
        for s in rest {
            utf8(&mut out, s);
        }
        out
    }

    #[test]
    fn decodes_messages() {
        let mut beat = datagram(HEARTBEAT, "WSJT-X", &[]);
        beat.extend_from_slice(&3u32.to_be_bytes());
        utf8(&mut beat, "2.7.0");
        assert_eq!(decode(&beat), Some(Message::Heartbeat("WSJT-X".into())));
        assert_eq!(decode(&datagram(CLOSE, "JTDX", &[])), Some(Message::Closed("JTDX".into())));
        // Not WSJT-X's, or cut short.
        assert_eq!(decode(b"hello there"), None);
        assert_eq!(decode(&datagram(LOGGED_ADIF, "WSJT-X", &[])[..20]), None);
    }

    #[test]
    fn reads_a_logged_contact() {
        // As WSJT-X sends it: a header line, then the record.
        let adif = "\n<adif_ver:5>3.1.0\n<programid:6>WSJT-X\n<EOH>\n<call:6>JA1ABC <gridsquare:4>PM95 \
                    <mode:4>MFSK <submode:3>FT4 <rst_sent:3>-10 <rst_rcvd:3>-05 <qso_date:8>20261202 \
                    <time_on:6>083015 <qso_date_off:8>20261202 <time_off:6>083115 <band:3>20m \
                    <freq:9>14.081500 <station_callsign:6>VK2YI <my_gridsquare:6>QF56od <EOR>";
        let Some(Message::Logged(id, text)) = decode(&datagram(LOGGED_ADIF, "WSJT-X", &[adif])) else {
            panic!("not decoded");
        };
        let rec = logged_record(&text).unwrap();
        // The header's fields aren't taken as the contact's.
        assert!(!rec.contains_key("PROGRAMID"));
        let q = to_qso(&rec, &id).unwrap();
        assert_eq!(q.call, "JA1ABC");
        assert_eq!(q.time, Utc.with_ymd_and_hms(2026, 12, 2, 8, 30, 15).unwrap());
        assert_eq!((q.band.as_str(), q.mode.as_str(), q.contest_mode.as_str()), ("20m", "FT4", "DG"));
        assert_eq!(q.freq_khz, Some(14081.5));
        assert_eq!((q.sent_rst.as_str(), q.rcvd_rst.as_str(), q.locator.as_str()), ("-10", "-05", "PM95"));
        assert_eq!(q.program, "WSJT-X");
    }

    #[test]
    fn plain_ft8_with_band_from_frequency() {
        // No header this time, as some programs send it.
        let rec = logged_record("<call:5>K1ABC <mode:3>FT8 <qso_date:8>20261202 <time_on:4>0100 <freq:8>7.074000 <EOR>").unwrap();
        let q = to_qso(&rec, "JTDX").unwrap();
        assert_eq!((q.band.as_str(), q.mode.as_str()), ("40m", "FT8"));
    }
}
