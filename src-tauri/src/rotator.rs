//! Antenna rotator control: through Hamlib's `rotctld` (started here for a controller on a
//! serial or USB port, or one already running), PstRotator over UDP, or a controller that speaks
//! Yaesu's GS-232A on the network (a microHAM ARCO, or a GS-232 behind a serial server).
//!
//! rotctld: https://hamlib.sourceforge.net/html/rotctld.1.html
//! PstRotator: `<PST><AZIMUTH>123</AZIMUTH></PST>` to its UDP port (12000), `<PST>AZ?</PST>`
//! asks where it points, and it answers `AZ:123` to the next port up.

use crate::lock::LockExt;
use crate::rig::hamlib;
use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::mpsc;
use tokio::time::timeout;

pub const STATUS_EVENT: &str = "rotator-status";

const TIMEOUT: Duration = Duration::from_secs(3);
const STARTUP: Duration = Duration::from_secs(10);
/// Close enough to where it was sent: it's got there.
const ARRIVED_DEG: f64 = 3.0;
/// The longest a turn is waited on before it's taken as done (a rotator that stops short).
const TURN_MAX: Duration = Duration::from_secs(150);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RotatorKind {
    #[default]
    None,
    /// A controller on a serial or USB port, through a rotctld started here.
    Hamlib,
    /// A rotctld already running, here or on another computer.
    Rotctld,
    PstRotator,
    /// A controller taking Yaesu GS-232A commands on a TCP port (the microHAM ARCO, set to GS-232A).
    Gs232Tcp,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RotatorConfig {
    pub kind: RotatorKind,
    /// rotctld's, PstRotator's or the GS-232A controller's address and port.
    pub host: String,
    pub port: u16,
    /// Hamlib: the rotator model number, serial port and baud rate (0 for the default).
    pub model: u32,
    pub serial_port: String,
    pub baud: u32,
    /// Hamlib: extra rotctld options, e.g. `--set-conf=min_az=-180`.
    pub rotctld_args: String,
    /// How often to ask where it points, in ms (more often while it's turning).
    pub poll_ms: u64,
}

impl Default for RotatorConfig {
    fn default() -> Self {
        RotatorConfig {
            kind: RotatorKind::None,
            host: "127.0.0.1".into(),
            port: 4533,
            model: 0,
            serial_port: String::new(),
            baud: 0,
            rotctld_args: String::new(),
            poll_ms: 1000,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RotatorStatus {
    /// A rotator is set up (connected or not): the windows show its controls.
    pub set_up: bool,
    pub connected: bool,
    /// Where it points, degrees from north (0 to 360).
    pub azimuth: Option<f64>,
    /// The same as the controller counts it: past 360 on a rotator that overlaps north, below 0 on one that
    /// counts from -180. What a turn that must go one way round (clockwise or not) is worked out from.
    pub raw_azimuth: Option<f64>,
    pub elevation: Option<f64>,
    /// Where it was last sent, until it gets there or is stopped.
    pub target: Option<f64>,
    pub error: Option<String>,
}

/// 0 to 360, whatever way round it was given.
fn normalize(az: f64) -> f64 {
    az.rem_euclid(360.0)
}

/// How far apart two headings are, the short way round.
fn apart(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

// ── rotctld ─────────────────────────────────────────────────────────────────

struct Rotctld {
    stream: BufReader<TcpStream>,
    /// The rotctld started for this connection, if it was.
    process: Option<(hamlib::Process, Arc<Mutex<String>>)>,
}

impl Drop for Rotctld {
    fn drop(&mut self) {
        if let Some((p, _)) = &self.process {
            p.kill();
        }
    }
}

/// Whether `name` is a network address, `host:port` (as `10.0.0.5:10010`), rather than a serial port's name:
/// Hamlib opens a TCP connection to it. A serial port's name has no colon (COM4, /dev/ttyUSB0, /dev/cu.x).
fn is_network_address(name: &str) -> bool {
    let Some((host, port)) = name.trim().rsplit_once(':') else {
        return false;
    };
    !host.is_empty()
        && !host.contains(['/', '\\', ' '])
        && port.parse::<u16>().is_ok_and(|p| p > 0)
}

impl Rotctld {
    async fn connect(host: &str, port: u16) -> Result<Self, String> {
        let stream = timeout(TIMEOUT, TcpStream::connect((host, port)))
            .await
            .map_err(|_| format!("rotctld at {host}:{port} did not answer"))?
            .map_err(|e| format!("rotctld at {host}:{port}: {e}"))?;
        Ok(Rotctld { stream: BufReader::new(stream), process: None })
    }

    /// Start rotctld for the controller `cfg` names, and connect to it.
    async fn start(cfg: &RotatorConfig, resource_dir: Option<&Path>, process: hamlib::Process) -> Result<Self, String> {
        let port_name = cfg.serial_port.trim();
        if cfg.model == 0 || port_name.is_empty() {
            return Err("Choose your rotator model and serial port in Rotator…".into());
        }
        // An address and port (a serial server on the network, such as a Lantronix XPort) is for Hamlib to open.
        if cfg!(unix) && !is_network_address(port_name) && !Path::new(port_name).exists() {
            return Err(format!("{port_name} not found; is the rotator controller plugged in and switched on?"));
        }
        let exe = hamlib::find_tool("rotctld", resource_dir).ok_or_else(|| hamlib::not_found("rotctld"))?;
        let tcp_port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map_err(|e| e.to_string())?
            .port();
        let mut cmd = hamlib::command(&exe);
        cmd.args(["-m", &cfg.model.to_string(), "-r", port_name])
            .args(["-T", "127.0.0.1", "-t", &tcp_port.to_string()]);
        if cfg.baud > 0 {
            cmd.args(["-s", &cfg.baud.to_string()]);
        }
        cmd.args(cfg.rotctld_args.split_whitespace())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = cmd.spawn().map_err(|e| format!("Couldn't start {}: {e}", exe.display()))?;
        let stderr = Arc::new(Mutex::new(String::new()));
        if let Some(pipe) = child.stderr.take() {
            let stderr = stderr.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(pipe).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if hamlib::is_message(&line) {
                        *stderr.guard() = line.trim().to_string();
                    }
                }
            });
        }
        process.set(child);
        let deadline = Instant::now() + STARTUP;
        let error = loop {
            if process.exited() {
                break stopped(&stderr).await;
            }
            if let Ok(mut c) = Rotctld::connect("127.0.0.1", tcp_port).await {
                c.process = Some((process.clone(), stderr.clone()));
                return Ok(c);
            }
            if Instant::now() > deadline {
                break "rotctld started but isn't accepting connections".into();
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        };
        process.kill();
        Err(error)
    }

    /// Why the rotctld started here has stopped, if it has.
    async fn why_stopped(&self) -> Option<String> {
        match &self.process {
            Some((p, stderr)) if p.exited() => Some(stopped(stderr).await),
            _ => None,
        }
    }

    async fn send(&mut self, cmd: &str) -> Result<(), String> {
        timeout(TIMEOUT, self.stream.get_mut().write_all(cmd.as_bytes()))
            .await
            .map_err(|_| "rotctld timed out".to_string())?
            .map_err(|e| e.to_string())
    }

    /// A line of the answer; `RPRT n` comes back as Err(n).
    async fn line(&mut self) -> Result<Result<String, i32>, String> {
        let mut line = String::new();
        let n = timeout(TIMEOUT, self.stream.read_line(&mut line))
            .await
            .map_err(|_| "the rotator didn't answer; check it's switched on, and the baud rate".to_string())?
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("rotctld closed the connection".into());
        }
        let line = line.trim();
        Ok(match line.strip_prefix("RPRT ") {
            Some(code) => Err(code.trim().parse().unwrap_or(-1)),
            None => Ok(line.to_string()),
        })
    }

    /// A set command: Ok for `RPRT 0`, else the code.
    async fn set(&mut self, cmd: &str) -> Result<Result<(), i32>, String> {
        self.send(cmd).await?;
        Ok(match self.line().await? {
            Err(0) | Ok(_) => Ok(()),
            Err(code) => Err(code),
        })
    }

    async fn position(&mut self) -> Result<(f64, f64), String> {
        self.send("p\n").await?;
        let az = self.line().await?.map_err(rprt_text)?;
        let el = self.line().await?.map_err(rprt_text)?;
        let az = az.parse::<f64>().map_err(|_| format!("Unexpected azimuth from rotctld: {az}"))?;
        Ok((az, el.parse().unwrap_or(0.0)))
    }

    async fn turn(&mut self, az: f64, el: f64) -> Result<(), String> {
        match self.set(&format!("P {az:.1} {el:.1}\n")).await? {
            Ok(()) => Ok(()),
            // A rotator that counts -180 to 180 (its stop to the south) refuses 181 to 359.
            Err(-1) if az > 180.0 => self.set(&format!("P {:.1} {el:.1}\n", az - 360.0)).await?.map_err(rprt_text),
            Err(code) => Err(rprt_text(code)),
        }
    }

    /// Turn to exactly `az` as the controller counts, which may be past 360 or below 0: no wrapping it into range
    /// and no second try, so it goes the way round that was asked for, or says it can't.
    async fn turn_exact(&mut self, az: f64, el: f64) -> Result<(), String> {
        self.set(&format!("P {az:.1} {el:.1}\n")).await?.map_err(rprt_text)
    }

    async fn stop(&mut self) -> Result<(), String> {
        self.set("S\n").await?.map_err(rprt_text)
    }
}

/// Hamlib's error codes, from rig.h.
fn rprt_text(code: i32) -> String {
    let what = match code {
        -1 => "the rotator can't go there (outside its range)",
        -5 => "the rotator didn't answer; is the controller switched on?",
        -6 => "I/O error talking to the rotator",
        -8 => "the rotator sent something unexpected; check the baud rate",
        -11 => "the rotator doesn't support that",
        _ => return format!("rotctld error {code}"),
    };
    format!("rotctld: {what}")
}

/// Why `rotctld` exited, from the last thing it printed.
async fn stopped(stderr: &Mutex<String>) -> String {
    tokio::time::sleep(Duration::from_millis(200)).await;
    let last = stderr.guard().clone();
    if last.is_empty() {
        "rotctld stopped; check the rotator model, serial port and baud rate".into()
    } else {
        format!("rotctld stopped: {last}")
    }
}

// ── PstRotator ──────────────────────────────────────────────────────────────

struct PstRotator {
    socket: UdpSocket,
    to: SocketAddr,
}

impl PstRotator {
    async fn connect(host: &str, port: u16) -> Result<Self, String> {
        let to = tokio::net::lookup_host((host.trim(), port))
            .await
            .map_err(|e| format!("PstRotator at {host}: {e}"))?
            .find(SocketAddr::is_ipv4)
            .ok_or_else(|| format!("{host} has no IPv4 address"))?;
        let reply = port.checked_add(1).ok_or("PstRotator's port can't be 65535: it answers on the next one up")?;
        // It answers to the next port up, at whichever address asked.
        let local = if to.ip().is_loopback() { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        let socket = UdpSocket::bind((local, reply)).await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::AddrInUse {
                format!("UDP port {reply}, where PstRotator answers, is in use by another program")
            } else {
                format!("Can't listen for PstRotator on UDP port {reply}: {e}")
            }
        })?;
        Ok(PstRotator { socket, to })
    }

    async fn send(&self, text: &str) -> Result<(), String> {
        self.socket.send_to(text.as_bytes(), self.to).await.map(|_| ()).map_err(|e| format!("PstRotator: {e}"))
    }

    /// Where it points, or None if it didn't say.
    async fn position(&self) -> Result<Option<f64>, String> {
        // Answers that came after an earlier question had stopped waiting are older than where it points now: read
        // first, each answer would be one question behind, and further behind with every late one, so the compass
        // lagged the turn and caught up only once it stopped. They're dropped, and only the answer to this one is read.
        let mut stale = [0u8; 512];
        while self.socket.try_recv_from(&mut stale).is_ok() {}
        self.send("<PST>AZ?</PST>").await?;
        let mut buf = [0u8; 512];
        let deadline = Instant::now() + Duration::from_millis(1500);
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match timeout(left, self.socket.recv_from(&mut buf)).await {
                Err(_) => return Ok(None),
                // Windows reports an earlier send's ICMP "port unreachable" (PstRotator not
                // running) as a receive error.
                Ok(Err(_)) => tokio::time::sleep(left.min(Duration::from_millis(200))).await,
                Ok(Ok((n, _))) => {
                    if let Some(az) = pst_azimuth(&String::from_utf8_lossy(&buf[..n])) {
                        return Ok(Some(az));
                    }
                }
            }
        }
    }

    async fn turn(&self, az: f64) -> Result<(), String> {
        self.send(&format!("<PST><AZIMUTH>{}</AZIMUTH></PST>", (az.round() as i64).rem_euclid(360))).await
    }

    async fn stop(&self) -> Result<(), String> {
        self.send("<PST><STOP>1</STOP></PST>").await
    }
}

/// The azimuth in PstRotator's answer: `AZ:123`, or (as some versions send it) `<PST><AZIMUTH>123</AZIMUTH></PST>`.
fn pst_azimuth(text: &str) -> Option<f64> {
    let t = text.trim();
    let value = match t.strip_prefix("AZ:") {
        Some(v) => v,
        None => t.split_once("<AZIMUTH>")?.1.split_once("</AZIMUTH>")?.0,
    };
    value.trim().parse::<f64>().ok().map(normalize)
}

// ── GS-232A on the network ──────────────────────────────────────────────────
//
// Yaesu's GS-232A, as the microHAM ARCO (and others) take it on a TCP port: a command a line, ending CR.
// `C2` asks for azimuth and elevation, answered `+0aaa+0eee` (or, as the GS-232B has it, `AZ=aaa EL=eee`);
// a controller without elevation may answer only the azimuth, or `?>` (not a command it knows), and then `C`
// is asked instead. `Maaa` turns to an azimuth (to 450 on a rotator that overlaps north), `Waaa eee` to an
// azimuth and elevation, and `S` stops everything. Turns and stops aren't answered.

struct Gs232 {
    stream: TcpStream,
    pending: Vec<u8>,
    /// It answers `C2` with an elevation: turns are sent with one (`W`), else azimuth only (`M`).
    elevation: bool,
    /// `C2` isn't known to it: `C` is asked.
    azimuth_only: bool,
}

impl Gs232 {
    async fn connect(host: &str, port: u16) -> Result<Self, String> {
        let host = host.trim();
        if host.is_empty() {
            return Err("Set the controller's address".into());
        }
        if port == 0 {
            return Err("Set the controller's TCP port: the one set in it for GS-232A (an ARCO's CONTROL PROTOCOL)".into());
        }
        let stream = timeout(TIMEOUT, TcpStream::connect((host, port)))
            .await
            .map_err(|_| format!("The rotator controller at {host}:{port} didn't answer"))?
            .map_err(|e| format!("Couldn't reach the rotator controller at {host}:{port}: {e}"))?;
        let _ = stream.set_nodelay(true);
        Ok(Gs232 { stream, pending: Vec::new(), elevation: false, azimuth_only: false })
    }

    async fn send(&mut self, cmd: &str) -> Result<(), String> {
        self.stream.write_all(format!("{cmd}\r").as_bytes()).await.map_err(|e| format!("The rotator controller: {e}"))
    }

    /// Whatever's come in unasked (or late, after a question had stopped waiting) is dropped, so an answer is to the
    /// question just asked.
    fn drop_pending(&mut self) {
        self.pending.clear();
        let mut buf = [0u8; 512];
        while let Ok(n) = self.stream.try_read(&mut buf) {
            if n == 0 {
                break;
            }
        }
    }

    /// The next line it sends (CR, LF or both end one), or None if nothing comes in time.
    async fn line(&mut self) -> Result<Option<String>, String> {
        let deadline = Instant::now() + Duration::from_millis(1500);
        loop {
            if let Some(i) = self.pending.iter().position(|&b| b == b'\r' || b == b'\n') {
                let line: Vec<u8> = self.pending.drain(..=i).collect();
                let text = String::from_utf8_lossy(&line[..i]).trim().to_string();
                if !text.is_empty() {
                    return Ok(Some(text));
                }
                continue;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            let mut buf = [0u8; 256];
            match timeout(left, tokio::io::AsyncReadExt::read(&mut self.stream, &mut buf)).await {
                Err(_) => return Ok(None),
                Ok(Ok(0)) => return Err("The rotator controller closed the connection (it may take only so many at once)".into()),
                Ok(Ok(n)) => self.pending.extend_from_slice(&buf[..n]),
                Ok(Err(e)) => return Err(format!("The rotator controller: {e}")),
            }
        }
    }

    async fn ask(&mut self, cmd: &str) -> Result<Option<String>, String> {
        self.drop_pending();
        self.send(cmd).await?;
        self.line().await
    }

    async fn position(&mut self) -> Result<(f64, f64), String> {
        if !self.azimuth_only {
            // No answer this once (a slow network): `C` this time, `C2` again next.
            if let Some(reply) = self.ask("C2").await? {
                match gs232_position(&reply) {
                    Some((az, el)) => {
                        self.elevation = el.is_some();
                        return Ok((az, el.unwrap_or(0.0)));
                    }
                    // Not a question it knows (`?>`): `C` from now on.
                    None => self.azimuth_only = true,
                }
            }
        }
        let reply = self.ask("C").await?.ok_or("The rotator controller didn't say where it points: is it set to GS-232A?")?;
        gs232_position(&reply)
            .map(|(az, _)| (az, 0.0))
            .ok_or_else(|| format!("The rotator controller answered \"{reply}\", not GS-232A: set its control protocol to GS-232A"))
    }

    /// To `az` (0 to 450, as it counts) and, with elevation, `el`.
    async fn turn(&mut self, az: f64, el: f64) -> Result<(), String> {
        let az = (az.round() as i64).clamp(0, 450);
        if self.elevation {
            self.send(&format!("W{az:03} {:03}", (el.round() as i64).clamp(0, 180))).await
        } else {
            self.send(&format!("M{az:03}")).await
        }
    }

    async fn stop(&mut self) -> Result<(), String> {
        self.send("S").await
    }
}

/// Azimuth and (if it's said) elevation from a GS-232 answer: `+0123`, `+0123+0045`, or `AZ=123 EL=045`.
fn gs232_position(text: &str) -> Option<(f64, Option<f64>)> {
    let t = text.trim().to_ascii_uppercase();
    if t.contains("AZ=") {
        let num = |key: &str| {
            let rest = t.split_once(key)?.1;
            let n: String = rest.trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
            n.parse::<f64>().ok()
        };
        return Some((num("AZ=")?, num("EL=")));
    }
    // +0aaa, then +0eee: each a sign and four digits.
    let nums: Vec<f64> = t
        .split('+')
        .filter(|p| !p.is_empty())
        .map(|p| p.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .ok()?;
    match nums.as_slice() {
        [az] => Some((*az, None)),
        [az, el] => Some((*az, Some(*el))),
        _ => None,
    }
}

// ── The connection ──────────────────────────────────────────────────────────

enum Conn {
    Rotctld(Box<Rotctld>),
    Pst(PstRotator),
    Gs232(Box<Gs232>),
}

/// Where it points: azimuth and elevation, or None (PstRotator, not answering).
type Position = Option<(f64, f64)>;

impl Conn {
    async fn connect(cfg: &RotatorConfig, app: &AppHandle, process: &hamlib::Process) -> Result<Self, String> {
        match cfg.kind {
            RotatorKind::Hamlib => {
                let resources = app.path().resource_dir().ok();
                Rotctld::start(cfg, resources.as_deref(), process.clone()).await.map(|c| Conn::Rotctld(Box::new(c)))
            }
            RotatorKind::Rotctld => Rotctld::connect(cfg.host.trim(), cfg.port).await.map(|c| Conn::Rotctld(Box::new(c))),
            RotatorKind::PstRotator => PstRotator::connect(&cfg.host, cfg.port).await.map(Conn::Pst),
            RotatorKind::Gs232Tcp => Gs232::connect(&cfg.host, cfg.port).await.map(|c| Conn::Gs232(Box::new(c))),
            RotatorKind::None => Err("No rotator set up".into()),
        }
    }

    async fn position(&mut self) -> Result<Position, String> {
        match self {
            Conn::Rotctld(c) => match c.position().await {
                Ok(p) => Ok(Some(p)),
                Err(e) => Err(c.why_stopped().await.unwrap_or(e)),
            },
            Conn::Pst(c) => Ok(c.position().await?.map(|az| (az, 0.0))),
            Conn::Gs232(c) => c.position().await.map(Some),
        }
    }

    async fn turn(&mut self, az: f64, el: f64) -> Result<(), String> {
        match self {
            Conn::Rotctld(c) => c.turn(az, el).await,
            Conn::Pst(c) => c.turn(az).await,
            Conn::Gs232(c) => c.turn(normalize(az), el).await,
        }
    }

    /// Like `turn`, but to exactly `az`, past 360 or below 0 included. PstRotator only has 0 to 360.
    async fn turn_exact(&mut self, az: f64, el: f64) -> Result<(), String> {
        match self {
            Conn::Rotctld(c) => c.turn_exact(az, el).await,
            Conn::Pst(c) => c.turn(normalize(az)).await,
            // GS-232A goes to 450 (a rotator that overlaps north), not below 0.
            Conn::Gs232(c) => c.turn(if az < 0.0 { normalize(az) } else { az.min(450.0) }, el).await,
        }
    }

    async fn stop(&mut self) -> Result<(), String> {
        match self {
            Conn::Rotctld(c) => c.stop().await,
            Conn::Pst(c) => c.stop().await,
            Conn::Gs232(c) => c.stop().await,
        }
    }
}

enum Command {
    Turn(f64),
    /// To exactly this number, as the controller counts (see `Rotctld::turn_exact`).
    TurnExact(f64),
    Stop,
}

fn publish(app: &AppHandle, shared: &Mutex<RotatorStatus>, status: RotatorStatus) {
    let mut cur = shared.guard();
    if *cur != status {
        *cur = status.clone();
        let _ = app.emit(STATUS_EVENT, status);
    }
}

/// Change the status as `f` says, and tell the windows.
fn update(app: &AppHandle, shared: &Mutex<RotatorStatus>, f: impl FnOnce(&mut RotatorStatus)) {
    let mut status = shared.guard().clone();
    f(&mut status);
    publish(app, shared, status);
}

async fn run(
    app: AppHandle,
    cfg: RotatorConfig,
    shared: Arc<Mutex<RotatorStatus>>,
    mut inbox: mpsc::UnboundedReceiver<Command>,
    process: hamlib::Process,
) {
    let poll = Duration::from_millis(cfg.poll_ms.clamp(250, 5000));
    let fast = poll.min(Duration::from_millis(500));
    loop {
        let error = match Conn::connect(&cfg, &app, &process).await {
            Ok(mut conn) => {
                // Turns asked for while it wasn't connected are out of date now.
                while inbox.try_recv().is_ok() {}
                let mut first = true;
                let mut turned_at: Option<Instant> = None;
                loop {
                    let wait = if first { Duration::ZERO } else if turned_at.is_some() { fast } else { poll };
                    first = false;
                    tokio::select! {
                        Some(cmd) = inbox.recv() => {
                            let result = match cmd {
                                Command::Turn(az) => {
                                    let el = shared.guard().elevation.unwrap_or(0.0);
                                    update(&app, &shared, |s| s.target = Some(az));
                                    turned_at = Some(Instant::now());
                                    conn.turn(az, el).await
                                }
                                Command::TurnExact(az) => {
                                    let el = shared.guard().elevation.unwrap_or(0.0);
                                    update(&app, &shared, |s| s.target = Some(az));
                                    turned_at = Some(Instant::now());
                                    conn.turn_exact(az, el).await
                                }
                                Command::Stop => {
                                    update(&app, &shared, |s| s.target = None);
                                    turned_at = None;
                                    conn.stop().await
                                }
                            };
                            if let Err(e) = result {
                                update(&app, &shared, |s| {
                                    s.target = None;
                                    s.error = Some(e);
                                });
                                turned_at = None;
                            }
                            continue;
                        }
                        _ = tokio::time::sleep(wait) => {}
                    }
                    match conn.position().await {
                        Ok(Some((az, el))) => update(&app, &shared, |s| {
                            let arrived = s.target.is_some_and(|t| apart(t, az) <= ARRIVED_DEG)
                                || turned_at.is_some_and(|t| t.elapsed() > TURN_MAX);
                            if arrived {
                                s.target = None;
                                turned_at = None;
                            }
                            s.connected = true;
                            s.azimuth = Some(normalize(az));
                            s.raw_azimuth = Some(az);
                            s.elevation = Some(el);
                            s.error = None;
                        }),
                        // PstRotator, not answering: headings still go to it.
                        Ok(None) => update(&app, &shared, |s| {
                            s.connected = false;
                            s.azimuth = None;
                            s.raw_azimuth = None;
                            s.error = Some(format!(
                                "Headings go to PstRotator at {}:{}, but it isn't saying where it points. It answers to UDP port \
                                 {} on this computer: allow that port (or QSOXchange) in this computer's firewall, and check \
                                 PstRotator's Setup › UDP Control is on.",
                                cfg.host.trim(),
                                cfg.port,
                                cfg.port.saturating_add(1)
                            ));
                        }),
                        Err(e) => break e,
                    }
                }
            }
            Err(e) => e,
        };
        publish(&app, &shared, RotatorStatus { set_up: true, error: Some(error), ..Default::default() });
        process.kill();
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

#[derive(Default)]
pub struct Rotator {
    task: Mutex<Option<JoinHandle<()>>>,
    status: Arc<Mutex<RotatorStatus>>,
    outbox: Mutex<Option<mpsc::UnboundedSender<Command>>>,
    /// The rotctld started for the current connection, if any.
    rotctld: Mutex<hamlib::Process>,
    kind: Mutex<RotatorKind>,
}

impl Rotator {
    /// Connect as `cfg` says, in place of any connection already.
    pub fn start(&self, app: AppHandle, cfg: RotatorConfig) {
        self.stop(&app);
        *self.kind.guard() = cfg.kind;
        if cfg.kind == RotatorKind::None {
            return;
        }
        let (tx, rx) = mpsc::unbounded_channel();
        *self.outbox.guard() = Some(tx);
        let process = hamlib::Process::default();
        *self.rotctld.guard() = process.clone();
        publish(&app, &self.status, RotatorStatus { set_up: true, ..Default::default() });
        let handle = tauri::async_runtime::spawn(run(app, cfg, self.status.clone(), rx, process));
        *self.task.guard() = Some(handle);
    }

    fn send(&self, cmd: Command) -> Result<(), String> {
        let kind = *self.kind.guard();
        if kind == RotatorKind::None {
            return Err("No rotator is set up: choose one in Rotator…".into());
        }
        // PstRotator is sent to even when it isn't answering: it may still turn.
        let status = self.status.guard().clone();
        if !status.connected && kind != RotatorKind::PstRotator {
            return Err(status.error.unwrap_or_else(|| "The rotator isn't connected yet".into()));
        }
        let tx = self.outbox.guard().clone().ok_or("The rotator isn't connected")?;
        tx.send(cmd).map_err(|_| "The rotator connection has closed".to_string())
    }

    /// Turn to `azimuth`, degrees from north.
    pub fn turn(&self, azimuth: f64) -> Result<(), String> {
        if !azimuth.is_finite() {
            return Err("That isn't a heading".into());
        }
        self.send(Command::Turn(normalize(azimuth)))
    }

    /// Turn to exactly `azimuth`, as the controller counts it (below 0 or past 360 if it can): the way round is the
    /// one that number is, so a rotator that can't go there says so instead of taking the other way.
    pub fn turn_exact(&self, azimuth: f64) -> Result<(), String> {
        if !azimuth.is_finite() {
            return Err("That isn't a heading".into());
        }
        self.send(Command::TurnExact(azimuth))
    }

    pub fn halt(&self) -> Result<(), String> {
        self.send(Command::Stop)
    }

    pub fn stop(&self, app: &AppHandle) {
        if let Some(h) = self.task.guard().take() {
            h.abort();
        }
        *self.outbox.guard() = None;
        self.shutdown();
        publish(app, &self.status, RotatorStatus::default());
    }

    /// Stop any rotctld started here; called when the app exits.
    pub fn shutdown(&self) {
        self.rotctld.guard().kill();
    }

    pub fn status(&self) -> RotatorStatus {
        self.status.guard().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn pstrotator_answers_left_over_are_not_taken_for_where_it_points() {
        // A pretend PstRotator, on a free port, answering AZ? with where it points now, to the next port up.
        let pst = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = pst.local_addr().unwrap().port();
        let Ok(rot) = PstRotator::connect("127.0.0.1", port).await else {
            return; // The next port up is in use here: nothing to test with.
        };
        let reply_to = SocketAddr::from((Ipv4Addr::LOCALHOST, port + 1));
        // Two late answers from earlier, while it was turning, waiting to be read.
        pst.send_to(b"AZ:100", reply_to).await.unwrap();
        pst.send_to(b"AZ:120", reply_to).await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        let answer = tokio::spawn(async move {
            let mut buf = [0u8; 64];
            let (n, _) = pst.recv_from(&mut buf).await.unwrap();
            assert_eq!(&buf[..n], b"<PST>AZ?</PST>");
            pst.send_to(b"AZ:140", reply_to).await.unwrap();
        });
        assert_eq!(rot.position().await.unwrap(), Some(140.0), "where it points now, not an earlier answer");
        answer.await.unwrap();
    }

    #[test]
    fn reads_gs232_answers() {
        assert_eq!(gs232_position("+0123"), Some((123.0, None)));
        assert_eq!(gs232_position("+0359+0045"), Some((359.0, Some(45.0))));
        assert_eq!(gs232_position("AZ=270 EL=010"), Some((270.0, Some(10.0))));
        assert_eq!(gs232_position("AZ=090"), Some((90.0, None)));
        assert_eq!(gs232_position("+0400"), Some((400.0, None)), "past north, on a 450° rotator");
        assert_eq!(gs232_position("?>"), None);
    }

    /// A stand-in GS-232A controller on a TCP port, as the ARCO is: `C2` known or not, turns and stops taken (and
    /// not answered). It says each command it was sent.
    async fn gs232_stand_in(listener: tokio::net::TcpListener, elevation: bool, said: mpsc::UnboundedSender<String>) {
        let Ok((s, _)) = listener.accept().await else { return };
        let (r, mut w) = s.into_split();
        let mut r = BufReader::new(r);
        let mut az = 123;
        let mut buf = Vec::new();
        loop {
            buf.clear();
            if r.read_until(b'\r', &mut buf).await.unwrap_or(0) == 0 {
                return;
            }
            let cmd = String::from_utf8_lossy(&buf).trim().to_string();
            let _ = said.send(cmd.clone());
            let reply = match cmd.as_str() {
                "C2" if elevation => format!("+0{az:03}+0045\r\n"),
                "C2" => "?>\r\n".to_string(),
                "C" => format!("+0{az:03}\r\n"),
                c if c.starts_with('M') || c.starts_with('W') => {
                    az = c[1..4].parse().unwrap();
                    continue;
                }
                _ => continue,
            };
            let _ = w.write_all(reply.as_bytes()).await;
        }
    }

    #[tokio::test]
    async fn gs232_over_the_network() {
        for elevation in [false, true] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let port = listener.local_addr().unwrap().port();
            let (tx, mut rx) = mpsc::unbounded_channel();
            tokio::spawn(gs232_stand_in(listener, elevation, tx));
            let mut c = Gs232::connect("127.0.0.1", port).await.unwrap();
            assert_eq!(c.position().await.unwrap(), (123.0, if elevation { 45.0 } else { 0.0 }));
            c.turn(270.4, 30.0).await.unwrap();
            assert_eq!(c.position().await.unwrap().0, 270.0);
            c.stop().await.unwrap();
            c.position().await.unwrap();
            drop(c);
            let mut sent = Vec::new();
            while let Some(cmd) = rx.recv().await {
                sent.push(cmd);
            }
            if elevation {
                assert_eq!(sent, ["C2", "W270 030", "C2", "S", "C2"]);
            } else {
                // `C2` not known: asked once, then `C`; turns azimuth only.
                assert_eq!(sent, ["C2", "C", "M270", "C", "S", "C"]);
            }
        }
        assert!(Gs232::connect("127.0.0.1", 1).await.is_err());
    }

    #[test]
    fn headings() {
        assert_eq!(normalize(-90.0), 270.0);
        assert_eq!(normalize(360.0), 0.0);
        assert_eq!(apart(359.0, 2.0), 3.0);
        assert_eq!(apart(90.0, 270.0), 180.0);
    }

    #[test]
    fn tells_a_network_address_from_a_serial_port() {
        assert!(is_network_address("10.43.10.235:10010"));
        assert!(is_network_address(" rotator.local:4533 "));
        for serial in ["COM4", "/dev/ttyUSB0", "/dev/cu.usbserial-1410", "C:\\ports\\x", "", "10.0.0.5", "host:", "host:0", "host:70000", ":4533"] {
            assert!(!is_network_address(serial), "{serial}");
        }
    }

    #[test]
    fn reads_pstrotator() {
        assert_eq!(pst_azimuth("AZ:123\r"), Some(123.0));
        assert_eq!(pst_azimuth("AZ:-10"), Some(350.0));
        assert_eq!(pst_azimuth("EL:10"), None);
        assert_eq!(pst_azimuth("<PST><AZIMUTH>275.5</AZIMUTH></PST>"), Some(275.5));
        assert_eq!(pst_azimuth("<PST><ELEVATION>10</ELEVATION></PST>"), None);
    }

    #[test]
    fn settings_read_back() {
        let cfg: RotatorConfig = serde_json::from_str(r#"{"kind":"pst_rotator","port":12000}"#).unwrap();
        assert_eq!((cfg.kind, cfg.port, cfg.host.as_str()), (RotatorKind::PstRotator, 12000, "127.0.0.1"));
    }
}
