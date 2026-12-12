//! CW keyer: F-key messages sent as Morse, through the radio's own keyer (Hamlib, FLRig,
//! TCI or a FlexRadio) or a K1EL WinKeyer on a serial port.

use crate::lock::LockExt;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::sync::Mutex;
use std::time::Duration;

/// Where the Morse is made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CwMethod {
    /// The radio's keyer, through the radio connection.
    #[default]
    Radio,
    /// A K1EL WinKeyer (or one that talks like it) on a serial port.
    Winkeyer,
}

/// How a serial number's leading zeros are sent (N1MM's choice): 007 as TT7, OO7, 007, or 7.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LeadingZeros {
    #[default]
    T,
    O,
    Zero,
    Drop,
}

/// Which of a serial number's other digits are sent as cut numbers: none, 0 and 9 (T and N), or all
/// (1 A, 5 E, 7 G, 8 D, 9 N, 0 T).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutNumbers {
    #[default]
    None,
    ZeroNine,
    All,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CwMessage {
    pub label: String,
    /// What to send, with macros: `*` my call, `!` the call on the entry line, `#` the serial
    /// number, `{EXCH}` the exchange sent. The entry line fills them in.
    pub text: String,
}

fn messages(keys: [(&str, &str); crate::keyer::KEYS]) -> Vec<CwMessage> {
    keys.iter()
        .map(|(label, text)| CwMessage {
            label: (*label).to_string(),
            text: (*text).to_string(),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CwConfig {
    pub method: CwMethod,
    /// The WinKeyer's serial port.
    pub port: String,
    /// Sending speed in words per minute.
    pub wpm: u32,
    /// The serial number's leading zeros, and its other digits as cut numbers: the entry line sends it so.
    pub leading_zeros: LeadingZeros,
    pub cut_numbers: CutNumbers,
    pub run: Vec<CwMessage>,
    pub sp: Vec<CwMessage>,
}

impl Default for CwConfig {
    fn default() -> Self {
        // N1MM's default CW keys.
        CwConfig {
            method: CwMethod::Radio,
            port: String::new(),
            wpm: 28,
            leading_zeros: LeadingZeros::T,
            cut_numbers: CutNumbers::None,
            run: messages([
                ("CQ", "CQ TEST * * TEST"),
                ("Exch", "! {EXCH}"),
                ("TU", "TU *"),
                ("My call", "*"),
                ("His call", "!"),
                ("", ""),
                ("QRZ?", "QRZ? *"),
                ("Agn?", "AGN?"),
                ("Nr?", "NR?"),
                ("", ""),
                ("", ""),
                ("", ""),
            ]),
            sp: messages([
                ("CQ", "CQ TEST * * TEST"),
                ("S&P exch", "TU {EXCH}"),
                ("", ""),
                ("My call", "*"),
                ("His call", "!"),
                ("My call", "*"),
                ("Rpt exch", "{EXCH} {EXCH}"),
                ("Agn?", "AGN?"),
                ("", ""),
                ("", ""),
                ("", ""),
                ("", ""),
            ]),
        }
    }
}

/// The slowest and fastest speeds sent.
pub const MIN_WPM: u32 = 5;
pub const MAX_WPM: u32 = 60;

/// Each character's dots and dashes.
fn code(c: char) -> Option<&'static str> {
    Some(match c {
        'A' => ".-",
        'B' => "-...",
        'C' => "-.-.",
        'D' => "-..",
        'E' => ".",
        'F' => "..-.",
        'G' => "--.",
        'H' => "....",
        'I' => "..",
        'J' => ".---",
        'K' => "-.-",
        'L' => ".-..",
        'M' => "--",
        'N' => "-.",
        'O' => "---",
        'P' => ".--.",
        'Q' => "--.-",
        'R' => ".-.",
        'S' => "...",
        'T' => "-",
        'U' => "..-",
        'V' => "...-",
        'W' => ".--",
        'X' => "-..-",
        'Y' => "-.--",
        'Z' => "--..",
        '0' => "-----",
        '1' => ".----",
        '2' => "..---",
        '3' => "...--",
        '4' => "....-",
        '5' => ".....",
        '6' => "-....",
        '7' => "--...",
        '8' => "---..",
        '9' => "----.",
        '/' => "-..-.",
        '?' => "..--..",
        '=' => "-...-",
        '.' => ".-.-.-",
        ',' => "--..--",
        '+' => ".-.-.",
        '-' => "-....-",
        _ => return None,
    })
}

/// Text ready to send: upper case, only characters with a Morse code, single spaces.
/// Every keyer takes these; the ones some take as commands (`;` in TCI, `"` for a
/// FlexRadio, control characters for a WinKeyer) are dropped.
pub fn clean(text: &str) -> String {
    text.to_ascii_uppercase()
        .split_whitespace()
        .map(|w| w.chars().filter(|&c| code(c).is_some()).collect::<String>())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// How long `text` takes to send at `wpm`, by the PARIS standard: a dot is one unit, a
/// dash three, with one unit between them, three between letters and seven between words.
pub fn duration(text: &str, wpm: u32) -> Duration {
    let units: u32 = clean(text)
        .split(' ')
        .map(|word| {
            let letters: u32 = word
                .chars()
                .filter_map(code)
                .map(|c| c.chars().map(|e| if e == '.' { 1 } else { 3 }).sum::<u32>() + c.len() as u32 - 1)
                .sum();
            letters + 3 * (word.chars().count() as u32).saturating_sub(1)
        })
        .sum::<u32>()
        + 7 * (clean(text).split(' ').count() as u32).saturating_sub(1);
    Duration::from_millis(u64::from(units) * 1200 / u64::from(wpm.clamp(MIN_WPM, MAX_WPM)))
}

/// What the radio connection is asked to do.
pub enum CwOp {
    /// Send this (cleaned) text at this speed.
    Send(String, u32),
    /// Stop sending, dropping anything not yet sent.
    Stop,
}

// WinKeyer commands, from K1EL's WK2/WK3 interface manual.
const ADMIN: u8 = 0x00;
const HOST_OPEN: u8 = 0x02;
const HOST_CLOSE: u8 = 0x03;
const SET_SPEED: u8 = 0x02;
const CLEAR_BUFFER: u8 = 0x0A;

/// A WinKeyer on a serial port, kept open between messages.
#[derive(Default)]
pub struct Winkeyer {
    port: Mutex<Option<(String, Box<dyn serialport::SerialPort>)>>,
}

impl Winkeyer {
    /// Open the WinKeyer on `path` and take it over (host mode), checking it answers.
    fn open(path: &str) -> Result<Box<dyn serialport::SerialPort>, String> {
        let mut port = serialport::new(path, 1200)
            .data_bits(serialport::DataBits::Eight)
            .stop_bits(serialport::StopBits::Two)
            .parity(serialport::Parity::None)
            .timeout(Duration::from_millis(800))
            .open()
            .map_err(|e| format!("WinKeyer on {path}: {e}"))?;
        // Anything half-sent before is finished off by three nulls, then host mode on.
        port.write_all(&[0x13, 0x13, 0x13, ADMIN, HOST_OPEN])
            .map_err(|e| format!("WinKeyer on {path}: {e}"))?;
        let mut version = [0u8; 1];
        port.read_exact(&mut version)
            .map_err(|_| format!("No WinKeyer answered on {path}: check the port on the Keyer tab of Settings"))?;
        Ok(port)
    }

    /// Send `text` (already cleaned) at `wpm`, opening the port first if it isn't open.
    pub fn send(&self, path: &str, text: &str, wpm: u32) -> Result<(), String> {
        let path = path.trim();
        if path.is_empty() {
            return Err("Choose the WinKeyer's serial port on the Keyer tab of Settings".into());
        }
        let mut guard = self.port.guard();
        let reuse = guard.as_ref().is_some_and(|(p, _)| p == path);
        if !reuse {
            *guard = Some((path.to_string(), Self::open(path)?));
        }
        let mut bytes = vec![SET_SPEED, wpm.clamp(MIN_WPM, MAX_WPM) as u8];
        bytes.extend_from_slice(text.as_bytes());
        let sent = guard.as_mut().map(|(_, port)| port.write_all(&bytes));
        if let Some(Err(e)) = sent {
            // Unplugged, perhaps: open it again next time.
            *guard = None;
            return Err(format!("WinKeyer on {path}: {e}"));
        }
        Ok(())
    }

    /// Stop sending at once and drop what's left.
    pub fn stop(&self) {
        if let Some((_, port)) = self.port.guard().as_mut() {
            let _ = port.write_all(&[CLEAR_BUFFER]);
        }
    }

    /// Hand the WinKeyer back (host mode off) and close its port.
    pub fn close(&self) {
        if let Some((_, mut port)) = self.port.guard().take() {
            let _ = port.write_all(&[ADMIN, HOST_CLOSE]);
        }
    }

    /// The port in use, if one is open.
    pub fn open_port(&self) -> Option<String> {
        self.port.guard().as_ref().map(|(p, _)| p.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleaning() {
        assert_eq!(clean("  cq test  vk2yi  "), "CQ TEST VK2YI");
        // Characters some keyers take as commands are dropped.
        assert_eq!(clean("tu; 5nn \"001\""), "TU 5NN 001");
        assert_eq!(clean("vk2yi/p ?"), "VK2YI/P ?");
        assert_eq!(clean(" ;; "), "");
    }

    #[test]
    fn timing() {
        // PARIS is 50 units: one word a minute is 50 units in 60 s, so at 20 wpm a unit is 60 ms.
        assert_eq!(duration("PARIS", 20), Duration::from_millis(43 * 60));
        // The seven-unit gap between words (PARIS's own trailing gap isn't sent).
        assert_eq!(duration("E E", 20), Duration::from_millis((1 + 7 + 1) * 60));
        assert_eq!(duration("", 20), Duration::ZERO);
    }

    #[test]
    fn defaults() {
        let c = CwConfig::default();
        assert_eq!((c.run.len(), c.sp.len()), (crate::keyer::KEYS, crate::keyer::KEYS));
        let s: CwConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(s, c);
    }
}
