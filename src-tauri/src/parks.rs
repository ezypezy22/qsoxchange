//! Parks: what a POTA park or WWFF reference is and where (its name, type, state, position and grid square), and
//! a small map around it, kept on this computer so they're there in the field, out of reach of the internet.
//!
//! - Looked up online when a park log is set up or opened with a connection: POTA's from api.pota.app, WWFF's
//!   from GMA (gma.rocks), which keeps WWFF's directory. Kept in `parks/parks.json`.
//! - The map: OpenStreetMap's tiles around the park (3 × 3 at zoom 12, about 25 km across at 34° south), kept in
//!   `parks/tiles`. OpenStreetMap asks for a few tiles at a time and an app that says who it is, as here.
//! - POTA's whole list of parks (pota.app/all_parks_ext.csv, about 10 MB), downloaded weekly like the country file,
//!   so any park typed for a park-to-park contact is named offline. WWFF's (25 MB, slowly) isn't.

use crate::contest::rules;
use crate::lock::LockExt;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const POTA_LIST_URL: &str = "https://pota.app/all_parks_ext.csv";
const POTA_SPOT_URL: &str = "https://api.pota.app/spot/";
const PNP_SPOT_URL: &str = "https://parksnpeaks.org/api/spots";
const POTA_PARK_URL: &str = "https://api.pota.app/park/";
const WWFF_REF_URL: &str = "https://www.gma.rocks/api/ref/?";
const TILE_URL: &str = "https://tile.openstreetmap.org";
pub const MAP_ZOOM: u32 = 12;
const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParkInfo {
    pub reference: String,
    /// "POTA" or "WWFF".
    pub program: String,
    pub name: String,
    /// "National Park", where the program says.
    pub kind: String,
    /// The state or region: "AU-NSW", "New South Wales".
    pub location: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub grid: String,
    pub website: String,
}

/// The map around a park: its tiles (PNG, as base64), each one's place in the 3 × 3, and where the park is on it
/// (0 to 1 across and down).
#[derive(Debug, Clone, Serialize)]
pub struct ParkMap {
    pub tiles: Vec<MapTile>,
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MapTile {
    pub col: u32,
    pub row: u32,
    pub png: String,
}

/// The downloaded POTA list: how many parks, and when.
#[derive(Debug, Clone, Serialize)]
pub struct ListStatus {
    pub count: usize,
    pub updated: Option<String>,
}

pub struct Parks {
    dir: PathBuf,
    /// Parks looked up online, by reference.
    known: Mutex<BTreeMap<String, ParkInfo>>,
    /// POTA's whole list, read from its file the first time it's wanted.
    list: Mutex<Option<Arc<HashMap<String, ParkInfo>>>>,
}

impl Parks {
    pub fn new(config_dir: &Path) -> Self {
        let dir = config_dir.join("parks");
        let known = std::fs::read_to_string(dir.join("parks.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        Parks { dir, known: Mutex::new(known), list: Mutex::new(None) }
    }

    fn list_path(&self) -> PathBuf {
        self.dir.join("all_parks_ext.csv")
    }

    fn pota_list(&self) -> Arc<HashMap<String, ParkInfo>> {
        let mut guard = self.list.guard();
        if let Some(list) = guard.as_ref() {
            return list.clone();
        }
        let list = Arc::new(std::fs::read_to_string(self.list_path()).map(|t| parse_pota_list(&t)).unwrap_or_default());
        *guard = Some(list.clone());
        list
    }

    pub fn list_status(&self) -> ListStatus {
        let updated = std::fs::metadata(self.list_path())
            .and_then(|m| m.modified())
            .ok()
            .map(|t| chrono::DateTime::<chrono::Utc>::from(t).to_rfc3339());
        ListStatus { count: self.pota_list().len(), updated }
    }

    /// Keep a newly downloaded POTA list, if it reads as one.
    pub fn install_list(&self, text: &str) -> Result<ListStatus, String> {
        let list = parse_pota_list(text);
        if list.len() < 1000 {
            return Err("The POTA park list didn't download properly: try again later".into());
        }
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        std::fs::write(self.list_path(), text).map_err(|e| format!("Couldn't keep the POTA park list: {e}"))?;
        *self.list.guard() = Some(Arc::new(list));
        Ok(self.list_status())
    }

    /// What's known about each reference, without going online: looked up before, or in POTA's list.
    pub fn lookup(&self, references: &[String]) -> Vec<Option<ParkInfo>> {
        let known = self.known.guard().clone();
        let list = self.pota_list();
        references
            .iter()
            .map(|r| {
                let r = rules::park_ref(r)?;
                known.get(&r).cloned().or_else(|| list.get(&r).cloned())
            })
            .collect()
    }

    fn remember(&self, info: &ParkInfo) {
        let mut known = self.known.guard();
        known.insert(info.reference.clone(), info.clone());
        let _ = std::fs::create_dir_all(&self.dir);
        if let Ok(text) = serde_json::to_string_pretty(&*known) {
            let _ = std::fs::write(self.dir.join("parks.json"), text);
        }
    }

    fn tile_path(&self, x: u32, y: u32) -> PathBuf {
        self.dir.join("tiles").join(MAP_ZOOM.to_string()).join(x.to_string()).join(format!("{y}.png"))
    }

    /// The map kept for a park, if it has a position and its tiles are here.
    pub fn map(&self, reference: &str) -> Option<ParkMap> {
        let info = self.lookup(&[reference.to_string()]).pop()??;
        let (px, py) = world_pixel(info.latitude?, info.longitude?, MAP_ZOOM);
        let (tx, ty) = ((px / 256.0).floor() as u32, (py / 256.0).floor() as u32);
        let mut tiles = Vec::new();
        for (col, x) in (tx.saturating_sub(1)..=tx + 1).enumerate() {
            for (row, y) in (ty.saturating_sub(1)..=ty + 1).enumerate() {
                let png = std::fs::read(self.tile_path(x, y)).ok()?;
                tiles.push(MapTile { col: col as u32, row: row as u32, png: base64::engine::general_purpose::STANDARD.encode(png) });
            }
        }
        let left = f64::from(tx.saturating_sub(1)) * 256.0;
        let top = f64::from(ty.saturating_sub(1)) * 256.0;
        Some(ParkMap { tiles, x: (px - left) / 768.0, y: (py - top) / 768.0 })
    }

    /// Look the references up online, and keep what's found and the tiles for its map. Each one's result: what was
    /// found, or why not.
    pub async fn prepare(&self, references: &[String], agent: &str) -> Vec<Result<ParkInfo, String>> {
        let client = reqwest::Client::builder().user_agent(agent).timeout(TIMEOUT).build().unwrap_or_default();
        let mut out = Vec::new();
        for r in references {
            let Some(r) = rules::park_ref(r) else {
                out.push(Err(format!("{r} isn't a park reference")));
                continue;
            };
            let found = if rules::is_wwff(&r) { fetch_wwff(&client, &r).await } else { fetch_pota(&client, &r).await };
            match found {
                Ok(info) => {
                    self.remember(&info);
                    if let (Some(lat), Some(lon)) = (info.latitude, info.longitude) {
                        self.fetch_tiles(&client, lat, lon).await;
                    }
                    out.push(Ok(info));
                }
                Err(e) => out.push(Err(e)),
            }
        }
        out
    }

    /// The 3 × 3 tiles around a position that aren't kept yet. One that won't download is left out of the map.
    async fn fetch_tiles(&self, client: &reqwest::Client, lat: f64, lon: f64) {
        let (px, py) = world_pixel(lat, lon, MAP_ZOOM);
        let (tx, ty) = ((px / 256.0).floor() as u32, (py / 256.0).floor() as u32);
        for x in tx.saturating_sub(1)..=tx + 1 {
            for y in ty.saturating_sub(1)..=ty + 1 {
                let path = self.tile_path(x, y);
                if path.exists() {
                    continue;
                }
                let url = format!("{TILE_URL}/{MAP_ZOOM}/{x}/{y}.png");
                let Ok(resp) = client.get(&url).send().await.and_then(|r| r.error_for_status()) else { continue };
                let Ok(bytes) = resp.bytes().await else { continue };
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(&path, &bytes);
            }
        }
    }
}

/// ParksnPeaks: the user ID (your callsign, as you log in with) and the API key from your profile there.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PnpConfig {
    pub user_id: String,
    pub api_key: String,
}

/// A spot of yourself, activating a park: where, on what, and a word for the hunters.
#[derive(Debug, Clone, Deserialize)]
pub struct SelfSpot {
    pub activator: String,
    pub reference: String,
    pub freq_khz: f64,
    pub mode: String,
    pub comment: String,
}

/// Spot yourself: a POTA park to POTA, a WWFF reference to ParksnPeaks. What happened, as a sentence.
pub async fn spot(s: &SelfSpot, pnp: &PnpConfig, agent: &str) -> Result<String, String> {
    let client = reqwest::Client::builder().user_agent(agent).timeout(TIMEOUT).build().unwrap_or_default();
    let reference = rules::park_ref(&s.reference).ok_or_else(|| format!("{} isn't a park reference", s.reference))?;
    let activator = s.activator.trim().to_ascii_uppercase();
    if activator.is_empty() {
        return Err("Set your callsign in the log setup first".into());
    }
    let freq = format!("{:.1}", s.freq_khz);
    if rules::is_wwff(&reference) {
        if pnp.user_id.trim().is_empty() || pnp.api_key.trim().is_empty() {
            return Err("Add your ParksnPeaks user ID and API key in Settings › Integrations › ParksnPeaks to spot a WWFF reference".into());
        }
        let body = serde_json::json!({
            "userID": pnp.user_id.trim(),
            "APIKey": pnp.api_key.trim(),
            "activator": activator,
            "spotter": activator,
            "reference": reference,
            "frequency": freq,
            "mode": s.mode,
            "comments": s.comment,
        });
        let resp = client.post(PNP_SPOT_URL).json(&body).send().await.map_err(|e| crate::http::describe("ParksnPeaks", e))?;
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(format!("ParksnPeaks refused the spot ({status}): {}", text.trim().chars().take(200).collect::<String>()));
        }
        Ok(format!("Spotted on ParksnPeaks: {activator} at {reference}, {freq} kHz {}", s.mode))
    } else {
        // As pota.app's own page posts it: no account, the spotter is you.
        let body = serde_json::json!({
            "activator": activator,
            "spotter": activator,
            "frequency": freq,
            "reference": reference,
            "mode": s.mode,
            "source": "QSOXchange",
            "comments": s.comment,
        });
        let resp = client
            .post(POTA_SPOT_URL)
            .header("origin", "https://pota.app")
            .header("referer", "https://pota.app/")
            .json(&body)
            .send()
            .await
            .map_err(|e| crate::http::describe("POTA", e))?;
        let status = resp.status();
        if !status.is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(format!("POTA refused the spot ({status}): {}", text.trim().chars().take(200).collect::<String>()));
        }
        Ok(format!("Spotted on POTA: {activator} at {reference}, {freq} kHz {}", s.mode))
    }
}

/// Where a position is on the world map at `zoom`, in pixels of 256-pixel tiles (Web Mercator, as OpenStreetMap).
pub fn world_pixel(lat: f64, lon: f64, zoom: u32) -> (f64, f64) {
    let size = 256.0 * f64::from(1u32 << zoom);
    let lat = lat.clamp(-85.05, 85.05).to_radians();
    let x = (lon + 180.0) / 360.0 * size;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0 * size;
    (x, y)
}

async fn fetch_pota(client: &reqwest::Client, reference: &str) -> Result<ParkInfo, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Park {
        #[serde(default)]
        name: String,
        latitude: Option<f64>,
        longitude: Option<f64>,
        #[serde(default)]
        grid6: String,
        #[serde(default)]
        parktype_desc: String,
        #[serde(default)]
        location_name: String,
        #[serde(default)]
        website: Option<String>,
    }
    let text = client
        .get(format!("{POTA_PARK_URL}{reference}"))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| crate::http::describe("POTA", e))?
        .text()
        .await
        .map_err(|e| crate::http::describe("POTA", e))?;
    // An unknown park comes back as null.
    let park: Option<Park> = serde_json::from_str(&text).map_err(|_| format!("POTA sent something unexpected for {reference}"))?;
    let p = park.filter(|p| !p.name.is_empty()).ok_or_else(|| format!("POTA doesn't know {reference}"))?;
    let kind = p.parktype_desc;
    // POTA gives "Georges River" and "National Park" apart.
    let name = if !kind.is_empty() && !p.name.contains(&kind) { format!("{} {kind}", p.name) } else { p.name };
    Ok(ParkInfo {
        reference: reference.into(),
        program: "POTA".into(),
        name,
        kind,
        location: p.location_name,
        latitude: p.latitude,
        longitude: p.longitude,
        grid: p.grid6,
        website: p.website.unwrap_or_default(),
    })
}

async fn fetch_wwff(client: &reqwest::Client, reference: &str) -> Result<ParkInfo, String> {
    #[derive(Deserialize)]
    struct Ref {
        #[serde(default)]
        name: String,
        latitude: Option<String>,
        longitude: Option<String>,
        #[serde(default)]
        locator: Option<String>,
        #[serde(default)]
        wikipedia: Option<String>,
    }
    let text = client
        .get(format!("{WWFF_REF_URL}{reference}"))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| crate::http::describe("GMA (WWFF)", e))?
        .text()
        .await
        .map_err(|e| crate::http::describe("GMA (WWFF)", e))?;
    let r: Ref = serde_json::from_str(&text).map_err(|_| format!("GMA doesn't know {reference}"))?;
    if r.name.is_empty() {
        return Err(format!("GMA doesn't know {reference}"));
    }
    let num = |s: Option<String>| s.and_then(|s| s.trim().parse::<f64>().ok());
    Ok(ParkInfo {
        reference: reference.into(),
        program: "WWFF".into(),
        name: r.name,
        latitude: num(r.latitude),
        longitude: num(r.longitude),
        grid: r.locator.unwrap_or_default(),
        website: r.wikipedia.unwrap_or_default(),
        ..Default::default()
    })
}

/// POTA's list of parks: "reference","name","active","entityId","locationDesc","latitude","longitude","grid".
pub fn parse_pota_list(text: &str) -> HashMap<String, ParkInfo> {
    let mut out = HashMap::new();
    for line in text.lines().skip(1) {
        let f = csv_fields(line);
        if f.len() < 8 {
            continue;
        }
        let Some(reference) = rules::park_ref(&f[0]) else { continue };
        out.insert(
            reference.clone(),
            ParkInfo {
                reference,
                program: "POTA".into(),
                name: f[1].clone(),
                location: f[4].clone(),
                latitude: f[5].parse().ok(),
                longitude: f[6].parse().ok(),
                grid: f[7].clone(),
                ..Default::default()
            },
        );
    }
    out
}

/// A line of CSV whose fields may be quoted (with "" for a quote inside one).
fn csv_fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => out.push(std::mem::take(&mut field)),
            _ => field.push(c),
        }
    }
    out.push(field);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_potas_list() {
        let text = "\"reference\",\"name\",\"active\",\"entityId\",\"locationDesc\",\"latitude\",\"longitude\",\"grid\"\n\
                    \"AU-1961\",\"Georges River National Park\",\"1\",\"150\",\"AU-NSW\",\"-33.9852\",\"151.005\",\"QF56ma\"\n\
                    \"US-0001\",\"Acadia, \"\"the\"\" park\",\"1\",\"291\",\"US-ME\",\"44.31\",\"-68.2034\",\"FN54vh\"\n";
        let list = parse_pota_list(text);
        let p = &list["AU-1961"];
        assert_eq!((p.name.as_str(), p.location.as_str(), p.latitude, p.grid.as_str()), ("Georges River National Park", "AU-NSW", Some(-33.9852), "QF56ma"));
        assert_eq!(list["US-0001"].name, "Acadia, \"the\" park");
    }

    #[test]
    fn places_a_position_on_the_tiles() {
        // Georges River: tile 3766, 2459 at zoom 12 (as OpenStreetMap numbers them: Alfords Point, Revesby Heights).
        let (x, y) = world_pixel(-33.9852, 151.005, 12);
        assert_eq!(((x / 256.0) as u32, (y / 256.0) as u32), (3766, 2459));
        // The equator and the prime meridian are the middle of the world.
        assert_eq!(world_pixel(0.0, 0.0, 1), (256.0, 256.0));
    }

    /// Goes online: `cargo test -- --ignored prepares_parks_online`.
    #[test]
    #[ignore]
    fn prepares_parks_online() {
        let dir = std::env::temp_dir().join(format!("qsox-parks-{}", std::process::id()));
        let parks = Parks::new(&dir);
        let refs = ["AU-1961".to_string(), "vkff0195".to_string()];
        let got = tauri::async_runtime::block_on(parks.prepare(&refs, "QSOXchange/test"));
        let pota = got[0].as_ref().unwrap();
        let wwff = got[1].as_ref().unwrap();
        assert_eq!(pota.name, "Georges River National Park");
        assert_eq!((wwff.reference.as_str(), wwff.name.as_str()), ("VKFF-0195", "Georges River National Park"));
        // Offline from here: what was kept.
        let again = Parks::new(&dir);
        assert_eq!(again.lookup(&refs)[1].as_ref().unwrap().grid, "QF56MA");
        let map = again.map("AU-1961").unwrap();
        assert_eq!(map.tiles.len(), 9);
        assert!((0.33..0.67).contains(&map.x) && (0.33..0.67).contains(&map.y), "{} {}", map.x, map.y);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
