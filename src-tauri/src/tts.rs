//! Speaking QTC lines: the words for a line ("0814 S56B 7" is "zero eight one four, Sierra five six
//! Bravo, seven"), and the system's own text-to-speech to make a .wav of them for the voice keyer to play.

use std::path::Path;
use std::process::Command;

const NATO: [&str; 26] = [
    "Alfa", "Bravo", "Charlie", "Delta", "Echo", "Foxtrot", "Golf", "Hotel", "India", "Juliett", "Kilo", "Lima", "Mike", "November",
    "Oscar", "Papa", "Quebec", "Romeo", "Sierra", "Tango", "Uniform", "Victor", "Whiskey", "X-ray", "Yankee", "Zulu",
];
const DIGITS: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];

/// Words that are said as letters: "QTC" is "Q T C", not "Quebec Tango Charlie".
const SPELLED: [&str; 4] = ["QTC", "QTCS", "QRV", "QRZ"];

/// What to say for `text`: each word on its own, digits one at a time and callsigns and other letters
/// in the phonetic alphabet, with a pause (a comma) between words. A slash is "stroke".
pub fn speakable(text: &str) -> String {
    text.split_whitespace()
        .map(|word| {
            let upper = word.to_ascii_uppercase();
            if SPELLED.contains(&upper.as_str()) {
                return upper.chars().map(|c| c.to_string()).collect::<Vec<_>>().join(" ");
            }
            if word.chars().all(|c| c.is_ascii_alphabetic()) && word.chars().any(|c| c.is_ascii_lowercase()) {
                // Ordinary words ("Are you ready") are just said; callsigns are in capitals.
                return word.to_string();
            }
            word.chars()
                .filter_map(|c| match c.to_ascii_uppercase() {
                    l @ 'A'..='Z' => Some(NATO[(l as u8 - b'A') as usize].to_string()),
                    d @ '0'..='9' => Some(DIGITS[(d as u8 - b'0') as usize].to_string()),
                    '/' => Some("stroke".to_string()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Make a mono .wav of `text` at `out`, using what the computer has: `say` on a Mac, the Speech API on
/// Windows, espeak on Linux.
pub fn synthesize(text: &str, out: &Path) -> Result<(), String> {
    let _ = std::fs::remove_file(out);
    let ran = run(text, out);
    match ran {
        Ok(()) if out.exists() => Ok(()),
        Ok(()) => Err("The computer's speech made no sound file".into()),
        Err(e) => Err(e),
    }
}

#[cfg(target_os = "macos")]
fn run(text: &str, out: &Path) -> Result<(), String> {
    let status = Command::new("say")
        .args(["--file-format=WAVE", "--data-format=LEI16@22050", "-o"])
        .arg(out)
        .arg(text)
        .status()
        .map_err(|e| format!("Can't run say: {e}"))?;
    status.success().then_some(()).ok_or_else(|| "say didn't work".to_string())
}

#[cfg(windows)]
fn run(text: &str, out: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let script = "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
                  $s.SetOutputToWaveFile($env:QSOX_OUT); $s.Speak($env:QSOX_TEXT); $s.Dispose()";
    // The text and path go in the environment, so nothing typed can end up in the script.
    let status = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("QSOX_OUT", out)
        .env("QSOX_TEXT", text)
        .creation_flags(0x0800_0000)
        .status()
        .map_err(|e| format!("Can't run PowerShell: {e}"))?;
    status.success().then_some(()).ok_or_else(|| "Windows speech didn't work".to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn run(text: &str, out: &Path) -> Result<(), String> {
    for program in ["espeak-ng", "espeak"] {
        if let Ok(status) = Command::new(program).arg("-w").arg(out).arg(text).status() {
            return status.success().then_some(()).ok_or_else(|| format!("{program} didn't work"));
        }
    }
    Err("No text-to-speech found: install espeak-ng to speak QTCs".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_digits_one_at_a_time_and_calls_in_the_phonetic_alphabet() {
        assert_eq!(speakable("0814 S56B 7"), "zero eight one four, Sierra five six Bravo, seven");
        assert_eq!(speakable("QTC 39 2"), "Q T C, three nine, two");
        assert_eq!(speakable("39/2"), "three nine stroke two");
        assert_eq!(speakable("Are you ready for QTC"), "Are, you, ready, for, Q T C");
        assert_eq!(speakable("  "), "");
    }

    /// Where there's speech to use, a .wav the keyer can play. Run with `--ignored` on a computer with speech.
    #[test]
    #[ignore]
    fn makes_a_wav_the_keyer_can_read() {
        let out = std::env::temp_dir().join(format!("qsoxchange-tts-test-{}.wav", std::process::id()));
        synthesize(&speakable("0814 S56B 7"), &out).unwrap();
        let samples = crate::keyer::load_mono(&out, 16_000).unwrap();
        assert!(samples.len() > 8_000, "only {} samples", samples.len());
        std::fs::remove_file(&out).ok();
    }
}
