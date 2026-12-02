//! A short history of the connections QSOXchange makes (the DX cluster, the Reverse
//! Beacon Network, PSK Reporter and the chat): when each connected, dropped or was
//! refused, and why. Shown under Settings › Connections, for when something won't connect.
//!
//! Kept in memory only, the last [`KEEP`] entries; a repeat of the last entry for the same
//! service isn't kept again, so a connection retrying the same failure doesn't fill it.

use chrono::{DateTime, Utc};
use serde::Serialize;
use std::collections::VecDeque;
use std::sync::Mutex;

/// Entries kept.
pub const KEEP: usize = 300;
/// Longest text kept for one entry.
const MAX_TEXT: usize = 300;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Entry {
    pub time: DateTime<Utc>,
    /// "cluster", "rbn", "psk" or "chat".
    pub service: String,
    /// Connected or working (true), or a failure (false).
    pub ok: bool,
    pub text: String,
}

static LOG: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());

/// Note what happened to `service`'s connection, unless it's what was last noted for it.
pub fn note(service: &str, ok: bool, text: impl Into<String>) {
    let text: String = text.into().trim().chars().take(MAX_TEXT).collect();
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if log.iter().rev().find(|e| e.service == service).is_some_and(|e| e.ok == ok && e.text == text) {
        return;
    }
    log.push_back(Entry { time: Utc::now(), service: service.to_string(), ok, text });
    while log.len() > KEEP {
        log.pop_front();
    }
}

/// Everything kept, oldest first.
pub fn entries() -> Vec<Entry> {
    LOG.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_changes_not_repeats() {
        let service = "test-repeats";
        note(service, false, "node did not answer");
        note(service, false, "node did not answer");
        note(service, true, "connected");
        note(service, false, "node did not answer");
        let mine: Vec<(bool, String)> =
            entries().into_iter().filter(|e| e.service == service).map(|e| (e.ok, e.text)).collect();
        assert_eq!(
            mine,
            [(false, "node did not answer".into()), (true, "connected".into()), (false, "node did not answer".into())]
        );
    }
}
