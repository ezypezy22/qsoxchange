//! Merging QSL confirmations from an online log (QRZ Logbook, Club Log) into
//! the contacts already in the log. Nothing is added: records that match no
//! contact are only counted.

use crate::import::{Record, time_of};
use crate::model::Qso;
use crate::{bands, callsign};
use serde::Serialize;
use std::collections::HashMap;

/// QRZ Logbook's own confirmation: `C` when both sides have logged the contact on QRZ.
pub const QRZ_STATUS: &str = "APP_QRZLOG_STATUS";

/// How far apart the two logs' times may be and still be the same contact.
const SLACK_SECS: i64 = 30 * 60;

#[derive(Debug, Default, Serialize)]
pub struct MergeSummary {
    /// Confirmed records read from the online log.
    pub confirmed: usize,
    /// Contacts newly confirmed (by LoTW, card or QRZ; eQSL alone doesn't count).
    pub updated: usize,
    /// Confirmed records for contacts that were already confirmed here.
    pub already: usize,
    /// Confirmed records that match no contact in this log.
    pub unmatched: usize,
    /// Contacts newly marked as on Club Log (sent there), from Club Log's own list.
    pub on_clublog: usize,
    /// Contacts newly marked as in the QRZ Logbook, from the logbook's own list.
    pub on_qrz: usize,
    /// Contacts newly confirmed by eQSL, and of those, how many by an Authenticity Guaranteed station.
    pub eqsl: usize,
    pub eqsl_ag: usize,
    /// Only confirmations since this day (YYYY-MM-DD) were asked for; empty when all were.
    pub since: String,
    /// Contacts the online log couldn't send (a fault on its side), stepped past so the rest came in.
    pub skipped: usize,
    /// Anything else to say: the online log stopped partway, say.
    pub note: String,
}

/// A QSL_RCVD, LOTW_QSL_RCVD or EQSL_QSL_RCVD status as it's kept: upper case, with ADIF's import-only "V"
/// (verified: confirmed, and checked for award credit), which DXKeeper writes, as the "Y" it is.
pub fn received(status: &str) -> String {
    let s = status.trim().to_ascii_uppercase();
    if s == "V" { "Y".into() } else { s }
}

/// Whether a contact is confirmed by LoTW, a QSL card or QRZ Logbook.
pub fn confirmed(q: &Qso) -> bool {
    let d = &q.details;
    d.qsl_rcvd == "Y" || d.lotw_rcvd == "Y" || qrz_confirmed(q)
}

/// Whether the QRZ Logbook has confirmed a contact.
pub fn qrz_confirmed(q: &Qso) -> bool {
    q.details.adif.get(QRZ_STATUS).is_some_and(|s| s == "C")
}

/// Mark confirmed whatever `rec` confirms. Only ever sets a status to
/// confirmed, never takes one away.
pub(crate) fn apply(q: &mut Qso, rec: &Record) {
    let yes = |field: &str| rec.get(field).is_some_and(|v| received(v) == "Y");
    // Club Log has it, so it's been sent there; and LoTW has it if Club Log says so.
    if yes(crate::clublog::ON_CLUBLOG) && !crate::clublog::was_sent(q) {
        crate::clublog::mark_sent(q);
    }
    if yes(crate::qrz::ON_QRZ) && !crate::qrz::was_sent(q) {
        crate::qrz::mark_sent(q);
    }
    let d = &mut q.details;
    if yes("LOTW_QSL_SENT") && d.lotw_sent != "Y" {
        d.lotw_sent = "Y".into();
    }
    for (field, status) in [
        ("QSL_RCVD", &mut d.qsl_rcvd),
        ("LOTW_QSL_RCVD", &mut d.lotw_rcvd),
        ("EQSL_QSL_RCVD", &mut d.eqsl_rcvd),
    ] {
        if yes(field) && status != "Y" {
            *status = "Y".into();
        }
    }
    if yes(crate::eqsl::AG_FIELD) && d.adif.get(crate::eqsl::AG_FIELD).is_none_or(|v| v != "Y") {
        d.adif.insert(crate::eqsl::AG_FIELD.into(), "Y".into());
    }
    if rec.get(QRZ_STATUS).is_some_and(|s| s.eq_ignore_ascii_case("C"))
        && d.adif.get(QRZ_STATUS).is_none_or(|s| s != "C")
    {
        d.adif.insert(QRZ_STATUS.into(), "C".into());
    }
}

fn confirms(rec: &Record) -> bool {
    ["QSL_RCVD", "LOTW_QSL_RCVD", "EQSL_QSL_RCVD"]
        .iter()
        .any(|f| rec.get(*f).is_some_and(|v| received(v) == "Y"))
        || rec.get(QRZ_STATUS).is_some_and(|s| s.eq_ignore_ascii_case("C"))
}

fn band_of(rec: &Record) -> Option<&'static str> {
    rec.get("BAND")
        .and_then(|b| bands::by_name(b))
        .or_else(|| {
            let khz = rec.get("FREQ")?.trim().parse::<f64>().ok()? * 1000.0;
            bands::from_khz(khz)
        })
        .map(|b| b.name)
}

/// Apply the confirmations in `records` to `qsos`, matching on callsign, band
/// and time (the nearest within half an hour). Returns the contacts changed.
pub fn merge(qsos: &[Qso], records: &[Record]) -> (Vec<Qso>, MergeSummary) {
    let mut by_call: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, q) in qsos.iter().enumerate() {
        by_call.entry(q.call.as_str()).or_default().push(i);
    }
    let mut changed: HashMap<usize, Qso> = HashMap::new();
    let mut summary = MergeSummary::default();
    // Every record is matched, so a list of what's on Club Log marks those contacts as sent there;
    // only confirming ones are counted as confirmations.
    for rec in records.iter() {
        let confirming = confirms(rec);
        summary.confirmed += confirming as usize;
        let call = callsign::normalize(rec.get("CALL").map_or("", String::as_str));
        // Phone, CW or data, if the record says: a confirmation of an SSB contact isn't one of a CW contact.
        let class = rec.get("MODE").map(|m| crate::modes::class(&m.trim().to_ascii_uppercase()));
        let (Some(time), Some(band)) = (time_of(rec), band_of(rec)) else {
            summary.unmatched += confirming as usize;
            continue;
        };
        let best = by_call
            .get(call.as_str())
            .into_iter()
            .flatten()
            .copied()
            .filter(|&i| qsos[i].band == band && class.is_none_or(|c| crate::modes::class(&qsos[i].mode) == c))
            .map(|i| (i, (qsos[i].time - time).num_seconds().abs()))
            .filter(|&(_, gap)| gap <= SLACK_SECS)
            .min_by_key(|&(_, gap)| gap);
        let Some((i, _)) = best else {
            summary.unmatched += confirming as usize;
            continue;
        };
        if confirming && confirmed(&qsos[i]) {
            summary.already += 1;
        }
        apply(changed.entry(i).or_insert_with(|| qsos[i].clone()), rec);
    }
    // Counted by contact, and only for what counts as confirmed (not eQSL alone).
    summary.updated = changed.iter().filter(|(i, q)| !confirmed(&qsos[**i]) && confirmed(q)).count();
    summary.on_clublog =
        changed.iter().filter(|(i, q)| !crate::clublog::was_sent(&qsos[**i]) && crate::clublog::was_sent(q)).count();
    summary.on_qrz = changed.iter().filter(|(i, q)| !crate::qrz::was_sent(&qsos[**i]) && crate::qrz::was_sent(q)).count();
    let eqsl = |q: &Qso| q.details.eqsl_rcvd == "Y";
    summary.eqsl = changed.iter().filter(|(i, q)| !eqsl(&qsos[**i]) && eqsl(q)).count();
    summary.eqsl_ag = changed.iter().filter(|(i, q)| !eqsl(&qsos[**i]) && eqsl(q) && crate::eqsl::is_ag(q)).count();
    let mut out: Vec<Qso> = changed.into_iter().filter(|(i, q)| q.details != qsos[*i].details).map(|(_, q)| q).collect();
    out.sort_by_key(|q| q.id);
    (out, summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn qso(id: i64, call: &str, band: &str, hhmm: (u32, u32)) -> Qso {
        Qso {
            id,
            call: call.into(),
            band: band.into(),
            mode: "PH".into(),
            time: chrono::Utc.with_ymd_and_hms(2025, 3, 1, hhmm.0, hhmm.1, 0).unwrap(),
            freq_khz: None,
            sent_rst: String::new(),
            sent_nr: String::new(),
            sent_locator: String::new(),
            rcvd_rst: String::new(),
            rcvd_nr: String::new(),
            rcvd_locator: String::new(),
            operator: String::new(),
            sent_exch: String::new(),
            rcvd_exch: String::new(),
            details: Default::default(),
        }
    }

    fn rec(fields: &[(&str, &str)]) -> Record {
        fields.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn a_confirmation_matches_a_contact_of_its_own_mode() {
        let mut cw = qso(1, "JA1ABC", "20m", (10, 0));
        cw.mode = "CW".into();
        let mut ft8 = qso(2, "JA1ABC", "15m", (10, 0));
        ft8.mode = "FT8".into();
        let log = [cw, ft8];
        let at = |band: &str, mode: &str| {
            rec(&[("CALL", "JA1ABC"), ("QSO_DATE", "20250301"), ("TIME_ON", "1010"), ("BAND", band), ("MODE", mode), ("LOTW_QSL_RCVD", "Y")])
        };
        // An SSB contact confirmed isn't the CW one on the same band.
        let (changed, s) = merge(&log, &[at("20m", "SSB")]);
        assert!(changed.is_empty());
        assert_eq!(s.unmatched, 1);
        let (changed, _) = merge(&log, &[at("20m", "CW")]);
        assert_eq!(changed.iter().map(|q| q.id).collect::<Vec<_>>(), [1]);
        // Data is data, however the report names it.
        let (changed, _) = merge(&log, &[at("15m", "MFSK")]);
        assert_eq!(changed.iter().map(|q| q.id).collect::<Vec<_>>(), [2]);
    }

    #[test]
    fn marks_nearest_matching_contact() {
        let log = [qso(1, "JA1ABC", "20m", (10, 0)), qso(2, "JA1ABC", "20m", (11, 0)), qso(3, "JA1ABC", "40m", (10, 58))];
        let r = rec(&[("CALL", "ja1abc"), ("QSO_DATE", "20250301"), ("TIME_ON", "1058"), ("BAND", "20M"), ("APP_QRZLOG_STATUS", "C")]);
        let (changed, s) = merge(&log, &[r]);
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].id, 2);
        assert!(confirmed(&changed[0]));
        assert_eq!((s.confirmed, s.updated, s.unmatched), (1, 1, 0));
    }

    #[test]
    fn counts_contacts_not_records_and_not_eqsl() {
        let log = [qso(1, "JA1ABC", "20m", (10, 0)), qso(2, "W1AW", "20m", (11, 0))];
        let records = [
            rec(&[("CALL", "JA1ABC"), ("QSO_DATE", "20250301"), ("TIME_ON", "1000"), ("BAND", "20m"), ("LOTW_QSL_RCVD", "Y")]),
            rec(&[("CALL", "JA1ABC"), ("QSO_DATE", "20250301"), ("TIME_ON", "1001"), ("BAND", "20m"), ("APP_QRZLOG_STATUS", "C")]),
            rec(&[("CALL", "W1AW"), ("QSO_DATE", "20250301"), ("TIME_ON", "1100"), ("BAND", "20m"), ("EQSL_QSL_RCVD", "Y")]),
        ];
        let (changed, s) = merge(&log, &records);
        assert_eq!(changed.len(), 2);
        assert_eq!((s.confirmed, s.updated, s.already, s.unmatched), (3, 1, 0, 0));
    }

    #[test]
    fn skips_unconfirmed_far_and_already_confirmed() {
        let mut done = qso(2, "W1AW", "20m", (10, 0));
        done.details.lotw_rcvd = "Y".into();
        let log = [qso(1, "VK2XX", "40m", (10, 0)), done];
        let records = [
            rec(&[("CALL", "VK2XX"), ("QSO_DATE", "20250301"), ("TIME_ON", "1000"), ("BAND", "40m")]),
            rec(&[("CALL", "VK2XX"), ("QSO_DATE", "20250301"), ("TIME_ON", "1200"), ("BAND", "40m"), ("QSL_RCVD", "Y")]),
            rec(&[("CALL", "W1AW"), ("QSO_DATE", "20250301"), ("TIME_ON", "1001"), ("FREQ", "14.2"), ("LOTW_QSL_RCVD", "Y")]),
        ];
        let (changed, s) = merge(&log, &records);
        assert!(changed.is_empty());
        assert_eq!((s.confirmed, s.updated, s.already, s.unmatched), (2, 0, 1, 1));
    }

    #[test]
    fn a_club_log_list_marks_contacts_sent() {
        let log = [qso(1, "JA1ABC", "20m", (10, 0)), qso(2, "W1AW", "20m", (11, 0))];
        let on = crate::clublog::ON_CLUBLOG;
        let records = [
            // On Club Log only.
            rec(&[("CALL", "JA1ABC"), ("QSO_DATE", "20250301"), ("TIME_ON", "1000"), ("BAND", "20m"), (on, "Y")]),
            // On Club Log, uploaded to LoTW and confirmed there.
            rec(&[("CALL", "W1AW"), ("QSO_DATE", "20250301"), ("TIME_ON", "1100"), ("BAND", "20m"), (on, "Y"), ("LOTW_QSL_SENT", "Y"), ("LOTW_QSL_RCVD", "Y")]),
        ];
        let (changed, s) = merge(&log, &records);
        assert_eq!(changed.len(), 2);
        assert!(changed.iter().all(crate::clublog::was_sent));
        assert_eq!((changed[1].details.lotw_sent.as_str(), changed[1].details.lotw_rcvd.as_str()), ("Y", "Y"));
        // One confirmation; two contacts marked as on Club Log.
        assert_eq!((s.confirmed, s.updated, s.unmatched, s.on_clublog), (1, 1, 0, 2));
        // Again: nothing more to change.
        let (again, s) = merge(&changed, &records);
        assert!(again.is_empty());
        assert_eq!(s.on_clublog, 0);
    }

    #[test]
    fn an_eqsl_is_counted_on_its_own_with_its_ag_mark() {
        let log = [qso(1, "JA1ABC", "20m", (10, 0)), qso(2, "JA2ABC", "20m", (10, 0))];
        let eqsl = |call: &str, ag: bool| {
            let mut r = rec(&[("CALL", call), ("QSO_DATE", "20250301"), ("TIME_ON", "1005"), ("BAND", "20m"), ("EQSL_QSL_RCVD", "Y")]);
            if ag {
                r.insert(crate::eqsl::AG_FIELD.into(), "Y".into());
            }
            r
        };
        let (changed, s) = merge(&log, &[eqsl("JA1ABC", true), eqsl("JA2ABC", false)]);
        assert_eq!((s.eqsl, s.eqsl_ag, s.updated), (2, 1, 0), "eQSL isn't counted as confirmed for DXCC");
        assert!(changed.iter().find(|q| q.id == 1).is_some_and(crate::eqsl::is_ag));
        assert!(changed.iter().find(|q| q.id == 2).is_some_and(|q| !crate::eqsl::is_ag(q)));
    }
}
