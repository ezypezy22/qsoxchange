//! QSOXchange chat server: a few rooms where stations running QSOXchange talk.
//!
//! Clients connect to `/ws` over WebSocket and speak JSON. The first message
//! names the station (`{"type":"hello","call":"VK2YI"}`); after that they send
//! `{"type":"say","room":"dx","text":"…"}` and receive every room's messages
//! and who is online. Recent messages are kept in memory, so a station that
//! connects sees what was said before it arrived.
//!
//! Configuration, from the environment:
//! - `QSOX_CHAT_ADDR`: where to listen (default `0.0.0.0:8080`). Put it behind
//!   a TLS proxy (Caddy, nginx) so clients connect with `wss://`.
//! - `QSOX_CHAT_HISTORY`: messages kept per room (default 200).

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::IntoResponse;
use axum::routing::get;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast;

/// The rooms, as (id, name).
const ROOMS: &[(&str, &str)] = &[("general", "General"), ("dx", "DX"), ("hf", "HF"), ("vhf", "VHF/UHF")];
/// Longest message, in characters.
const MAX_TEXT: usize = 500;
/// How long a new connection has to say who it is.
const HELLO_WAIT: Duration = Duration::from_secs(10);
/// At most this many messages from one connection in `BURST_WINDOW`.
const BURST: usize = 5;
const BURST_WINDOW: Duration = Duration::from_secs(10);
/// Largest frame accepted from a client.
const MAX_FRAME: usize = 4096;
/// Stations connected at once, unless `QSOX_CHAT_MAX_CONNECTIONS` says otherwise: past this,
/// new connections are refused, so a flood can't use up a small server.
const DEFAULT_MAX_CONNECTIONS: usize = 500;

#[derive(Clone, Serialize)]
struct ChatMessage {
    id: u64,
    room: String,
    call: String,
    text: String,
    /// Unix time in milliseconds.
    time: u64,
}

#[derive(Serialize)]
struct Room {
    id: &'static str,
    name: &'static str,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ToClient<'a> {
    Welcome {
        you: &'a str,
        rooms: Vec<Room>,
        history: Vec<ChatMessage>,
        online: Vec<String>,
    },
    Message(ChatMessage),
    Online {
        calls: Vec<String>,
    },
    Error {
        text: &'a str,
    },
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum FromClient {
    Hello { call: String },
    Say { room: String, text: String },
}

struct Hub {
    history: Mutex<HashMap<&'static str, VecDeque<ChatMessage>>>,
    /// Connection id → callsign, for who's online.
    online: Mutex<BTreeMap<u64, String>>,
    next_id: AtomicU64,
    keep: usize,
    /// Connections allowed at once, and how many there are.
    max_connections: usize,
    active: AtomicUsize,
    /// Every message and presence change, as JSON, to every connection.
    events: broadcast::Sender<Arc<String>>,
}

impl Hub {
    fn online_calls(&self) -> Vec<String> {
        let mut calls: Vec<String> = self.online.lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect();
        calls.sort();
        calls.dedup();
        calls
    }

    fn announce_online(&self) {
        let _ = self.events.send(Arc::new(json(&ToClient::Online { calls: self.online_calls() })));
    }

    fn history(&self) -> Vec<ChatMessage> {
        let mut all: Vec<ChatMessage> = self.history.lock().unwrap_or_else(|e| e.into_inner()).values().flatten().cloned().collect();
        all.sort_by_key(|m| m.id);
        all
    }

    fn post(&self, room: &'static str, call: &str, text: String) {
        let msg = ChatMessage {
            id: self.next_id.fetch_add(1, Ordering::Relaxed),
            room: room.to_string(),
            call: call.to_string(),
            text,
            time: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
        };
        {
            let mut history = self.history.lock().unwrap_or_else(|e| e.into_inner());
            let kept = history.entry(room).or_default();
            kept.push_back(msg.clone());
            while kept.len() > self.keep {
                kept.pop_front();
            }
        }
        let _ = self.events.send(Arc::new(json(&ToClient::Message(msg))));
    }
}

fn json(msg: &ToClient) -> String {
    serde_json::to_string(msg).unwrap_or_default()
}

/// A callsign as the station gave it, if it looks like one: 3–12 letters,
/// digits and slashes, with at least one of each of a letter and a digit.
fn callsign(raw: &str) -> Option<String> {
    let call = raw.trim().to_ascii_uppercase();
    let ok = (3..=12).contains(&call.len())
        && call.chars().all(|c| c.is_ascii_alphanumeric() || c == '/')
        && call.chars().any(|c| c.is_ascii_digit())
        && call.chars().any(|c| c.is_ascii_alphabetic())
        && !call.starts_with('/')
        && !call.ends_with('/');
    ok.then_some(call)
}

/// Message text with control characters removed, or None if nothing's left.
fn clean(text: &str) -> Option<String> {
    let text: String = text.chars().filter(|c| !c.is_control()).take(MAX_TEXT).collect();
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn room(id: &str) -> Option<&'static str> {
    ROOMS.iter().map(|(r, _)| *r).find(|r| *r == id)
}

/// One of the connections the server allows: given back when it's dropped.
struct Slot(Arc<Hub>);

impl Slot {
    fn take(hub: &Arc<Hub>) -> Option<Slot> {
        if hub.active.fetch_add(1, Ordering::AcqRel) >= hub.max_connections {
            hub.active.fetch_sub(1, Ordering::AcqRel);
            return None;
        }
        Some(Slot(Arc::clone(hub)))
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Ordering::AcqRel);
    }
}

async fn ws(upgrade: WebSocketUpgrade, State(hub): State<Arc<Hub>>) -> axum::response::Response {
    let Some(slot) = Slot::take(&hub) else {
        return (axum::http::StatusCode::SERVICE_UNAVAILABLE, "The chat is full: try again later").into_response();
    };
    upgrade
        .max_message_size(MAX_FRAME)
        .max_frame_size(MAX_FRAME)
        .on_upgrade(move |socket| async move {
            let _slot = slot;
            session(socket, hub).await
        })
}

static CONNECTIONS: AtomicU64 = AtomicU64::new(1);

async fn session(socket: WebSocket, hub: Arc<Hub>) {
    let (mut tx, mut rx) = socket.split();
    let error = |text: &str| Message::Text(json(&ToClient::Error { text }).into());

    // The station says who it is first.
    let call = match tokio::time::timeout(HELLO_WAIT, rx.next()).await {
        Ok(Some(Ok(Message::Text(t)))) => match serde_json::from_str::<FromClient>(&t) {
            Ok(FromClient::Hello { call }) => match callsign(&call) {
                Some(c) => c,
                None => {
                    let _ = tx.send(error("That doesn't look like a callsign")).await;
                    return;
                }
            },
            _ => return,
        },
        _ => return,
    };

    let conn = CONNECTIONS.fetch_add(1, Ordering::Relaxed);
    let mut events = hub.events.subscribe();
    hub.online.lock().unwrap_or_else(|e| e.into_inner()).insert(conn, call.clone());
    let welcome = ToClient::Welcome {
        you: &call,
        rooms: ROOMS.iter().map(|&(id, name)| Room { id, name }).collect(),
        history: hub.history(),
        online: hub.online_calls(),
    };
    if tx.send(Message::Text(json(&welcome).into())).await.is_err() {
        hub.online.lock().unwrap_or_else(|e| e.into_inner()).remove(&conn);
        return;
    }
    hub.announce_online();

    let mut recent: VecDeque<Instant> = VecDeque::new();
    let mut ping = tokio::time::interval(Duration::from_secs(30));
    loop {
        tokio::select! {
            event = events.recv() => match event {
                Ok(text) => {
                    if tx.send(Message::Text(text.as_str().into())).await.is_err() {
                        break;
                    }
                }
                // Too slow to keep up: drop the oldest and carry on.
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => break,
            },
            incoming = rx.next() => match incoming {
                Some(Ok(Message::Text(t))) => {
                    let Ok(FromClient::Say { room: r, text }) = serde_json::from_str::<FromClient>(&t) else { continue };
                    let (Some(r), Some(text)) = (room(&r), clean(&text)) else { continue };
                    let now = Instant::now();
                    while recent.front().is_some_and(|t| now.duration_since(*t) > BURST_WINDOW) {
                        recent.pop_front();
                    }
                    if recent.len() >= BURST {
                        let _ = tx.send(error("Slow down: too many messages")).await;
                        continue;
                    }
                    recent.push_back(now);
                    hub.post(r, &call, text);
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            },
            _ = ping.tick() => {
                if tx.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
        }
    }
    hub.online.lock().unwrap_or_else(|e| e.into_inner()).remove(&conn);
    hub.announce_online();
}

#[tokio::main]
async fn main() {
    let addr = std::env::var("QSOX_CHAT_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let keep = std::env::var("QSOX_CHAT_HISTORY").ok().and_then(|v| v.parse().ok()).unwrap_or(200);
    let hub = Arc::new(Hub {
        history: Mutex::new(HashMap::new()),
        online: Mutex::new(BTreeMap::new()),
        next_id: AtomicU64::new(1),
        keep,
        max_connections: std::env::var("QSOX_CHAT_MAX_CONNECTIONS").ok().and_then(|v| v.parse().ok()).unwrap_or(DEFAULT_MAX_CONNECTIONS),
        active: AtomicUsize::new(0),
        events: broadcast::channel(256).0,
    });
    let app = Router::new()
        .route("/ws", get(ws))
        .route("/health", get(|| async { "ok" }))
        .with_state(hub);
    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap_or_else(|e| panic!("{addr}: {e}"));
    eprintln!("QSOXchange chat listening on {addr}");
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_callsigns() {
        assert_eq!(callsign(" vk2yi "), Some("VK2YI".into()));
        assert_eq!(callsign("3B9/M0CFW"), Some("3B9/M0CFW".into()));
        assert_eq!(callsign("hello"), None);
        assert_eq!(callsign("12345"), None);
        assert_eq!(callsign("/VK2YI"), None);
        assert_eq!(callsign("VK2YI<script>"), None);
    }

    #[test]
    fn refuses_connections_past_the_limit_and_frees_them_again() {
        let hub = Arc::new(Hub {
            history: Mutex::new(HashMap::new()),
            online: Mutex::new(BTreeMap::new()),
            next_id: AtomicU64::new(1),
            keep: 10,
            max_connections: 2,
            active: AtomicUsize::new(0),
            events: broadcast::channel(4).0,
        });
        let a = Slot::take(&hub).unwrap();
        let _b = Slot::take(&hub).unwrap();
        assert!(Slot::take(&hub).is_none());
        // A refused connection doesn't use up a place.
        assert_eq!(hub.active.load(Ordering::Acquire), 2);
        drop(a);
        assert!(Slot::take(&hub).is_some());
    }

    #[test]
    fn cleans_text() {
        assert_eq!(clean("  hi\u{7}  there \n"), Some("hi  there".into()));
        assert_eq!(clean(" \n "), None);
        assert_eq!(clean(&"x".repeat(900)).unwrap().len(), MAX_TEXT);
    }
}
