//! Reading an N1MM+ database (`.s3db`): each contest in it becomes a log of ADIF-style
//! records, which the ADIF importer then makes into contacts.

use crate::import::Record;
use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// One contest in an N1MM+ database.
#[derive(Debug)]
pub struct N1mmContest {
    /// N1MM's own name for it, e.g. "CQWWSSB".
    pub name: String,
    pub records: Vec<Record>,
    /// The logging station, if the database says.
    pub station_call: Option<String>,
    /// The CQ zone the database has for that station, for contests that send it.
    pub cq_zone: Option<String>,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Any column as text: N1MM's columns are loosely typed, and empty or zero means unset.
fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Integer(i) => i.to_string(),
        Value::Real(r) if r.fract() == 0.0 => format!("{}", *r as i64),
        Value::Real(r) => r.to_string(),
        Value::Text(t) => t.trim().to_string(),
        Value::Blob(_) => String::new(),
    }
}

/// A number column, where zero means "not sent".
fn nonzero(v: &Value) -> String {
    let t = text(v);
    if t.parse::<f64>().is_ok_and(|n| n == 0.0) { String::new() } else { t }
}

/// N1MM's UTC timestamps, "2025-10-25 01:33:01" (any fractional seconds dropped).
fn date_time(ts: &str) -> Option<(String, String)> {
    let t = chrono::NaiveDateTime::parse_from_str(ts.get(..19)?, "%Y-%m-%d %H:%M:%S").ok()?;
    Some((t.format("%Y%m%d").to_string(), t.format("%H%M%S").to_string()))
}

/// N1MM's frequency is in units of 10 Hz (1422150 is 14.2215 MHz): MHz as ADIF has it.
fn mhz(freq: f64, band_mhz: f64) -> f64 {
    if freq > 100_000.0 {
        freq / 100_000.0
    } else if freq > 0.0 {
        freq
    } else {
        band_mhz
    }
}

/// The contests in the database at `path`, each with its contacts. The database is read
/// from a copy in a folder of its own under `scratch_root`, which is removed afterwards,
/// so the file itself is never touched.
pub fn read(path: &Path, scratch_root: &Path) -> Result<Vec<N1mmContest>, String> {
    static COUNT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = scratch_root.join(format!("qsoxchange-n1mm-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(err)?;
    let copy = dir.join("n1mm.s3db");
    let result = std::fs::copy(path, &copy)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|_| read_copy(&copy));
    std::fs::remove_dir_all(&dir).ok();
    result
}

fn read_copy(path: &Path) -> Result<Vec<N1mmContest>, String> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|_| "That isn't an N1MM+ database".to_string())?;
    let has = |table: &str| {
        conn.query_row("SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1", [table], |_| Ok(()))
            .is_ok()
    };
    if !has("DXLOG") || !has("ContestInstance") {
        return Err("That isn't an N1MM+ database: it has no DXLOG and ContestInstance tables".into());
    }
    let (station_call, cq_zone) = if has("Station") {
        conn.query_row("SELECT Call, CQZone FROM Station LIMIT 1", [], |r| {
            Ok((text(&r.get::<_, Value>(0)?), nonzero(&r.get::<_, Value>(1)?)))
        })
        .map(|(c, z)| ((!c.is_empty()).then_some(c), (!z.is_empty()).then_some(z)))
        .unwrap_or((None, None))
    } else {
        (None, None)
    };

    let mut instances = conn
        .prepare("SELECT ContestNR, ContestName FROM ContestInstance WHERE ContestNR >= 0 ORDER BY StartDate")
        .map_err(err)?;
    let instances: Vec<(i64, String)> = instances
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, text(&r.get::<_, Value>(1)?))))
        .map_err(err)?
        .filter_map(Result::ok)
        .collect();

    let mut contacts = conn
        .prepare(
            "SELECT TS, Call, Freq, Mode, SNT, RCV, NR, Sect, Prec, CK, ZN, SentNr, Band, Exchange1, \
             Operator, Name, QTH, Comment, GridSquare FROM DXLOG WHERE ContestNR = ?1 ORDER BY TS",
        )
        .map_err(err)?;
    let mut out = Vec::new();
    for (nr, name) in instances {
        let mut records = Vec::new();
        let mut rows = contacts.query([nr]).map_err(err)?;
        while let Some(row) = rows.next().map_err(err)? {
            let v: Vec<Value> = (0..19).map(|i| row.get::<_, Value>(i).unwrap_or(Value::Null)).collect();
            let Some((date, time)) = date_time(&text(&v[0])) else { continue };
            let mut rec = Record::new();
            let mut put = |k: &str, val: String| {
                if !val.is_empty() {
                    rec.insert(k.to_string(), val);
                }
            };
            put("CALL", text(&v[1]));
            put("QSO_DATE", date);
            put("TIME_ON", time);
            let band = text(&v[12]).parse::<f64>().unwrap_or(0.0);
            let freq = mhz(text(&v[2]).parse::<f64>().unwrap_or(0.0), band);
            if freq > 0.0 {
                put("FREQ", format!("{freq:.5}"));
            }
            let mode = text(&v[3]).to_ascii_uppercase();
            put("MODE", if mode == "USB" || mode == "LSB" { "SSB".into() } else { mode });
            put("RST_SENT", text(&v[4]));
            put("RST_RCVD", text(&v[5]));
            put("SRX", nonzero(&v[6]));
            put("STX", nonzero(&v[11]));
            let section = text(&v[7]);
            put("ARRL_SECT", section.clone());
            put("SECTION", section.clone());
            put("STATE", section);
            put("PRECEDENCE", text(&v[8]));
            put("CHECK", nonzero(&v[9]).parse::<u32>().map(|c| format!("{c:02}")).unwrap_or_default());
            put("CQZ", nonzero(&v[10]));
            put("APP_N1MM_EXCHANGE1", text(&v[13]));
            put("OPERATOR", text(&v[14]));
            put("NAME", text(&v[15]));
            put("QTH", text(&v[16]));
            put("COMMENT", text(&v[17]));
            put("GRIDSQUARE", text(&v[18]));
            put("CONTEST_ID", name.clone());
            if let Some(c) = &station_call {
                put("STATION_CALLSIGN", c.clone());
            }
            records.push(rec);
        }
        out.push(N1mmContest {
            name,
            records,
            station_call: station_call.clone(),
            cq_zone: cq_zone.clone(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database(dir: &Path) -> std::path::PathBuf {
        let path = dir.join("log.s3db");
        let c = Connection::open(&path).unwrap();
        c.execute_batch(
            "CREATE TABLE DXLOG (TS DATETIME, Call TEXT, Freq DOUBLE, Mode TEXT, SNT TEXT, RCV TEXT, NR INTEGER, Sect TEXT,
                Prec TEXT, CK INTEGER, ZN INTEGER, SentNr INTEGER, Band FLOAT, Exchange1 TEXT, Operator TEXT, Name TEXT,
                QTH TEXT, Comment TEXT, GridSquare TEXT, ContestNR INTEGER);
             CREATE TABLE ContestInstance (ContestID INTEGER PRIMARY KEY, ContestName TEXT, StartDate DATETIME, ContestNR INT);
             CREATE TABLE Station (Call TEXT PRIMARY KEY, CQZone SMALLINT);
             INSERT INTO Station VALUES ('VK2YI', 30);
             INSERT INTO ContestInstance (ContestName, StartDate, ContestNR) VALUES ('CQWWSSB', '2025-10-25 00:00:00', 1);
             INSERT INTO ContestInstance (ContestName, StartDate, ContestNR) VALUES ('ARRLSSCW', '2025-11-01 21:00:00', 2);
             INSERT INTO DXLOG VALUES ('2025-10-25 01:33:01', 'KW7MM', 2853980, 'USB', '59', '59', 0, '', '', 0, 3, 1, 28, '', 'VK2YI', '', '', '', '', 1);
             INSERT INTO DXLOG VALUES ('2025-11-01 21:05:10', 'K5ZD', 1403500, 'CW', '599', '599', 17, 'EMA', 'B', 5, 0, 1, 14, '', 'VK2YI', '', '', '', '', 2);",
        )
        .unwrap();
        path
    }

    #[test]
    fn reads_each_contest_with_its_contacts() {
        let dir = std::env::temp_dir().join(format!("qsoxchange-n1mm-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = database(&dir);
        let contests = read(&path, &dir).unwrap();
        assert_eq!(contests.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["CQWWSSB", "ARRLSSCW"]);
        assert_eq!(contests[0].station_call.as_deref(), Some("VK2YI"));
        assert_eq!(contests[0].cq_zone.as_deref(), Some("30"));
        let a = &contests[0].records[0];
        assert_eq!((a["CALL"].as_str(), a["QSO_DATE"].as_str(), a["TIME_ON"].as_str()), ("KW7MM", "20251025", "013301"));
        assert_eq!((a["MODE"].as_str(), a["FREQ"].as_str(), a["CQZ"].as_str()), ("SSB", "28.53980", "3"));
        assert!(!a.contains_key("SRX") && a["STX"] == "1");
        let b = &contests[1].records[0];
        assert_eq!((b["SRX"].as_str(), b["PRECEDENCE"].as_str(), b["CHECK"].as_str(), b["ARRL_SECT"].as_str()), ("17", "B", "05", "EMA"));
        // The database itself is untouched, and the scratch copy is gone.
        assert!(path.exists());
        assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().starts_with("qsoxchange-n1mm-")));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn refuses_other_databases() {
        let dir = std::env::temp_dir().join(format!("qsoxchange-n1mm-other-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("other.s3db");
        Connection::open(&path).unwrap().execute_batch("CREATE TABLE x (a)").unwrap();
        assert!(read(&path, &dir).unwrap_err().contains("N1MM+"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
