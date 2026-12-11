//! SteppIR antennas: the SDA 100 controller on its Data Out port (a 3-wire null-modem lead) or the SDA 2000
//! on its USB port, at the baud rate set in the controller, 8N1.
//!
//! `?A` CR asks how it is. It answers 11 bytes: `@A`, a zero, the frequency in tens of Hz (24 bits, high byte
//! first), the motor flags (a bit for each motor that's moving, 0xFF just after a command), the direction
//! byte, an ASCII 0, the interface version (an ASCII digit) and CR.
//!
//! The direction byte: 0x40 180°, 0x80 both ways, 0x20 ¾ wave (a vertical), 0x00 normal; 0x08 while it
//! homes or calibrates; 0x04 while it takes frequency changes ("frequency update", which the R command
//! turns on and homing turns off).
//!
//! A command is 11 bytes too, and isn't answered: `@A`, a zero, the frequency, a zero, the direction, the
//! command, an ASCII 0 and CR. Commands: `1` frequency and direction, `R` take frequency changes again (and go
//! to the frequency, if one's given), `S` home the elements, `V` calibrate. At least 100 ms between them.

use super::{AntennaStatus, Controller, Report, BIDIRECTIONAL, NORMAL, REVERSE, THREE_QUARTER};
use std::time::{Duration, Instant};

const CR: u8 = 0x0D;
const DIR_REVERSE: u8 = 0x40;
const DIR_BIDIRECTIONAL: u8 = 0x80;
const DIR_THREE_QUARTER: u8 = 0x20;
const DIR_SETUP: u8 = 0x08;
const DIR_TRACKING: u8 = 0x04;
/// The motor flags' bits for motors (bits 0 and 1 aren't).
const MOTORS: u8 = 0xFC;

const REPLY_WAIT: Duration = Duration::from_millis(1000);
const TRIES: usize = 3;
/// The least time between two commands.
const GAP: Duration = Duration::from_millis(120);

/// The direction byte for a direction.
fn dir_byte(direction: u8) -> u8 {
    match direction {
        REVERSE => DIR_REVERSE,
        BIDIRECTIONAL => DIR_BIDIRECTIONAL,
        THREE_QUARTER => DIR_THREE_QUARTER,
        _ => 0,
    }
}

/// A command: frequency (kHz; 0 for none), direction and command letter.
fn command(khz: u32, direction: u8, cmd: u8) -> [u8; 11] {
    let f = khz * 100;
    [b'@', b'A', 0, (f >> 16) as u8, (f >> 8) as u8, f as u8, 0, dir_byte(direction), cmd, b'0', CR]
}

/// The answer to `?A`, from the bytes that came back.
fn parse_status(bytes: &[u8]) -> Option<Report> {
    let at = bytes.windows(2).position(|w| w == b"@A")?;
    let m = bytes.get(at..at + 11)?;
    if m[10] != CR {
        return None;
    }
    let tens_of_hz = u32::from(m[3]) << 16 | u32::from(m[4]) << 8 | u32::from(m[5]);
    let dir = m[7];
    let direction = if dir & DIR_BIDIRECTIONAL != 0 {
        BIDIRECTIONAL
    } else if dir & DIR_REVERSE != 0 {
        REVERSE
    } else if dir & DIR_THREE_QUARTER != 0 {
        THREE_QUARTER
    } else {
        NORMAL
    };
    let version = m[9];
    Some(Report {
        firmware: if version.is_ascii_graphic() { format!("interface {}", version as char) } else { String::new() },
        freq_khz: (tens_of_hz + 50) / 100,
        direction,
        moving: m[6] & MOTORS != 0,
        progress: None,
        off: false,
        busy_setup: dir & DIR_SETUP != 0,
        range_mhz: None,
        tracking: Some(dir & DIR_TRACKING != 0),
    })
}

pub(super) struct Sda {
    port: Box<dyn serialport::SerialPort>,
    name: String,
    last_sent: Option<Instant>,
}

impl Sda {
    pub(super) fn open(name: &str, baud: u32) -> Result<Self, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Choose the SteppIR controller's port in Antenna…".into());
        }
        let port = serialport::new(name, if baud > 0 { baud } else { 9600 })
            .data_bits(serialport::DataBits::Eight)
            .stop_bits(serialport::StopBits::One)
            .parity(serialport::Parity::None)
            .flow_control(serialport::FlowControl::None)
            .timeout(Duration::from_millis(100))
            .open()
            .map_err(|e| format!("SteppIR controller on {name}: {e}"))?;
        Ok(Sda { port, name: name.into(), last_sent: None })
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), String> {
        if let Some(t) = self.last_sent {
            std::thread::sleep(GAP.saturating_sub(t.elapsed()));
        }
        let result = self.port.write_all(bytes).map_err(|e| format!("{}: {e}", self.name));
        self.last_sent = Some(Instant::now());
        result
    }

    fn send(&mut self, khz: u32, direction: u8, cmd: u8) -> Result<(), String> {
        self.write(&command(khz, direction, cmd))
    }
}

impl Controller for Sda {
    fn report(&mut self) -> Result<Report, String> {
        for _ in 0..TRIES {
            let _ = self.port.clear(serialport::ClearBuffer::Input);
            self.write(b"?A\r")?;
            let deadline = Instant::now() + REPLY_WAIT;
            let mut got = Vec::new();
            let mut buf = [0u8; 32];
            while Instant::now() < deadline {
                match self.port.read(&mut buf) {
                    Ok(n) => {
                        got.extend_from_slice(&buf[..n]);
                        if let Some(r) = parse_status(&got) {
                            return Ok(r);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(e) => return Err(format!("{}: {e}", self.name)),
                }
            }
        }
        Err(format!(
            "The SteppIR controller on {} didn't answer: is it switched on, on its Data Out port, at the baud rate set here?",
            self.name
        ))
    }

    fn tune(&mut self, khz: u32, direction: u8, last: &AntennaStatus) -> Result<(), String> {
        // After homing it takes no frequency changes: R turns that back on, and goes to the frequency with it.
        if last.tracking == Some(false) {
            self.send(khz, direction, b'R')?;
            if last.direction.is_some_and(|d| d != direction) {
                self.send(khz, direction, b'1')?;
            }
            return Ok(());
        }
        self.send(khz, direction, b'1')
    }

    fn retract(&mut self) -> Result<(), String> {
        self.send(0, NORMAL, b'S')
    }

    fn calibrate(&mut self) -> Result<(), String> {
        self.send(0, NORMAL, b'V')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_as_steppir_describes_it() {
        // SteppIR's example: 21.347 MHz, 180°.
        assert_eq!(command(21_347, REVERSE, b'1'), [0x40, 0x41, 0x00, 0x20, 0x92, 0xAC, 0x00, 0x40, 0x31, 0x30, 0x0D]);
        assert_eq!(command(0, NORMAL, b'S'), [b'@', b'A', 0, 0, 0, 0, 0, 0, b'S', b'0', CR]);
        assert_eq!(command(14_074, THREE_QUARTER, b'1')[7], 0x20);
        assert_eq!(command(14_074, BIDIRECTIONAL, b'1')[7], 0x80);
    }

    #[test]
    fn reads_the_status() {
        // 14.2 MHz (1,420,000 tens of Hz = 15AAE0), motors moving, 180°, taking frequency changes, interface 5.
        let r = parse_status(&[b'@', b'A', 0, 0x15, 0xAA, 0xE0, 0x07, 0x44, b'0', b'5', CR]).unwrap();
        assert_eq!((r.freq_khz, r.direction, r.moving, r.tracking, r.busy_setup), (14_200, REVERSE, true, Some(true), false));
        assert_eq!(r.firmware, "interface 5");
        // Still, both ways; homing (setup) with frequency changes off; a vertical at ¾ wave.
        let still = parse_status(&[b'@', b'A', 0, 0x15, 0xAA, 0xE0, 0x01, 0x84, b'0', b'5', CR]).unwrap();
        assert_eq!((still.moving, still.direction), (false, BIDIRECTIONAL));
        let homing = parse_status(&[b'@', b'A', 0, 0, 0, 0, 0xFF, 0x08, b'0', b'5', CR]).unwrap();
        assert_eq!((homing.freq_khz, homing.moving, homing.busy_setup, homing.tracking), (0, true, true, Some(false)));
        assert_eq!(parse_status(&[b'@', b'A', 0, 0x15, 0xAA, 0xE0, 0, 0x24, b'0', b'5', CR]).unwrap().direction, THREE_QUARTER);
    }

    #[test]
    fn finds_the_answer_among_other_bytes() {
        let mut bytes = vec![0x00, b'x'];
        bytes.extend([b'@', b'A', 0, 0x15, 0xAA, 0xE0, 0, 0x04, b'0', b'5', CR]);
        assert_eq!(parse_status(&bytes).unwrap().freq_khz, 14_200);
        // Cut short, or not ending in CR: not an answer yet.
        assert!(parse_status(&bytes[..10]).is_none());
        assert!(parse_status(&[b'@', b'A', 0, 0, 0, 0, 0, 0, b'0', b'5', b'x']).is_none());
    }
}
