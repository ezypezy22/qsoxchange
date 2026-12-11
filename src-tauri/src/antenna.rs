//! Antenna control: an UltraBeam antenna's RCU-06 controller on its USB port (a serial port at 19200, 8N1).
//!
//! The controller answers packets: STX (F5), a sequence number, a command, its data, a checksum, ETX (FA).
//! An STX, ETX or DLE (F6) between them is sent as a DLE and the byte without its top bit. The checksum
//! starts at 55 and, for each byte from the sequence number on, is XORed with it and then incremented;
//! counted the same way over a whole packet, checksum included, it comes to 1. The reply has the same
//! sequence number, and a result (0 done, 1 unknown command, 2 bad value, 3 failed) in place of the command.
//! A sequence number with its top bit set isn't done twice: a retry after a lost reply is only answered.
//!
//! Commands used here: 1 status, 2 retract the elements, 3 go to a frequency (kHz, low byte first) with a
//! direction (0 normal, 1 180°, 2 both ways), and 10 how far the elements have to move.

use crate::commands::AppState;
use crate::lock::LockExt;
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const STATUS_EVENT: &str = "antenna-status";

const STX: u8 = 0xF5;
const ETX: u8 = 0xFA;
const DLE: u8 = 0xF6;

const CMD_STATUS: u8 = 1;
const CMD_RETRACT: u8 = 2;
const CMD_FREQUENCY: u8 = 3;
const CMD_PROGRESS: u8 = 10;

/// How long an answer is waited for, and how many times a packet is sent before giving up.
const REPLY_WAIT: Duration = Duration::from_millis(1500);
const TRIES: usize = 3;
/// How often the controller is asked how it is: more often while the elements move.
const POLL: Duration = Duration::from_millis(1000);
const POLL_MOVING: Duration = Duration::from_millis(400);
/// The radio must stay on a frequency this long before the antenna follows it, so tuning across a band
/// doesn't drive the motors back and forth.
const SETTLE: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AntennaKind {
    #[default]
    None,
    /// An UltraBeam RCU-06 controller on a USB or serial port.
    Ultrabeam,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AntennaConfig {
    pub kind: AntennaKind,
    pub serial_port: String,
    /// Tune the antenna to the radio's frequency when the radio settles on a new one.
    pub follow: bool,
    /// How far (kHz) the radio must be from where the antenna is tuned before it follows.
    pub step_khz: u32,
}

impl Default for AntennaConfig {
    fn default() -> Self {
        AntennaConfig { kind: AntennaKind::None, serial_port: String::new(), follow: true, step_khz: 25 }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct AntennaStatus {
    /// An antenna controller is set up (connected or not): the window shows its controls.
    pub set_up: bool,
    pub connected: bool,
    /// The controller's firmware, as "4.42".
    pub firmware: Option<String>,
    /// The frequency the antenna is tuned for, in kHz; 0 when the elements are retracted.
    pub freq_khz: Option<u32>,
    /// 0 normal, 1 turned round (180°), 2 both ways.
    pub direction: Option<u8>,
    /// The elements are moving.
    pub moving: bool,
    /// How far through the move, 0 to 100, while moving.
    pub progress: Option<u8>,
    /// The range it can tune, in MHz.
    pub min_mhz: Option<u8>,
    pub max_mhz: Option<u8>,
    /// The controller is switched to its "off" state, or is in one of its own setup screens.
    pub off: bool,
    pub busy_setup: bool,
    /// Why it isn't connected, or why the last command didn't work.
    pub error: Option<String>,
}

// ── Packets ─────────────────────────────────────────────────────────────────

fn quote(out: &mut Vec<u8>, b: u8) {
    if b == STX || b == ETX || b == DLE {
        out.push(DLE);
        out.push(b & 0x7F);
    } else {
        out.push(b);
    }
}

/// A packet to send: sequence number, command, data, checksum, framed and quoted.
fn encode(seq: u8, com: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![STX];
    let mut chk: u8 = 0x55;
    for &b in [seq, com].iter().chain(data) {
        chk = (chk ^ b).wrapping_add(1);
        quote(&mut out, b);
    }
    quote(&mut out, chk);
    out.push(ETX);
    out
}

/// Picks packets out of the bytes as they arrive. Each is its sequence number, result code and data.
#[derive(Default)]
struct Decoder {
    open: bool,
    dle: bool,
    chk: u8,
    buf: Vec<u8>,
}

/// More than any reply is: anything longer is noise.
const MAX_PACKET: usize = 256;

impl Decoder {
    fn push(&mut self, b: u8) -> Option<(u8, u8, Vec<u8>)> {
        match b {
            STX => {
                self.open = true;
                self.dle = false;
                self.chk = 0x55;
                self.buf.clear();
            }
            ETX => {
                let good = self.open && self.chk == 1 && self.buf.len() >= 3;
                self.open = false;
                if good {
                    // The last byte is the checksum.
                    let data = self.buf[2..self.buf.len() - 1].to_vec();
                    return Some((self.buf[0], self.buf[1], data));
                }
            }
            _ if !self.open => {}
            DLE => self.dle = true,
            _ => {
                let b = if std::mem::take(&mut self.dle) { b | 0x80 } else { b };
                self.chk = (self.chk ^ b).wrapping_add(1);
                self.buf.push(b);
                if self.buf.len() > MAX_PACKET {
                    self.open = false;
                }
            }
        }
        None
    }
}

/// What the status command says.
#[derive(Debug, Clone, PartialEq)]
struct Report {
    firmware: String,
    /// 0 when working normally, else one of the controller's own setup screens.
    operation: u8,
    freq_khz: u32,
    direction: u8,
    off: bool,
    moving: bool,
    min_mhz: u8,
    max_mhz: u8,
}

fn parse_status(d: &[u8]) -> Option<Report> {
    if d.len() < 12 {
        return None;
    }
    Some(Report {
        firmware: format!("{}.{:02}", d[1], d[0]),
        operation: d[2],
        freq_khz: u32::from(d[3]) | u32::from(d[4]) << 8,
        direction: d[6] & 0x0F,
        off: d[7] & 0x02 != 0,
        moving: d[9] != 0,
        min_mhz: d[10],
        max_mhz: d[11],
    })
}

/// How far through a move (0 to 100), or None when nothing is moving.
fn parse_progress(d: &[u8]) -> Option<u8> {
    if d.len() < 4 {
        return None;
    }
    let total = u16::from(d[0]) | u16::from(d[1]) << 8;
    let done = u16::from(d[2]) | u16::from(d[3]) << 8;
    (total != 0).then(|| (done.min(60) * 100 / 60) as u8)
}

/// A command's data asking for a frequency and direction.
fn frequency_data(khz: u32, direction: u8) -> [u8; 3] {
    [(khz & 0xFF) as u8, (khz >> 8 & 0xFF) as u8, direction]
}

fn result_text(code: u8) -> &'static str {
    match code {
        1 => "the controller doesn't know that command (update its firmware?)",
        2 => "the controller can't do that: outside the antenna's range",
        3 => "the controller couldn't do it",
        _ => "the controller answered with an unknown code",
    }
}

// ── The controller ──────────────────────────────────────────────────────────

struct Rcu {
    port: Box<dyn serialport::SerialPort>,
    name: String,
    seq: u8,
    decoder: Decoder,
}

impl Rcu {
    fn open(name: &str) -> Result<Self, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Choose the UltraBeam controller's port in Antenna…".into());
        }
        let port = serialport::new(name, 19200)
            .data_bits(serialport::DataBits::Eight)
            .stop_bits(serialport::StopBits::One)
            .parity(serialport::Parity::None)
            .flow_control(serialport::FlowControl::None)
            .timeout(Duration::from_millis(100))
            .open()
            .map_err(|e| format!("UltraBeam controller on {name}: {e}"))?;
        Ok(Rcu { port, name: name.into(), seq: 0, decoder: Decoder::default() })
    }

    /// Send a command and wait for its answer; tried a few times. A command that moves the antenna is
    /// sent so the controller won't do it twice if only the answer was lost.
    fn ask(&mut self, com: u8, data: &[u8]) -> Result<Vec<u8>, String> {
        self.seq = (self.seq + 1) & 0x7F;
        let seq = if com == CMD_RETRACT || com == CMD_FREQUENCY { self.seq | 0x80 } else { self.seq };
        let packet = encode(seq, com, data);
        for _ in 0..TRIES {
            let _ = self.port.clear(serialport::ClearBuffer::Input);
            self.decoder = Decoder::default();
            self.port.write_all(&packet).map_err(|e| format!("{}: {e}", self.name))?;
            let deadline = Instant::now() + REPLY_WAIT;
            let mut buf = [0u8; 64];
            while Instant::now() < deadline {
                match self.port.read(&mut buf) {
                    Ok(n) => {
                        for &b in &buf[..n] {
                            if let Some((s, code, data)) = self.decoder.push(b) {
                                if s != seq {
                                    continue;
                                }
                                return if code == 0 { Ok(data) } else { Err(result_text(code).into()) };
                            }
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(e) => return Err(format!("{}: {e}", self.name)),
                }
            }
        }
        Err(format!("The UltraBeam controller on {} didn't answer; is it switched on?", self.name))
    }
}

enum Command {
    /// Go to a frequency (kHz), in a direction (or the one it's in).
    Tune(u32, Option<u8>),
    Direction(u8),
    Retract,
}

fn publish(app: &AppHandle, shared: &Mutex<AntennaStatus>, status: AntennaStatus) {
    let mut cur = shared.guard();
    if *cur != status {
        *cur = status.clone();
        let _ = app.emit(STATUS_EVENT, status);
    }
}

fn update(app: &AppHandle, shared: &Mutex<AntennaStatus>, f: impl FnOnce(&mut AntennaStatus)) {
    let mut status = shared.guard().clone();
    f(&mut status);
    publish(app, shared, status);
}

/// The radio's frequency being followed: since when it's been there, and whether it's been sent (or
/// refused), so it's sent once until the radio moves.
#[derive(Default)]
struct Follow {
    khz: u32,
    since: Option<Instant>,
    sent: bool,
}

/// Talk to the controller until the connection is closed (the sender dropped). Runs on its own thread:
/// serial ports block.
fn run(app: AppHandle, cfg: AntennaConfig, shared: Arc<Mutex<AntennaStatus>>, inbox: mpsc::Receiver<Command>) {
    let rig = app.state::<AppState>().rig.clone();
    loop {
        let error = match Rcu::open(&cfg.serial_port) {
            Ok(mut rcu) => {
                // Commands asked for while it wasn't connected are out of date now.
                while inbox.try_recv().is_ok() {}
                let mut follow = Follow::default();
                loop {
                    let wait = if shared.guard().moving { POLL_MOVING } else { POLL };
                    match inbox.recv_timeout(wait) {
                        Ok(cmd) => {
                            update(&app, &shared, |s| s.error = None);
                            let now = shared.guard().clone();
                            let dir_now = now.direction.unwrap_or(0);
                            let result = match cmd {
                                Command::Tune(khz, dir) => rcu.ask(CMD_FREQUENCY, &frequency_data(khz, dir.unwrap_or(dir_now))),
                                Command::Direction(dir) => {
                                    // Where it's tuned now; or, retracted, where the radio is.
                                    let khz = now.freq_khz.filter(|&k| k > 0).or_else(|| radio_khz(&rig));
                                    match khz {
                                        Some(khz) => rcu.ask(CMD_FREQUENCY, &frequency_data(khz, dir)),
                                        None => Err("The antenna is retracted: tune it to a frequency first".into()),
                                    }
                                }
                                Command::Retract => rcu.ask(CMD_RETRACT, &[]),
                            };
                            if let Err(e) = result {
                                update(&app, &shared, |s| s.error = Some(e));
                            }
                        }
                        Err(RecvTimeoutError::Disconnected) => return,
                        Err(RecvTimeoutError::Timeout) => {}
                    }
                    let report = match rcu.ask(CMD_STATUS, &[]) {
                        Ok(d) => match parse_status(&d) {
                            Some(r) => r,
                            None => break "The UltraBeam controller's status was too short: update its firmware?".to_string(),
                        },
                        Err(e) => break e,
                    };
                    let progress = if report.moving { rcu.ask(CMD_PROGRESS, &[]).ok().and_then(|d| parse_progress(&d)) } else { None };
                    update(&app, &shared, |s| {
                        s.connected = true;
                        s.firmware = Some(report.firmware.clone());
                        s.freq_khz = Some(report.freq_khz);
                        s.direction = Some(report.direction);
                        s.moving = report.moving;
                        s.progress = progress;
                        s.min_mhz = Some(report.min_mhz);
                        s.max_mhz = Some(report.max_mhz);
                        s.off = report.off;
                        s.busy_setup = report.operation != 0;
                    });
                    if cfg.follow && !report.moving && !report.off && report.operation == 0 {
                        follow_radio(&app, &shared, &mut rcu, &rig, &cfg, &report, &mut follow);
                    }
                }
            }
            Err(e) => e,
        };
        publish(&app, &shared, AntennaStatus { set_up: true, error: Some(error), ..Default::default() });
        // Wait before trying again; a closed connection ends it.
        match inbox.recv_timeout(Duration::from_secs(3)) {
            Err(RecvTimeoutError::Disconnected) => return,
            _ => while inbox.try_recv().is_ok() {},
        }
    }
}

/// The radio's frequency in kHz, when it's connected.
fn radio_khz(rig: &crate::rig::Rig) -> Option<u32> {
    let s = rig.status();
    if !s.connected {
        return None;
    }
    s.freq_hz.map(|hz| ((hz + 500) / 1000) as u32)
}

/// Send the radio's frequency to the antenna once the radio has stayed there a moment, if it's far enough
/// from where the antenna is tuned and within what the antenna can do.
fn follow_radio(
    app: &AppHandle,
    shared: &Mutex<AntennaStatus>,
    rcu: &mut Rcu,
    rig: &crate::rig::Rig,
    cfg: &AntennaConfig,
    report: &Report,
    follow: &mut Follow,
) {
    let Some(khz) = radio_khz(rig) else {
        *follow = Follow::default();
        return;
    };
    if khz != follow.khz {
        *follow = Follow { khz, since: Some(Instant::now()), sent: false };
        return;
    }
    if !follow.since.is_some_and(|t| t.elapsed() >= SETTLE) {
        return;
    }
    let in_range = khz >= u32::from(report.min_mhz) * 1000 && khz <= u32::from(report.max_mhz) * 1000 + 999;
    let far = report.freq_khz == 0 || khz.abs_diff(report.freq_khz) >= cfg.step_khz.max(1);
    if !in_range || !far || follow.sent {
        return;
    }
    follow.sent = true;
    let result = rcu.ask(CMD_FREQUENCY, &frequency_data(khz, report.direction));
    update(app, shared, |s| s.error = result.err());
}

#[derive(Default)]
pub struct Antenna {
    status: Arc<Mutex<AntennaStatus>>,
    outbox: Mutex<Option<mpsc::Sender<Command>>>,
}

impl Antenna {
    /// Connect as `cfg` says, in place of any connection already.
    pub fn start(&self, app: AppHandle, cfg: AntennaConfig) {
        // Dropping the sender ends the last connection's thread.
        *self.outbox.guard() = None;
        if cfg.kind == AntennaKind::None {
            publish(&app, &self.status, AntennaStatus::default());
            return;
        }
        let (tx, rx) = mpsc::channel();
        *self.outbox.guard() = Some(tx);
        publish(&app, &self.status, AntennaStatus { set_up: true, ..Default::default() });
        let shared = self.status.clone();
        std::thread::spawn(move || run(app, cfg, shared, rx));
    }

    fn send(&self, cmd: Command) -> Result<(), String> {
        let status = self.status.guard().clone();
        if !status.set_up {
            return Err("No antenna controller is set up: choose one in Antenna…".into());
        }
        if !status.connected {
            return Err(status.error.unwrap_or_else(|| "The antenna controller isn't connected yet".into()));
        }
        let tx = self.outbox.guard().clone().ok_or("The antenna controller isn't connected")?;
        tx.send(cmd).map_err(|_| "The antenna controller's connection has closed".to_string())
    }

    pub fn tune(&self, khz: u32, direction: Option<u8>) -> Result<(), String> {
        if !(1000..=60000).contains(&khz) {
            return Err("That frequency is outside what an UltraBeam tunes".into());
        }
        self.send(Command::Tune(khz, direction.filter(|&d| d <= 2)))
    }

    pub fn direction(&self, direction: u8) -> Result<(), String> {
        if direction > 2 {
            return Err("The direction is 0 (normal), 1 (180°) or 2 (both ways)".into());
        }
        self.send(Command::Direction(direction))
    }

    pub fn retract(&self) -> Result<(), String> {
        self.send(Command::Retract)
    }

    pub fn status(&self) -> AntennaStatus {
        self.status.guard().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(bytes: &[u8]) -> Vec<(u8, u8, Vec<u8>)> {
        let mut d = Decoder::default();
        bytes.iter().filter_map(|&b| d.push(b)).collect()
    }

    #[test]
    fn a_packet_reads_back() {
        let p = encode(5, CMD_FREQUENCY, &frequency_data(14_025, 1));
        assert_eq!((p[0], *p.last().unwrap()), (STX, ETX));
        assert_eq!(decode(&p), vec![(5, CMD_FREQUENCY, vec![0xC9, 0x36, 1])]);
    }

    #[test]
    fn framing_bytes_are_quoted() {
        // 245 (STX) as data goes as DLE 117, and comes back as 245.
        let p = encode(0x80 | 0x75, 0xF6, &[STX, ETX, DLE, 0x00]);
        assert!(p[1..p.len() - 1].iter().all(|&b| b != STX && b != ETX));
        assert_eq!(decode(&p), vec![(0xF5, 0xF6, vec![STX, ETX, DLE, 0x00])]);
    }

    #[test]
    fn a_bad_checksum_or_broken_packet_is_dropped() {
        let mut p = encode(1, CMD_STATUS, &[]);
        let n = p.len();
        p[n - 2] ^= 0x01;
        assert!(decode(&p).is_empty());
        // A packet cut off by a new STX: only the second counts.
        let mut two = encode(1, CMD_STATUS, &[1, 2]);
        two.truncate(3);
        two.extend(encode(2, 0, &[7]));
        assert_eq!(decode(&two), vec![(2, 0, vec![7])]);
        // Too short to be one.
        assert!(decode(&[STX, 0x01, ETX]).is_empty());
    }

    #[test]
    fn reads_the_status() {
        // Firmware 4.42, normal, 14.025 MHz (0x36C9), band 3, 180°, on, the first motor moving, 6 to 54 MHz.
        let r = parse_status(&[42, 4, 0, 0xC9, 0x36, 3, 0x01, 0, 0, 0x01, 6, 54, 99]).unwrap();
        assert_eq!(
            r,
            Report { firmware: "4.42".into(), operation: 0, freq_khz: 14_025, direction: 1, off: false, moving: true, min_mhz: 6, max_mhz: 54 }
        );
        assert!(parse_status(&[0, 0, 0, 0, 0, 0, 0, 0x02, 0, 0, 7, 54]).unwrap().off);
        assert_eq!(parse_status(&[1, 2, 3]), None);
    }

    #[test]
    fn reads_the_progress() {
        assert_eq!(parse_progress(&[0, 0, 0, 0]), None);
        assert_eq!(parse_progress(&[0x10, 0x01, 30, 0]), Some(50));
        assert_eq!(parse_progress(&[1, 0, 60, 0]), Some(100));
    }

    #[test]
    fn settings_read_back() {
        let cfg: AntennaConfig = serde_json::from_str(r#"{"kind":"ultrabeam","serial_port":"COM5"}"#).unwrap();
        assert_eq!((cfg.kind, cfg.serial_port.as_str(), cfg.follow, cfg.step_khz), (AntennaKind::Ultrabeam, "COM5", true, 25));
    }
}
