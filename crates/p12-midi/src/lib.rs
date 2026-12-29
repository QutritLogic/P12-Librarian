//! MIDI transport for a Prophet 12, built on `midir`.
//!
//! Requests are strictly one at a time: send a request, wait for the matching
//! reply (with a timeout), then move on. Flooding the synth with requests or
//! writes is the most common way bulk SysEx transfers go wrong.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use p12_core::sysex::{SYSEX_END, SYSEX_START};
use p12_core::{Location, Message, Program, channel, global, nrpn};

const CLIENT_NAME: &str = "p12-librarian";
/// Pause after each parameter change, so a long list doesn't flood the synth.
const NRPN_PACE: Duration = Duration::from_millis(5);
/// Port name pattern used when the caller doesn't specify one.
pub const DEFAULT_PORT_PATTERN: &str = "prophet 12";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not initialise MIDI: {0}")]
    Init(#[from] midir::InitError),
    #[error("no MIDI {kind} port matches {pattern:?}; available: {available:?}")]
    NoPort {
        kind: &'static str,
        pattern: String,
        available: Vec<String>,
    },
    #[error("MIDI {kind} pattern {pattern:?} matches several ports: {matches:?}")]
    AmbiguousPort {
        kind: &'static str,
        pattern: String,
        matches: Vec<String>,
    },
    #[error("could not connect to {0}")]
    Connect(String),
    #[error("could not send MIDI: {0}")]
    Send(#[from] midir::SendError),
    #[error(
        "timed out waiting for {0} (is MIDI SysEx Enable on and SysEx Cable set to this port?)"
    )]
    Timeout(String),
    #[error("{0} is in a Factory bank, which is read-only")]
    FactoryBank(Location),
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone)]
pub struct Ports {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

pub fn list_ports() -> Result<Ports> {
    let input = MidiInput::new(CLIENT_NAME)?;
    let output = MidiOutput::new(CLIENT_NAME)?;
    Ok(Ports {
        inputs: input
            .ports()
            .iter()
            .filter_map(|p| input.port_name(p).ok())
            .collect(),
        outputs: output
            .ports()
            .iter()
            .filter_map(|p| output.port_name(p).ok())
            .collect(),
    })
}

/// Picks the port whose name matches `pattern`: a port index, or a
/// case-insensitive substring that must match exactly one port.
fn select_port(kind: &'static str, names: &[String], pattern: &str) -> Result<usize> {
    if let Ok(index) = pattern.parse::<usize>()
        && index < names.len()
    {
        return Ok(index);
    }
    let needle = pattern.to_lowercase();
    let matches: Vec<usize> = (0..names.len())
        .filter(|&i| names[i].to_lowercase().contains(&needle))
        .collect();
    match matches.as_slice() {
        [index] => Ok(*index),
        [] => Err(Error::NoPort {
            kind,
            pattern: pattern.into(),
            available: names.to_vec(),
        }),
        _ => Err(Error::AmbiguousPort {
            kind,
            pattern: pattern.into(),
            matches: matches.iter().map(|&i| names[i].clone()).collect(),
        }),
    }
}

/// Reassembles complete SysEx messages from the input stream. Some backends
/// deliver long SysEx in chunks, and realtime bytes may be interleaved.
pub struct SysexAssembler {
    buffer: Vec<u8>,
    active: bool,
}

impl Default for SysexAssembler {
    fn default() -> Self {
        Self::new()
    }
}

impl SysexAssembler {
    pub fn new() -> Self {
        Self {
            buffer: Vec::new(),
            active: false,
        }
    }

    pub fn feed(&mut self, bytes: &[u8], mut emit: impl FnMut(Vec<u8>)) {
        for &b in bytes {
            match b {
                SYSEX_START => {
                    self.buffer.clear();
                    self.buffer.push(b);
                    self.active = true;
                }
                SYSEX_END if self.active => {
                    self.buffer.push(b);
                    self.active = false;
                    emit(std::mem::take(&mut self.buffer));
                }
                0xF8..=0xFF => {} // realtime bytes may appear anywhere
                0x80..=0xF7 => self.active = false, // any other status aborts SysEx
                _ if self.active => self.buffer.push(b),
                _ => {}
            }
        }
    }
}

/// Something done on the synth's panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FromSynth {
    /// A program was selected.
    Selected(Location),
    /// A parameter was changed.
    Changed(nrpn::Change),
}

/// Follows what is done on the synth's panel. With MIDI Program Change on (a
/// Global parameter), selecting a program sends Bank Select (CC 32) and then
/// Program Change; with MIDI Param Send on NRPN, turning a knob sends NRPN.
/// Both verified on a real synth.
#[derive(Default)]
pub struct Follower {
    status: u8,
    controller: Option<u8>,
    bank: Option<u8>,
    decoder: nrpn::Decoder,
}

impl Follower {
    /// Takes in MIDI input and reports what was done.
    pub fn feed(&mut self, bytes: &[u8], mut emit: impl FnMut(FromSynth)) {
        for &b in bytes {
            match b {
                0xF8..=0xFF => {} // realtime bytes may appear anywhere
                0x80..=0xF7 => {
                    self.status = b;
                    self.controller = None;
                }
                _ if self.status & 0xF0 == 0xB0 => match self.controller.take() {
                    None => self.controller = Some(b),
                    Some(32) => self.bank = Some(b),
                    Some(controller) => {
                        if let Some(change) = self.decoder.feed(&[self.status, controller, b]) {
                            emit(FromSynth::Changed(change));
                        }
                    }
                },
                _ if self.status & 0xF0 == 0xC0 => {
                    if let Some(location) = self.bank.and_then(|bank| Location::new(bank, b).ok()) {
                        emit(FromSynth::Selected(location));
                    }
                }
                _ => {}
            }
        }
    }
}

/// The connection to the synth, which playing shares with everything else.
type Output = Arc<Mutex<MidiOutputConnection>>;

fn send_to(output: &Output, message: &[u8]) -> Result<()> {
    let mut output = output.lock().unwrap_or_else(PoisonError::into_inner);
    output.send(message)?;
    Ok(())
}

/// Plays the synth, also while it is being read or written: a note goes between
/// two messages, not waiting for the reply to one.
#[derive(Clone)]
pub struct Player(Output);

impl Player {
    /// Sends a note, pressure, pitch bend or controller message. Anything that
    /// could change what the synth has stored is left out (see
    /// `channel::playable`).
    pub fn send(&self, message: &[u8]) -> Result<()> {
        let channel = message.first().map_or(1, |status| (status & 0x0F) + 1);
        match channel::playable(message, channel) {
            Some(message) => send_to(&self.0, &message),
            None => Ok(()),
        }
    }
}

/// Changes parameters of the sound being edited, also while the synth is being
/// read or written, for modulation that has to keep time.
#[derive(Clone)]
pub struct Modulator(Output);

impl Modulator {
    /// Sets a parameter of the sound by NRPN on `channel` (1-16). The Global
    /// settings are left alone, and nothing is stored.
    pub fn send_nrpn(&self, channel: u8, number: u16, value: u16) -> Result<()> {
        if number >= global::NRPN {
            return Ok(());
        }
        send_nrpn_to(&self.0, channel, number, value)
    }
}

/// An NRPN's messages, with nothing else that uses the connection between them.
fn send_nrpn_to(output: &Output, channel: u8, number: u16, value: u16) -> Result<()> {
    let mut output = output.lock().unwrap_or_else(PoisonError::into_inner);
    for message in nrpn::messages(channel, number, value) {
        output.send(&message)?;
    }
    Ok(())
}

/// A keyboard or controller being listened to; dropping it stops.
pub struct Keyboard {
    _connection: MidiInputConnection<()>,
}

/// Calls `listener` (on the MIDI input thread) with each message from the input
/// named `port`, leaving out SysEx, clock and active sensing.
pub fn listen(port: &str, mut listener: impl FnMut(&[u8]) + Send + 'static) -> Result<Keyboard> {
    let mut input = MidiInput::new(CLIENT_NAME)?;
    input.ignore(Ignore::All);
    let ports = input.ports();
    let found = ports
        .iter()
        .find(|p| input.port_name(p).is_ok_and(|name| name == port))
        .ok_or_else(|| Error::Connect(port.to_string()))?
        .clone();
    input
        .connect(&found, "p12-keys", move |_, bytes, _| listener(bytes), ())
        .map(|connection| Keyboard {
            _connection: connection,
        })
        .map_err(|e| Error::Connect(e.to_string()))
}

pub struct Synth {
    _input: MidiInputConnection<()>,
    output: Output,
    incoming: Receiver<Vec<u8>>,
    /// How long to wait for each reply.
    pub timeout: Duration,
}

impl Synth {
    pub fn connect(input_pattern: &str, output_pattern: &str) -> Result<Self> {
        Self::connect_following(input_pattern, output_pattern, |_| {})
    }

    /// As `connect`, also calling `listener` (on the MIDI input thread) with
    /// what is done on the synth's panel.
    pub fn connect_following(
        input_pattern: &str,
        output_pattern: &str,
        mut listener: impl FnMut(FromSynth) + Send + 'static,
    ) -> Result<Self> {
        let mut input = MidiInput::new(CLIENT_NAME)?;
        input.ignore(Ignore::None); // midir drops SysEx by default
        let in_ports = input.ports();
        let in_names: Vec<String> = in_ports
            .iter()
            .filter_map(|p| input.port_name(p).ok())
            .collect();
        let in_port = &in_ports[select_port("input", &in_names, input_pattern)?];

        let output = MidiOutput::new(CLIENT_NAME)?;
        let out_ports = output.ports();
        let out_names: Vec<String> = out_ports
            .iter()
            .filter_map(|p| output.port_name(p).ok())
            .collect();
        let out_port = &out_ports[select_port("output", &out_names, output_pattern)?];

        let (tx, incoming) = mpsc::channel();
        let mut assembler = SysexAssembler::new();
        let mut follower = Follower::default();
        let input = input
            .connect(
                in_port,
                "p12-in",
                move |_timestamp, bytes, _| {
                    follower.feed(bytes, &mut listener);
                    assembler.feed(bytes, |msg| {
                        let _ = tx.send(msg);
                    })
                },
                (),
            )
            .map_err(|e| Error::Connect(e.to_string()))?;
        let output = output
            .connect(out_port, "p12-out")
            .map_err(|e| Error::Connect(e.to_string()))?;

        Ok(Self {
            _input: input,
            output: Arc::new(Mutex::new(output)),
            incoming,
            timeout: Duration::from_secs(2),
        })
    }

    pub fn send(&mut self, message: &Message) -> Result<()> {
        send_to(&self.output, &message.to_bytes())
    }

    /// A handle to play the synth with.
    pub fn player(&self) -> Player {
        Player(Arc::clone(&self.output))
    }

    pub fn modulator(&self) -> Modulator {
        Modulator(Arc::clone(&self.output))
    }

    /// Sends `request` and waits for the first reply that `accept` maps to a value.
    fn request<T>(
        &mut self,
        request: &Message,
        what: &str,
        mut accept: impl FnMut(Message) -> Option<T>,
    ) -> Result<T> {
        while self.incoming.try_recv().is_ok() {} // discard stale messages
        self.send(request)?;
        let deadline = Instant::now() + self.timeout;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            match self.incoming.recv_timeout(remaining) {
                Ok(bytes) => {
                    if let Some(value) = Message::parse(&bytes).ok().and_then(&mut accept) {
                        return Ok(value);
                    }
                }
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                    return Err(Error::Timeout(what.to_string()));
                }
            }
        }
    }

    /// Returns the OS version bytes from the Device Inquiry reply, e.g. `[1, 4, 2]`.
    pub fn identify(&mut self) -> Result<Vec<u8>> {
        self.request(
            &Message::DeviceInquiry,
            "device inquiry reply",
            |m| match m {
                Message::DeviceInquiryReply { version } => Some(version),
                _ => None,
            },
        )
    }

    /// Reads one stored program, retrying once on timeout.
    pub fn fetch_program(&mut self, location: Location) -> Result<Program> {
        let request = Message::RequestProgram(location);
        let what = format!("program {location}");
        let accept = |m| match m {
            Message::ProgramDump {
                location: l,
                program,
            } if l == location => Some(program),
            _ => None,
        };
        match self.request(&request, &what, accept) {
            Err(Error::Timeout(_)) => self.request(&request, &what, accept),
            result => result,
        }
    }

    pub fn fetch_edit_buffer(&mut self) -> Result<Program> {
        self.request(&Message::RequestEditBuffer, "edit buffer", |m| match m {
            Message::EditBufferDump(program) => Some(program),
            _ => None,
        })
    }

    /// Writes a program into a User slot, then waits `settle` so the synth
    /// can finish storing it before the next message arrives.
    pub fn write_program(
        &mut self,
        location: Location,
        program: &Program,
        settle: Duration,
    ) -> Result<()> {
        if !location.is_user() {
            return Err(Error::FactoryBank(location));
        }
        self.send(&Message::ProgramDump {
            location,
            program: program.clone(),
        })?;
        thread::sleep(settle);
        Ok(())
    }

    /// The Global parameters as sent by the synth: one byte per parameter.
    pub fn fetch_globals(&mut self) -> Result<Vec<u8>> {
        self.request(&Message::RequestGlobals, "global parameters", |m| match m {
            Message::GlobalsDump(nibbles) => Some(nibbles),
            _ => None,
        })
    }

    /// Sets a parameter by NRPN on `channel` (1-16). This changes the sound
    /// being edited on the synth; nothing is stored.
    pub fn send_nrpn(&mut self, channel: u8, number: u16, value: u16) -> Result<()> {
        send_nrpn_to(&self.output, channel, number, value)?;
        thread::sleep(NRPN_PACE);
        Ok(())
    }

    /// Sends a Note On; `channel` is 1-16.
    pub fn note_on(&mut self, channel: u8, note: u8, velocity: u8) -> Result<()> {
        send_to(
            &self.output,
            &[
                0x90 | (channel.clamp(1, 16) - 1),
                note & 0x7F,
                velocity & 0x7F,
            ],
        )
    }

    /// Sends a Note Off; `channel` is 1-16.
    pub fn note_off(&mut self, channel: u8, note: u8) -> Result<()> {
        send_to(
            &self.output,
            &[0x80 | (channel.clamp(1, 16) - 1), note & 0x7F, 0],
        )
    }

    /// Loads a program into the edit buffer for auditioning; nothing is stored.
    pub fn send_edit_buffer(&mut self, program: &Program) -> Result<()> {
        self.send(&Message::EditBufferDump(program.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect(chunks: &[&[u8]]) -> Vec<Vec<u8>> {
        let mut assembler = SysexAssembler::new();
        let mut out = Vec::new();
        for chunk in chunks {
            assembler.feed(chunk, |m| out.push(m));
        }
        out
    }

    #[test]
    fn assembles_chunked_sysex_with_realtime() {
        let out = collect(&[
            &[0xF0, 0x01],
            &[0xF8, 0x2A, 0x06],
            &[0xF7, 0x90, 0x40, 0x7F],
        ]);
        assert_eq!(out, vec![vec![0xF0, 0x01, 0x2A, 0x06, 0xF7]]);
    }

    #[test]
    fn drops_sysex_aborted_by_status_byte() {
        let out = collect(&[&[0xF0, 0x01, 0x90, 0x40, 0xF7], &[0xF0, 0x02, 0xF7]]);
        assert_eq!(out, vec![vec![0xF0, 0x02, 0xF7]]);
    }

    #[test]
    fn follows_the_panel() {
        let mut follower = Follower::default();
        let mut feed = |bytes: &[u8]| {
            let mut out = Vec::new();
            follower.feed(bytes, |event| match event {
                FromSynth::Selected(l) => out.push(l.to_string()),
                FromSynth::Changed(c) => out.push(format!("{}={}", c.number, c.value)),
            });
            out
        };
        // Without a Bank Select the slot isn't known.
        assert!(feed(&[0xC0, 4]).is_empty());
        assert_eq!(feed(&[0xB0, 32, 1, 0xC0, 97]), ["U2:98"]);
        // Separate deliveries, other channels, realtime bytes in between.
        assert!(feed(&[0xB5, 32]).is_empty());
        assert!(feed(&[0xF8, 4]).is_empty());
        assert_eq!(feed(&[0xC5, 0xF8, 0]), ["F1:01"]);
        // Notes and SysEx are neither.
        assert!(feed(&[0x90, 32, 3, 0xF0, 0x01, 0x2A, 0xF7]).is_empty());
        assert!(feed(&[0xC0, 99]).is_empty());
        // A parameter change, also with running status.
        assert_eq!(feed(&[0xB0, 99, 4, 98, 90, 6, 1, 38, 2]), ["602=130"]);
    }

    #[test]
    fn selects_ports() {
        let names = [
            "Midi Through:0".to_string(),
            "Prophet 12:Prophet 12 MIDI 1 24:0".to_string(),
        ];
        assert_eq!(
            select_port("input", &names, DEFAULT_PORT_PATTERN).unwrap(),
            1
        );
        assert_eq!(select_port("input", &names, "0").unwrap(), 0);
        assert!(matches!(
            select_port("input", &names, "midi"),
            Err(Error::AmbiguousPort { .. })
        ));
        assert!(matches!(
            select_port("input", &names, "korg"),
            Err(Error::NoPort { .. })
        ));
    }
}
