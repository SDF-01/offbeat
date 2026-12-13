//! MIDI piano input with automatic connect and reconnect.

use midir::{Ignore, MidiInput, MidiInputConnection};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MidiEvent {
    On(u8, u8),
    Off(u8),
    Pedal(bool),
}

pub struct MidiIn {
    conn: Option<(String, MidiInputConnection<()>)>,
    tx: Sender<(MidiEvent, Instant)>,
    rx: Receiver<(MidiEvent, Instant)>,
    last_scan: Option<Instant>,
    pub port_names: Vec<String>,
}

pub fn parse(msg: &[u8]) -> Option<MidiEvent> {
    if msg.len() < 3 {
        return None;
    }
    match msg[0] & 0xF0 {
        0x90 if msg[2] > 0 => Some(MidiEvent::On(msg[1], msg[2])),
        0x90 | 0x80 => Some(MidiEvent::Off(msg[1])),
        0xB0 if msg[1] == 64 => Some(MidiEvent::Pedal(msg[2] >= 64)),
        _ => None,
    }
}

impl MidiIn {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self { conn: None, tx, rx, last_scan: None, port_names: Vec::new() }
    }

    fn input() -> Option<MidiInput> {
        let mut m = MidiInput::new("Offbeat").ok()?;
        m.ignore(Ignore::All);
        Some(m)
    }

    pub fn connected(&self) -> Option<&str> {
        self.conn.as_ref().map(|c| c.0.as_str())
    }

    pub fn connect(&mut self, name: &str) -> bool {
        self.conn = None;
        let Some(input) = Self::input() else { return false };
        let Some(port) = input.ports().into_iter().find(|p| input.port_name(p).ok().as_deref() == Some(name)) else {
            return false;
        };
        let tx = self.tx.clone();
        let result = input.connect(
            &port,
            "offbeat-in",
            move |_, msg, _| {
                if let Some(ev) = parse(msg) {
                    let _ = tx.send((ev, Instant::now()));
                }
            },
            (),
        );
        match result {
            Ok(c) => {
                self.conn = Some((name.to_string(), c));
                true
            }
            Err(_) => false,
        }
    }

    /// Call every frame. Rescans devices every two seconds; connects to the preferred
    /// device (or the first one) and drops a connection whose device went away.
    pub fn tick(&mut self, preferred: Option<&str>) {
        if self.last_scan.map_or(false, |t| t.elapsed() < Duration::from_secs(2)) {
            return;
        }
        self.last_scan = Some(Instant::now());
        self.port_names = Self::input().map(|i| i.ports().iter().filter_map(|p| i.port_name(p).ok()).collect()).unwrap_or_default();
        if let Some(name) = self.connected().map(str::to_string) {
            if !self.port_names.contains(&name) {
                self.conn = None;
            }
        }
        if self.conn.is_none() {
            let pick = preferred.filter(|p| self.port_names.iter().any(|n| n == p)).map(str::to_string).or_else(|| self.port_names.first().cloned());
            if let Some(name) = pick {
                self.connect(&name);
            }
        }
    }

    pub fn poll(&mut self) -> Vec<(MidiEvent, Instant)> {
        self.rx.try_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_notes_and_pedal() {
        assert_eq!(parse(&[0x90, 60, 100]), Some(MidiEvent::On(60, 100)));
        assert_eq!(parse(&[0x93, 60, 0]), Some(MidiEvent::Off(60)));
        assert_eq!(parse(&[0x80, 60, 40]), Some(MidiEvent::Off(60)));
        assert_eq!(parse(&[0xB0, 64, 127]), Some(MidiEvent::Pedal(true)));
        assert_eq!(parse(&[0xB0, 64, 0]), Some(MidiEvent::Pedal(false)));
        assert_eq!(parse(&[0xB0, 7, 100]), None);
        assert_eq!(parse(&[0xF8]), None);
    }
}
