//! The aurora, from NOAA SWPC's OVATION model: the chance of seeing it (0 to 100 %) on a 1° grid,
//! updated every few minutes. For the world map's Aurora layer: where HF paths over the poles suffer.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const URL: &str = "https://services.swpc.noaa.gov/json/ovation_aurora_latest.json";
/// Fetched at most this often: NOAA updates it about every five minutes.
const KEEP: Duration = Duration::from_secs(10 * 60);
/// Points below this chance (%) aren't sent: most of the world is 0.
const FLOOR: u8 = 3;
/// Nearer the equator than this, a point isn't aurora (even the greatest storms reach about 30°): the
/// model puts a row of 3 % along the equator itself.
const LOWEST_LAT: f64 = 25.0;

/// The aurora as the map draws it: each point (longitude east, -180 to 180; latitude; chance %), flat.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Aurora {
    /// [lon, lat, chance, lon, lat, chance, ...]
    pub points: Vec<i16>,
    /// The time the forecast is for, as NOAA gives it.
    pub forecast: String,
}

#[derive(Deserialize)]
struct Feed {
    #[serde(rename = "Forecast Time")]
    forecast: String,
    coordinates: Vec<[f64; 3]>,
}

static CACHE: Mutex<Option<(Instant, Aurora)>> = Mutex::new(None);

/// The points worth drawing from NOAA's feed, longitudes moved to -180 to 180.
fn parse(body: &str) -> Result<Aurora, String> {
    let feed: Feed = serde_json::from_str(body).map_err(|_| "NOAA's aurora forecast wasn't what was expected".to_string())?;
    let mut points = Vec::new();
    for [lon, lat, v] in feed.coordinates {
        if v < FLOOR as f64 || lat.abs() < LOWEST_LAT {
            continue;
        }
        let lon = if lon >= 180.0 { lon - 360.0 } else { lon };
        points.extend([lon.round() as i16, lat.round() as i16, v.round().min(100.0) as i16]);
    }
    Ok(Aurora { points, forecast: feed.forecast })
}

/// The latest aurora forecast: kept for ten minutes, else fetched from NOAA.
pub async fn latest(agent: &str) -> Result<Aurora, String> {
    if let Some((at, a)) = CACHE.lock().map_err(|e| e.to_string())?.as_ref()
        && at.elapsed() < KEEP
    {
        return Ok(a.clone());
    }
    let body = reqwest::Client::new()
        .get(URL)
        .header(reqwest::header::USER_AGENT, agent)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("NOAA aurora: {}", e.without_url()))?
        .error_for_status()
        .map_err(|e| format!("NOAA aurora: {}", e.without_url()))?
        .text()
        .await
        .map_err(|e| format!("NOAA aurora: {}", e.without_url()))?;
    let a = parse(&body)?;
    *CACHE.lock().map_err(|e| e.to_string())? = Some((Instant::now(), a.clone()));
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_points_worth_drawing_with_longitudes_east_and_west() {
        let body = r#"{"Observation Time":"2026-12-03T10:11:00Z","Forecast Time":"2026-12-03T11:17:00Z",
            "Data Format":"[Longitude, Latitude, Aurora]","type":"MultiPoint",
            "coordinates":[[0,-90,5],[0,-89,0],[200,65,22],[359,70,2],[10,67,3],[40,0,3]]}"#;
        let a = parse(body).unwrap();
        assert_eq!(a.forecast, "2026-12-03T11:17:00Z");
        // 0 and 2 % left out, and the model's row along the equator; 200 °E is 160 °W.
        assert_eq!(a.points, vec![0, -90, 5, -160, 65, 22, 10, 67, 3]);
        assert!(parse("not json").is_err());
    }
}
