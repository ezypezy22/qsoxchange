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
    /// What the log was set up to send (N1MM's "Sent exchange"), such as "# OC001" for an island.
    pub sent_exchange: Option<String>,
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

/// N1MM's frequency as MHz, as ADIF has it. Its unit has varied: kilohertz (7024.0), tens of hertz
/// (1422150), megahertz or hertz. The band column (in MHz) says which: the frequency is in the band.
fn mhz(freq: f64, band_mhz: f64) -> f64 {
    if freq <= 0.0 {
        return band_mhz;
    }
    if band_mhz > 0.0
        && let Some(m) = [1_000.0, 100_000.0, 1.0, 1_000_000.0, 100.0]
            .iter()
            .map(|d| freq / d)
            .find(|m| *m >= band_mhz && *m < band_mhz * 1.15 + 0.01)
    {
        return m;
    }
    if freq > 100_000.0 { freq / 100_000.0 } else { freq }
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
    // N1MM keeps its database in WAL mode, so contacts logged since it last tidied up (any, if it's
    // open right now) are in the "-wal" file beside it: copy that too, so they aren't missed.
    let result = std::fs::copy(path, &copy)
        .map_err(|e| format!("{}: {e}", path.display()))
        .and_then(|_| {
            for suffix in ["-wal", "-shm"] {
                let mut side = path.as_os_str().to_owned();
                side.push(suffix);
                let mut to = copy.as_os_str().to_owned();
                to.push(suffix);
                if Path::new(&side).exists() {
                    std::fs::copy(&side, &to).map_err(|e| format!("{}: {e}", Path::new(&side).display()))?;
                }
            }
            read_copy(&copy)
        });
    std::fs::remove_dir_all(&dir).ok();
    result
}

fn read_copy(path: &Path) -> Result<Vec<N1mmContest>, String> {
    // The copy is ours, so it's opened for writing: that's what lets SQLite read a WAL beside it.
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)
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
        .prepare("SELECT ContestNR, ContestName, SentExchange FROM ContestInstance WHERE ContestNR >= 0 ORDER BY StartDate")
        .or_else(|_| conn.prepare("SELECT ContestNR, ContestName, NULL FROM ContestInstance WHERE ContestNR >= 0 ORDER BY StartDate"))
        .map_err(err)?;
    let instances: Vec<(i64, String, String)> = instances
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, text(&r.get::<_, Value>(1)?), text(&r.get::<_, Value>(2)?))))
        .map_err(err)?
        .filter_map(Result::ok)
        .collect();

    // N1MM's own scoring columns are kept for comparison, when the database has them.
    let columns: Vec<String> = conn
        .prepare("SELECT name FROM pragma_table_info('DXLOG')")
        .map_err(err)?
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(err)?
        .filter_map(Result::ok)
        .collect();
    let optional = |c: &str| if columns.iter().any(|x| x.eq_ignore_ascii_case(c)) { c.to_string() } else { "NULL".into() };
    let mut contacts = conn
        .prepare(&format!(
            "SELECT TS, Call, Freq, Mode, SNT, RCV, NR, Sect, Prec, CK, ZN, SentNr, Band, Exchange1, \
             Operator, Name, QTH, Comment, GridSquare, {}, {}, {}, {} FROM DXLOG WHERE ContestNR = ?1 ORDER BY TS",
            optional("Points"),
            optional("IsMultiplier1"),
            optional("IsMultiplier2"),
            optional("MiscText")
        ))
        .map_err(err)?;
    let mut out = Vec::new();
    for (nr, name, sent_exchange) in instances {
        let mut records = Vec::new();
        let mut rows = contacts.query([nr]).map_err(err)?;
        while let Some(row) = rows.next().map_err(err)? {
            let v: Vec<Value> = (0..23).map(|i| row.get::<_, Value>(i).unwrap_or(Value::Null)).collect();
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
            // A QTC row (WAE) isn't a contact: it reports earlier ones. N1MM keeps the time in the sent
            // report column, the reported call in the received one, the reported serial in SentNr, the
            // place in the series in NR and the series ("1/10") in MiscText.
            let qtc = match text(&v[13]).as_str() {
                "SQTC" => Some("S"),
                "RQTC" => Some("R"),
                _ => None,
            };
            if let Some(direction) = qtc {
                put("APP_QSOX_QTC", direction.into());
                put("APP_QSOX_QTC_TIME", text(&v[4]));
                put("APP_QSOX_QTC_CALL", text(&v[5]));
                put("APP_QSOX_QTC_SERIAL", nonzero(&v[11]));
                put("APP_QSOX_QTC_INDEX", nonzero(&v[6]));
                put("APP_QSOX_QTC_SERIES", text(&v[22]));
            } else {
                put("RST_SENT", text(&v[4]));
                put("RST_RCVD", text(&v[5]));
                put("SRX", nonzero(&v[6]));
                put("STX", nonzero(&v[11]));
            }
            let section = text(&v[7]);
            put("ARRL_SECT", section.clone());
            put("SECTION", section.clone());
            put("STATE", section);
            put("PRECEDENCE", text(&v[8]));
            put("CHECK", nonzero(&v[9]).parse::<u32>().map(|c| format!("{c:02}")).unwrap_or_default());
            put("CQZ", nonzero(&v[10]));
            // "QSO" is just N1MM's marker for an ordinary contact in WAE.
            if qtc.is_none() && text(&v[13]) != "QSO" {
                put("APP_N1MM_EXCHANGE1", text(&v[13]));
            }
            put("OPERATOR", text(&v[14]));
            put("NAME", text(&v[15]));
            put("QTH", text(&v[16]));
            put("COMMENT", text(&v[17]));
            put("GRIDSQUARE", text(&v[18]));
            // N1MM's own scoring of the contact, kept so it can be compared with ours.
            put("APP_N1MM_POINTS", text(&v[19]));
            put("APP_N1MM_MULT1", text(&v[20]));
            put("APP_N1MM_MULT2", text(&v[21]));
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
            sent_exchange: Some(sent_exchange).filter(|s| !s.is_empty()),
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
    fn finds_the_frequency_unit_from_the_band() {
        // Kilohertz (a 2020 database), tens of hertz and megahertz, each with its band in MHz.
        assert!((mhz(7024.0, 7.0) - 7.024).abs() < 1e-9);
        assert!((mhz(1422150.0, 14.0) - 14.2215).abs() < 1e-9);
        assert!((mhz(28.5398, 28.0) - 28.5398).abs() < 1e-9);
        assert!((mhz(3790.0, 3.5) - 3.79).abs() < 1e-9);
        assert!((mhz(1840.0, 1.8) - 1.84).abs() < 1e-9);
        // No frequency: the band's.
        assert_eq!(mhz(0.0, 14.0), 14.0);
    }

    #[test]
    fn reads_a_kilohertz_database_with_its_sent_exchange_and_scoring() {
        let dir = std::env::temp_dir().join(format!("qsoxchange-n1mm-khz-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("old.s3db");
        let c = Connection::open(&path).unwrap();
        c.execute_batch(
            "CREATE TABLE DXLOG (TS DATETIME, Call TEXT, Freq DOUBLE, Mode TEXT, SNT TEXT, RCV TEXT, NR INTEGER, Sect TEXT,
                Prec TEXT, CK INTEGER, ZN INTEGER, SentNr INTEGER, Band FLOAT, Exchange1 TEXT, Operator TEXT, Name TEXT,
                QTH TEXT, Comment TEXT, GridSquare TEXT, Points INTEGER, IsMultiplier1 INTEGER, IsMultiplier2 INTEGER, ContestNR INTEGER);
             CREATE TABLE ContestInstance (ContestID INTEGER PRIMARY KEY, ContestName TEXT, StartDate DATETIME, SentExchange TEXT, ContestNR INT);
             CREATE TABLE Station (Call TEXT PRIMARY KEY, CQZone SMALLINT);
             INSERT INTO ContestInstance (ContestName, StartDate, SentExchange, ContestNR) VALUES ('IOTA', '2020-07-25 12:00:00', '# OC001', 1);
             INSERT INTO DXLOG VALUES ('2020-07-25 12:14:45', 'VK2PN', 7024.0, 'CW', '599', '599', 5, 'OC001', '', 0, 30, 5, 7.0, '', '', '', '', '', '', 5, 1, 0, 1);",
        )
        .unwrap();
        drop(c);
        let contests = read(&path, &dir).unwrap();
        assert_eq!(contests[0].sent_exchange.as_deref(), Some("# OC001"));
        let r = &contests[0].records[0];
        assert_eq!((r["FREQ"].as_str(), r["SECTION"].as_str(), r["SRX"].as_str()), ("7.02400", "OC001", "5"));
        assert_eq!((r["APP_N1MM_POINTS"].as_str(), r["APP_N1MM_MULT1"].as_str()), ("5", "1"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn reads_contacts_still_in_the_wal_file() {
        let dir = std::env::temp_dir().join(format!("qsoxchange-n1mm-wal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("live.s3db");
        let c = Connection::open(&path).unwrap();
        c.pragma_update(None, "journal_mode", "WAL").unwrap();
        c.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
        c.execute_batch(
            "CREATE TABLE DXLOG (TS DATETIME, Call TEXT, Freq DOUBLE, Mode TEXT, SNT TEXT, RCV TEXT, NR INTEGER, Sect TEXT,
                Prec TEXT, CK INTEGER, ZN INTEGER, SentNr INTEGER, Band FLOAT, Exchange1 TEXT, Operator TEXT, Name TEXT,
                QTH TEXT, Comment TEXT, GridSquare TEXT, ContestNR INTEGER);
             CREATE TABLE ContestInstance (ContestID INTEGER PRIMARY KEY, ContestName TEXT, StartDate DATETIME, ContestNR INT);
             INSERT INTO ContestInstance (ContestName, StartDate, ContestNR) VALUES ('CQWWSSB', '2025-10-25 00:00:00', 1);
             INSERT INTO DXLOG VALUES ('2025-10-25 01:33:01', 'KW7MM', 28539.8, 'USB', '59', '59', 0, '', '', 0, 3, 1, 28, '', '', '', '', '', '', 1);",
        )
        .unwrap();
        // While the connection is open (as when N1MM is running) the contact is in the WAL file only.
        assert!(std::fs::metadata(dir.join("live.s3db-wal")).unwrap().len() > 0);
        let contests = read(&path, &dir).unwrap();
        assert_eq!(contests[0].records.len(), 1);
        assert_eq!(contests[0].records[0]["CALL"], "KW7MM");
        drop(c);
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
