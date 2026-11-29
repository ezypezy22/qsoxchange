use crate::cluster::ClusterConfig;
use crate::clublog::ClubLogConfig;
use crate::model::Station;
use crate::qrz::QrzConfig;
use crate::rig::RigConfig;
use crate::keyer::KeyerConfig;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The QSOXchange chat server to talk on.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatConfig {
    pub enabled: bool,
    /// The server's WebSocket address, e.g. wss://chat.example.org/ws.
    pub server: String,
}

/// App-wide preferences, kept separately from any one log.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Station details used to pre-fill new logs.
    pub station: Station,
    pub rig: RigConfig,
    pub keyer: KeyerConfig,
    pub qrz: QrzConfig,
    pub cluster: ClusterConfig,
    pub clublog: ClubLogConfig,
    pub chat: ChatConfig,
    /// The database used last time.
    pub database: Option<String>,
    /// The log open before databases (a single file), until it's been imported.
    pub last_log: Option<String>,
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    }
}
