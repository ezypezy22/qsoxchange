//! Announced DX operations (DXpeditions), from NG3K's list, to mark spots of
//! stations on a DXpedition and show which are on the air.

use crate::callsign;
use chrono::{Datelike, NaiveDate};
use serde::Serialize;

/// The plain-text version of NG3K's Announced DX Operations.
pub const DOWNLOAD_URL: &str = "https://www.ng3k.com/Misc/adxoplain.html";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Dxpedition {
    pub start: NaiveDate,
    /// The last day, inclusive.
    pub end: NaiveDate,
    /// NG3K's name for the DXCC entity, e.g. "Rodrigues I".
    pub entity: String,
    /// The callsign as listed, which may be just a prefix (e.g. "3B9").
    pub call: String,
    /// Full callsigns named in the listing, e.g. "3B9/M0CFW".
    pub calls: Vec<String>,
    pub qsl: String,
    pub info: String,
}

impl Dxpedition {
    pub fn active_on(&self, day: NaiveDate) -> bool {
        self.start <= day && day <= self.end
    }

    /// Whether `call` (normalized) is this operation: one of its full calls, or
    /// a call with the listed callsign or prefix as one of its parts, such as
    /// 3B9/M0CFW for 3B9.
    pub fn matches(&self, call: &str) -> bool {
        self.calls.iter().any(|c| c == call) || call.split('/').any(|part| part == self.call)
    }
}

/// The DXpedition active on `day` that `call` is, if any.
pub fn find<'a>(list: &'a [Dxpedition], call: &str, day: NaiveDate) -> Option<&'a Dxpedition> {
    list.iter().find(|d| d.active_on(day) && d.matches(call))
}

/// The page is Latin-1.
pub fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    }
}

fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn month(name: &str) -> Option<u32> {
    let names = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let key = name.get(..3)?.to_ascii_lowercase();
    names.iter().position(|m| *m == key).map(|i| i as u32 + 1)
}

/// One end of a date range: "Oct 20", "Dec 12, 2026" or just "22" (a day in
/// the other end's month). Returns (month, day, year).
fn date_part(text: &str) -> Option<(Option<u32>, u32, Option<i32>)> {
    let (md, year) = match text.split_once(',') {
        Some((md, y)) => (md.trim(), Some(y.trim().parse().ok()?)),
        None => (text.trim(), None),
    };
    let mut words = md.split_whitespace();
    let first = words.next()?;
    Some(match words.next() {
        Some(day) => (Some(month(first)?), day.parse().ok()?, year),
        None => (None, first.parse().ok()?, year),
    })
}

/// "Oct 20-Nov 28, 2026", "Nov 15-22, 2026", "Dec 12, 2026-Jan 2, 2027" or "Nov 28, 2026".
fn date_range(text: &str) -> Option<(NaiveDate, NaiveDate)> {
    let (a, b) = match text.split_once('-') {
        Some((a, b)) => (date_part(a)?, date_part(b)?),
        None => {
            let d = date_part(text)?;
            (d, d)
        }
    };
    let end_year = b.2.or(a.2)?;
    let start_month = a.0?;
    let end_month = b.0.unwrap_or(start_month);
    let start_year = a.2.unwrap_or(if start_month > end_month { end_year - 1 } else { end_year });
    let start = NaiveDate::from_ymd_opt(start_year, start_month, a.1)?;
    let end = NaiveDate::from_ymd_opt(end_year, end_month, b.1)?;
    (start <= end).then_some((start, end))
}

/// Calls the Info text says the operation uses: "as 3B9/M0CFW", "using 3B9KW".
fn calls_in(info: &str) -> Vec<String> {
    let words: Vec<&str> = info.split_whitespace().collect();
    let mut out = Vec::new();
    for pair in words.windows(2) {
        if pair[0].eq_ignore_ascii_case("as") || pair[0].eq_ignore_ascii_case("using") {
            let call = callsign::normalize(pair[1].trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '/'));
            if callsign::is_plausible(&call) && !out.contains(&call) {
                out.push(call);
            }
        }
    }
    out
}

/// One listing: a date line, then `Name: value` lines split by `<br>`.
fn listing(block: &str) -> Option<Dxpedition> {
    let mut lines = block.split("<br>");
    let (start, end) = date_range(&strip_tags(lines.next()?))?;
    let mut entity = String::new();
    let mut call = String::new();
    let mut calls = Vec::new();
    let mut qsl = String::new();
    let mut info = String::new();
    for line in lines {
        let text = strip_tags(line);
        let Some((name, value)) = text.split_once(':') else { continue };
        let value = value.trim().to_string();
        match name.trim() {
            "DXCC" => entity = value,
            "Callsign" => {
                call = callsign::normalize(&value);
                // The link goes to the call's QRZ.com page, which for a
                // portable operation is the full call, e.g. K6VHF/HR9.
                if let Some(i) = line.find("/db/") {
                    let target: String = line[i + 4..].chars().take_while(|c| *c != '"' && *c != '\'').collect();
                    let target = callsign::normalize(&target);
                    if target.split('/').any(|p| p == call) && target != call {
                        calls.push(target);
                    }
                }
            }
            "QSL" => qsl = value,
            "Info" => info = value,
            _ => {}
        }
    }
    if call.is_empty() {
        return None;
    }
    for c in calls_in(&info) {
        if !calls.contains(&c) {
            calls.push(c);
        }
    }
    Some(Dxpedition { start, end, entity, call, calls, qsl, info })
}

/// The listings in NG3K's plain-text page.
pub fn parse(html: &str) -> Vec<Dxpedition> {
    html.split("<p>").filter(|b| b.contains("DXCC:")).filter_map(listing).collect()
}

/// Operations on the air on `day` or starting within `ahead` days, soonest first.
pub fn current(list: &[Dxpedition], day: NaiveDate, ahead: u64) -> Vec<Dxpedition> {
    let until = day + chrono::Days::new(ahead);
    let mut out: Vec<_> = list.iter().filter(|d| d.end >= day && d.start <= until).cloned().collect();
    out.sort_by_key(|d| (d.start > day, d.start, d.end.num_days_from_ce()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"<p>
<strong>October</strong>
</p>
<p>
Oct 20-Nov 28, 2026
<br>DXCC: Rodrigues I<br>Callsign: <strong><a href="https://www.qrz.com/db/3B9KW">3B9</a></strong><br>QSL: LoTW<br>Source: OPDX<br>Info: By M0CFW as 3B9/M0CFW; 160-6m; QRV for CQWW using 3B9KW
</p>
<p>
Nov 25-Dec 5, 2026
<br>DXCC: Honduras<br>Callsign: <a href="https://www.qrz.com/db/K6VHF/HR9">HR9</a><br>QSL: LoTW<br>Info: By K6VHF; 40-6m
</p>
<p>
Dec 12, 2026-Jan 2, 2027
<br>DXCC: South Georgia I<br>Callsign: VP8THW<br>QSL: M0OXO OQRS<br>Info: 160-10m &amp; FT8
</p>"#;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn reads_listings() {
        let list = parse(PAGE);
        assert_eq!(list.len(), 3);
        assert_eq!((list[0].start, list[0].end), (day(2026, 10, 20), day(2026, 11, 28)));
        assert_eq!(list[0].entity, "Rodrigues I");
        assert_eq!(list[0].call, "3B9");
        assert_eq!(list[0].calls, ["3B9/M0CFW", "3B9KW"]);
        assert_eq!(list[1].calls, ["K6VHF/HR9"]);
        assert_eq!((list[2].start, list[2].end), (day(2026, 12, 12), day(2027, 1, 2)));
        assert_eq!(list[2].info, "160-10m & FT8");
    }

    #[test]
    fn reads_date_forms() {
        assert_eq!(date_range("Nov 15-22, 2026"), Some((day(2026, 11, 15), day(2026, 11, 22))));
        assert_eq!(date_range("Dec 28-Jan 8, 2027"), Some((day(2026, 12, 28), day(2027, 1, 8))));
        assert_eq!(date_range("Nov 28, 2026"), Some((day(2026, 11, 28), day(2026, 11, 28))));
        assert_eq!(date_range("sometime soon"), None);
    }

    #[test]
    fn matches_spots_while_active() {
        let list = parse(PAGE);
        let on = day(2026, 11, 26);
        assert_eq!(find(&list, "3B9/M0CFW", on).map(|d| d.entity.as_str()), Some("Rodrigues I"));
        assert!(find(&list, "3B9KW", on).is_some());
        assert!(find(&list, "HR9/K6VHF", on).is_some());
        assert!(find(&list, "3B9ABC", on).is_none());
        assert!(find(&list, "3B9/M0CFW", day(2026, 12, 1)).is_none());
        assert!(find(&list, "VP8THW", on).is_none());
        let soon = current(&list, on, 30);
        assert_eq!(soon.iter().map(|d| d.call.as_str()).collect::<Vec<_>>(), ["3B9", "HR9", "VP8THW"]);
    }
}

