//! A simulated Prophet 12 for testing P12 Studio without the synth. It
//! opens virtual MIDI ports named "Prophet 12 Simulator" and answers the
//! app's SysEx like the real synth: Device Inquiry, program and edit buffer
//! requests, the Global parameters, and program dumps written to the User
//! banks. Parameter changes (NRPN) are applied to the edit buffer and printed,
//! and typing `lpf.frequency=80` sends one as from the synth's knobs. Type a
//! slot such as `U2:38`, or `+` or `-`, and Enter to select a
//! program as from the synth's panel, `play 90 3C 64` to send any MIDI bytes as
//! from its keys and wheels, or `init` to load a basic patch, which the synth
//! says nothing about. Virtual ports exist on macOS (CoreMIDI) and Linux (ALSA), not on
//! Windows.

// On Windows `run` only reports that, so the simulator itself goes unused.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use clap::Parser;
use p12_core::location::{BANKS, bank_name};
use p12_core::nrpn;
use p12_core::param::{self, Layer};
use p12_core::syx::{self, Entry};
use p12_core::{Location, Message, Program, arp, channel, global};

/// A simulated Prophet 12 on virtual MIDI ports, for testing P12 Studio
/// without the synth. Start it, then start the app: it connects by itself.
/// Quit with Ctrl+C.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Name of the virtual MIDI ports. The app looks for "Prophet 12" in port names.
    #[arg(long, default_value = "Prophet 12 Simulator")]
    name: String,
    /// .syx files whose programs replace the generated ones in their slots,
    /// e.g. a backup made from a real synth.
    #[arg(long = "load", value_name = "FILE")]
    load: Vec<PathBuf>,
    /// Keep the simulator's programs in this .syx file: read at start if it
    /// exists, saved again after every write, so writes survive a restart.
    #[arg(long, value_name = "FILE")]
    state: Option<PathBuf>,
    /// Milliseconds before each reply, roughly like the real synth.
    #[arg(long, default_value_t = 15)]
    delay_ms: u64,
    /// OS version reported to the app.
    #[arg(long, default_value = "1.4.2")]
    os: String,
    /// Fail every Nth write: the slot keeps its old program, so the app's
    /// verification reports it. 0 = never.
    #[arg(long, default_value_t = 0, value_name = "N")]
    fail_every: usize,
    /// Also log every program read, not only writes and other requests.
    #[arg(short, long)]
    verbose: bool,
}

/// What the simulated synth holds.
struct Synth {
    programs: BTreeMap<Location, Program>,
    edit_buffer: Program,
    /// The other of the two sounds its Compare button goes between, once it has
    /// been pressed: the saved one, or while that is on, the one being edited.
    compared: Option<Program>,
    /// Compare is on.
    comparing: bool,
    writes: usize,
    globals: Vec<u8>,
}

/// The clock messages in a quarter note.
const CLOCKS: u32 = 24;

/// The MIDI clock received, for the log.
#[derive(Default)]
struct Clock {
    /// When the last one came, in microseconds.
    last: Option<u64>,
    count: u32,
    /// The time the intervals since the last report add up to, and the shortest
    /// and longest of them.
    total: u64,
    shortest: u64,
    longest: u64,
}

impl Clock {
    /// Takes in a message that came `at`, and returns what there is to say:
    /// Start, Continue and Stop, and each four beats the tempo and how even it
    /// was.
    fn feed(&mut self, at: u64, message: &[u8]) -> Option<String> {
        if !channel::is_clock(message) {
            return None;
        }
        let what = match message[0] {
            0xFA => "start",
            0xFB => "continue",
            0xFC => "stop",
            _ => return self.tick(at),
        };
        *self = Self::default();
        Some(format!("Clock {what}"))
    }

    fn tick(&mut self, at: u64) -> Option<String> {
        let interval = at.saturating_sub(self.last.replace(at)?);
        if self.count == 0 {
            (self.total, self.shortest, self.longest) = (0, u64::MAX, 0);
        }
        self.count += 1;
        self.total += interval;
        self.shortest = self.shortest.min(interval);
        self.longest = self.longest.max(interval);
        if self.count < 4 * CLOCKS {
            return None;
        }
        self.count = 0;
        let ms = |us: u64| us as f64 / 1000.0;
        Some(format!(
            "Clock at {:.1} BPM, {:.2} to {:.2} ms apart",
            4.0 * 60_000_000.0 / self.total.max(1) as f64,
            ms(self.shortest),
            ms(self.longest)
        ))
    }
}

// ───────────────────────────── Generated programs ─────────────────────────────

/// A small, fixed pseudo-random sequence, so every run starts the same.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[(self.next() % items.len() as u64) as usize]
    }
}

const ADJECTIVES: &[&str] = &[
    "Warm", "Glass", "Dark", "Soft", "Wide", "Bright", "Dusty", "Hollow", "Velvet", "Cold",
    "Analog", "Rising", "Broken", "Slow", "Deep", "Tiny", "Wobbly", "Shimmer", "Metal", "Airy",
];
const NOUNS: &[&str] = &[
    "Pad", "Bass", "Lead", "Bell", "Strings", "Brass", "Pluck", "Keys", "Choir", "Arp", "Drone",
    "Sweep", "Organ", "Sync", "Split", "Swell", "Noise", "Piano", "Flute", "Texture",
];

/// A program with made-up parameter values and a name, and a Layer B that's
/// either a copy of Layer A or another made-up layer.
fn generated_program(rng: &mut Rng) -> Program {
    let a = generated_layer(rng);
    if rng.next().is_multiple_of(3) {
        a.with_layer_b_from(&generated_layer(rng))
    } else {
        a.with_layer_b_from(&a)
    }
}

/// Made-up parameter values (0-127) with a made-up name.
fn generated_layer(rng: &mut Rng) -> Program {
    let bytes: Vec<u8> = (0..p12_core::pack::PROGRAM_SIZE)
        .map(|_| (rng.next() % 128) as u8)
        .collect();
    let mut program = Program::from_bytes(&bytes).expect("right size");
    let name = format!("{} {}", rng.pick(ADJECTIVES), rng.pick(NOUNS));
    program.set_name(&name).expect("valid name");
    program
}

/// All eight banks of made-up programs. The last ten slots of U4 repeat
/// programs from U1, some renamed, so the app finds duplicates.
fn generated_banks() -> BTreeMap<Location, Program> {
    let mut rng = Rng(0x5eed_1234_abcd_0012);
    let mut programs: BTreeMap<Location, Program> = (0..BANKS)
        .flat_map(Location::bank_locations)
        .map(|location| (location, generated_program(&mut rng)))
        .collect();
    for i in 0..10 {
        let from = Location::new(0, i * 3).expect("valid");
        let mut copy = programs[&from].clone();
        if i % 2 == 1 {
            copy.set_name(&format!("Copy {}", i + 1))
                .expect("valid name");
        }
        programs.insert(Location::new(3, 89 + i).expect("valid"), copy);
    }
    programs
}

/// A program with every value at nought, as for the panel's Basic Patch.
fn basic_program() -> Program {
    let mut program = Program::from_bytes(&[0; p12_core::pack::PROGRAM_SIZE]).expect("right size");
    program.set_name("Basic Program").expect("valid name");
    program.with_layer_b_from(&program)
}

/// Puts the programs stored in a .syx file into their slots. Returns how many.
fn load(programs: &mut BTreeMap<Location, Program>, path: &Path) -> Result<usize> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let mut count = 0;
    for entry in syx::parse(&bytes) {
        if let Entry::Message(Message::ProgramDump { location, program }) = entry {
            programs.insert(location, program);
            count += 1;
        }
    }
    Ok(count)
}

fn save(programs: &BTreeMap<Location, Program>, path: &Path) -> Result<()> {
    let messages: Vec<Message> = programs
        .iter()
        .map(|(location, program)| Message::ProgramDump {
            location: *location,
            program: program.clone(),
        })
        .collect();
    std::fs::write(path, syx::encode(&messages))
        .with_context(|| format!("writing {}", path.display()))
}

// ───────────────────────────── Selecting on the panel ─────────────────────────

/// Something for the simulated synth to act on.
enum Event {
    Sysex(Vec<u8>),
    /// A parameter change received by NRPN.
    Changed(nrpn::Change),
    /// A program selected by Bank Select and Program Change.
    Selected(Location),
    /// A line typed to the simulator.
    Typed(String),
}

/// The slot a typed line selects: a location, or `+` or `-` for the next or
/// previous program in the bank.
fn typed_location(current: Location, line: &str) -> Option<Location> {
    let step = |program: Option<u8>| Location::new(current.bank(), program?).ok();
    match line.trim() {
        "+" => step(current.program().checked_add(1)),
        "-" => step(current.program().checked_sub(1)),
        other => other.parse().ok(),
    }
}

/// Presses the Compare button. As on the synth, nothing of it is sent, and what
/// is changed while it is on stays in the sound compared with.
fn compare(synth: &mut Synth, current: Location) {
    let saved = || synth.programs[&current].clone();
    let other = synth.compared.take().unwrap_or_else(saved);
    synth.compared = Some(std::mem::replace(&mut synth.edit_buffer, other));
    synth.comparing = !synth.comparing;
}

/// Puts another sound in the edit buffer, which ends Compare.
fn load_sound(synth: &mut Synth, sound: Program) {
    synth.edit_buffer = sound;
    synth.compared = None;
    synth.comparing = false;
}

/// Loads `location` into the edit buffer and returns the MIDI the synth sends
/// when it is selected on its panel: Bank Select, then Program Change.
fn select(synth: &mut Synth, location: Location) -> ([u8; 3], [u8; 2]) {
    let program = synth.programs[&location].clone();
    load_sound(synth, program);
    ([0xB0, 32, location.bank()], [0xC0, location.program()])
}

// ───────────────────────────── Answering the app ─────────────────────────────

/// `program` as OS 1.4.2 stores it: with 0 in a byte of each layer, which the
/// edit buffer keeps (see `Program::is_stored_as`).
fn stored(program: &Program) -> Program {
    let mut data = *program.as_bytes();
    data[440] = 0;
    data[952] = 0;
    Program::from_bytes(&data).expect("the same size")
}

/// One byte per Global parameter, as OS 1.4.2.3 sends them (26 bytes). Only
/// the MIDI channel (1) and MIDI Param Send and Receive (NRPN) are used.
fn globals() -> Vec<u8> {
    let mut data = vec![0; 26];
    // Master tune in the middle.
    data[0] = 12;
    data[1] = 50;
    // Screen saver on.
    data[22] = 1;
    data[p12_core::sysex::GLOBAL_MIDI_CHANNEL] = 1;
    data[p12_core::sysex::GLOBAL_PARAM_SEND] = p12_core::sysex::PARAM_NRPN;
    data[p12_core::sysex::GLOBAL_PARAM_RECEIVE] = p12_core::sysex::PARAM_NRPN;
    data[p12_core::sysex::GLOBAL_PROGRAM_CHANGE] = 1;
    data
}

/// The MIDI the synth sends for a typed line such as `lpf.frequency=80`, as
/// when a knob is turned on its panel.
fn typed_knob(line: &str) -> Option<[[u8; 3]; 4]> {
    let (name, value) = line.trim().split_once('=')?;
    let parameter = param::find(name).ok()?;
    let value = parameter.parse(value).ok()?;
    Some(nrpn::messages(
        1,
        parameter.number,
        parameter.to_wire(value),
    ))
}

/// The MIDI bytes of a typed line such as `play 90 3C 64`: what the synth sends
/// when its keys or wheels are played.
fn typed_bytes(line: &str) -> Option<Vec<u8>> {
    let bytes = line.trim().strip_prefix("play ")?.split_whitespace();
    bytes.map(|b| u8::from_str_radix(b, 16).ok()).collect()
}

/// Takes in a parameter change, to the sound or to a Global setting.
fn apply(synth: &mut Synth, change: nrpn::Change) {
    let Some(index) = change.number.checked_sub(global::NRPN) else {
        synth.edit_buffer.apply_nrpn(change.number, change.value);
        return;
    };
    let byte = synth.globals.get_mut(usize::from(index));
    if let (Some(byte), Ok(value)) = (byte, u8::try_from(change.value)) {
        *byte = value;
    }
}

/// What a received parameter change says, e.g. "Layer A lpf.frequency = 80".
/// What a message from a keyboard does, for the log. The controllers that make
/// up NRPN are shown as the parameter change they are part of.
fn played(bytes: &[u8]) -> Option<String> {
    let channel = (bytes.first()? & 0x0F) + 1;
    let data = |i: usize| bytes.get(i).copied().unwrap_or(0);
    let what = match bytes.first()? & 0xF0 {
        0x90 if data(2) > 0 => format!("Note on {} velocity {}", data(1), data(2)),
        0x80 | 0x90 => format!("Note off {}", data(1)),
        0xB0 if !matches!(data(1), 6 | 38 | 98..=101) => {
            format!("Controller {} = {}", data(1), data(2))
        }
        0xC0 => format!("Program change {}", data(1)),
        0xD0 => format!("Pressure {}", data(1)),
        0xE0 => format!(
            "Pitch bend {}",
            u16::from(data(1)) | u16::from(data(2)) << 7
        ),
        _ => return None,
    };
    Some(format!("{what} (channel {channel})"))
}

fn change_text(change: nrpn::Change) -> String {
    if let Some(setting) = global::by_number(change.number) {
        let value = setting
            .from_wire(change.value)
            .map_or_else(|| change.value.to_string(), |v| setting.describe(v));
        return format!("{} = {value}", setting.name);
    }
    if let Some(place) = arp::place(change.number) {
        let what = if place.velocity { "velocity" } else { "note" };
        return format!(
            "Layer {:?} arp step {} {what} = {}",
            place.layer,
            place.step + 1,
            change.value
        );
    }
    let known = param::by_number(change.number)
        .and_then(|(p, layer)| Some((p, layer, p.from_wire(change.value)?)));
    match known {
        Some((p, layer, value)) => {
            let layer = match layer {
                Layer::A => "A",
                Layer::B => "B",
            };
            format!("Layer {layer} {} = {}", p.name, p.describe(value))
        }
        None => format!(
            "NRPN {} = {} (not a sound parameter)",
            change.number, change.value
        ),
    }
}

/// What the synth sends back for one incoming SysEx message, if anything.
fn answer(synth: &mut Synth, cli: &Cli, bytes: &[u8]) -> Option<Message> {
    let message = match Message::parse(bytes) {
        Ok(message) => message,
        Err(e) => {
            println!("  ignored a SysEx message ({e})");
            return None;
        }
    };
    match message {
        Message::DeviceInquiry => {
            println!("Device Inquiry: answering OS {}", cli.os);
            let version = cli.os.split('.').filter_map(|p| p.parse().ok()).collect();
            Some(Message::DeviceInquiryReply { version })
        }
        Message::RequestProgram(location) => {
            let program = synth.programs.get(&location)?.clone();
            if cli.verbose {
                println!("Read {location} {}", program.name());
            }
            Some(Message::ProgramDump { location, program })
        }
        Message::RequestEditBuffer => {
            println!("Edit buffer requested: {}", synth.edit_buffer.name());
            Some(Message::EditBufferDump(synth.edit_buffer.clone()))
        }
        Message::RequestGlobals => {
            println!("Global parameters requested");
            Some(Message::GlobalsDump(synth.globals.clone()))
        }
        Message::ProgramDump { location, program } => {
            synth.writes += 1;
            // As OS 1.4.2.3 does, whichever slot the program is for.
            if location.is_user() {
                load_sound(synth, program.clone());
            }
            if !location.is_user() {
                println!("Write to {location} ignored: Factory banks are read-only");
            } else if cli.fail_every > 0 && synth.writes.is_multiple_of(cli.fail_every) {
                println!(
                    "Write to {location} {} DROPPED (--fail-every {})",
                    program.name(),
                    cli.fail_every
                );
            } else {
                println!("Wrote {location} {}", program.name());
                synth.programs.insert(location, stored(&program));
                if let Some(path) = &cli.state
                    && let Err(e) = save(&synth.programs, path)
                {
                    println!("  could not save the state: {e:#}");
                }
            }
            None
        }
        Message::EditBufferDump(program) => {
            println!("Loaded into the edit buffer: {}", program.name());
            load_sound(synth, program);
            None
        }
        Message::GlobalsDump(_) | Message::DeviceInquiryReply { .. } => None,
    }
}

#[cfg(unix)]
fn run(cli: Cli) -> Result<()> {
    use midir::os::unix::{VirtualInput, VirtualOutput};
    use midir::{Ignore, MidiInput, MidiOutput};
    use std::sync::mpsc;

    let mut programs = generated_banks();
    if let Some(path) = &cli.state
        && path.exists()
    {
        println!(
            "State: {} programs from {}",
            load(&mut programs, path)?,
            path.display()
        );
    }
    for path in &cli.load {
        println!(
            "Loaded {} programs from {}",
            load(&mut programs, path)?,
            path.display()
        );
    }
    let edit_buffer = programs[&Location::new(0, 0).expect("valid")].clone();
    let mut synth = Synth {
        compared: None,
        comparing: false,
        programs,
        edit_buffer,
        writes: 0,
        globals: globals(),
    };

    // The simulator's output is the app's input, and the other way round.
    let mut output = MidiOutput::new(&cli.name)?
        .create_virtual(&cli.name)
        .map_err(|e| anyhow::anyhow!("creating the virtual output port: {e}"))?;
    let (tx, incoming) = mpsc::channel::<Event>();
    let mut assembler = p12_midi::SysexAssembler::new();
    let mut decoder = nrpn::Decoder::default();
    let mut clock = Clock::default();
    let mut bank = 0;
    let mut input = MidiInput::new(&cli.name)?;
    input.ignore(Ignore::None);
    let typed = tx.clone();
    let _input = input
        .create_virtual(
            &cli.name,
            move |at, bytes, _| {
                if let Some(text) = clock.feed(at, bytes) {
                    println!("{text}");
                }
                // Notes from auditioning and parameter changes come as plain MIDI.
                if let Some(change) = decoder.feed(bytes) {
                    println!("{}", change_text(change));
                    let _ = tx.send(Event::Changed(change));
                }
                if let Some(text) = played(bytes) {
                    println!("{text}");
                }
                match *bytes {
                    [status, 32, value] if status & 0xF0 == 0xB0 => bank = value,
                    [status, program] if status & 0xF0 == 0xC0 => {
                        if let Ok(location) = Location::new(bank, program) {
                            let _ = tx.send(Event::Selected(location));
                        }
                    }
                    _ => {}
                }
                assembler.feed(bytes, |message| {
                    let _ = tx.send(Event::Sysex(message));
                })
            },
            (),
        )
        .map_err(|e| anyhow::anyhow!("creating the virtual input port: {e}"))?;

    let banks: Vec<String> = (0..BANKS).map(bank_name).collect();
    println!(
        "Simulating a Prophet 12 on the MIDI ports \"{}\" ({}). Start P12 Studio; it connects by itself. Ctrl+C quits.",
        cli.name,
        banks.join(" ")
    );
    println!(
        "Type a slot such as U2:38, or + or -, to select it as on the synth, or lpf.frequency=80 to turn a knob."
    );
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let _ = typed.send(Event::Typed(line));
        }
    });
    let mut current = Location::new(0, 0).expect("valid");
    for event in incoming {
        match event {
            Event::Changed(change) => apply(&mut synth, change),
            // The synth doesn't send back what it was told.
            Event::Selected(location) => {
                if synth.globals[p12_core::sysex::GLOBAL_PROGRAM_CHANGE] != 0 {
                    current = location;
                    select(&mut synth, location);
                    println!("Selected {location} {}", synth.edit_buffer.name());
                }
            }
            Event::Sysex(bytes) => {
                if let Some(reply) = answer(&mut synth, &cli, &bytes) {
                    std::thread::sleep(Duration::from_millis(cli.delay_ms));
                    output.send(&reply.to_bytes())?;
                }
            }
            Event::Typed(line) if line.contains('=') => match typed_knob(&line) {
                Some(messages) => {
                    let mut decoder = nrpn::Decoder::default();
                    for message in messages {
                        if let Some(change) = decoder.feed(&message) {
                            synth.edit_buffer.apply_nrpn(change.number, change.value);
                        }
                        output.send(&message)?;
                    }
                    println!("Turned {}", line.trim());
                }
                None => println!("Not a parameter and value: {line}"),
            },
            Event::Typed(line) if line.starts_with("play ") => match typed_bytes(&line) {
                Some(bytes) => output.send(&bytes)?,
                None => println!("Not MIDI bytes: {line}"),
            },
            Event::Typed(line) if line.trim() == "init" => {
                load_sound(&mut synth, basic_program());
                println!("Loaded a basic patch");
            }
            Event::Typed(line) if line.trim() == "compare" => {
                compare(&mut synth, current);
                println!("Compare {}", if synth.comparing { "on" } else { "off" });
            }
            Event::Typed(line) => match typed_location(current, &line) {
                Some(location) => {
                    current = location;
                    let (bank, program) = select(&mut synth, location);
                    output.send(&bank)?;
                    output.send(&program)?;
                    println!("Selected {location} {}", synth.edit_buffer.name());
                }
                None => println!("Not a slot: {line}"),
            },
        }
    }
    Ok(())
}

#[cfg(not(unix))]
fn run(_cli: Cli) -> Result<()> {
    anyhow::bail!(
        "The simulator needs virtual MIDI ports, which Windows doesn't have. Use macOS or Linux."
    )
}

fn main() -> Result<()> {
    run(Cli::parse())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cli() -> Cli {
        Cli::parse_from(["p12-sim", "--fail-every", "2"])
    }

    #[test]
    fn generated_banks_fill_every_slot_with_duplicates_in_u4() {
        let programs = generated_banks();
        assert_eq!(programs.len(), 8 * 99);
        let u1 = &programs[&Location::new(0, 0).unwrap()];
        let u4 = &programs[&Location::new(3, 89).unwrap()];
        assert_eq!(u1, u4);
        // Renamed copies are still the same sound.
        let renamed = &programs[&Location::new(3, 90).unwrap()];
        assert_eq!(renamed.name(), "Copy 2");
        assert_eq!(
            renamed.fingerprint(),
            programs[&Location::new(0, 3).unwrap()].fingerprint()
        );
        // The same every run.
        assert_eq!(
            generated_banks()[&Location::new(2, 50).unwrap()],
            programs[&Location::new(2, 50).unwrap()]
        );
    }

    #[test]
    fn compare_keeps_two_sounds_apart() {
        let programs = generated_banks();
        let at = Location::new(0, 0).unwrap();
        let mut synth = Synth {
            edit_buffer: programs[&at].clone(),
            programs,
            compared: None,
            comparing: false,
            writes: 0,
            globals: Vec::new(),
        };
        let turn = |synth: &mut Synth, value| synth.edit_buffer.set_value(90, value);
        let cutoff = |synth: &Synth| synth.edit_buffer.value(90);
        let saved = cutoff(&synth);
        turn(&mut synth, 11);
        compare(&mut synth, at);
        assert_eq!(cutoff(&synth), saved);
        turn(&mut synth, 12);
        compare(&mut synth, at);
        assert_eq!(cutoff(&synth), Some(11));
        compare(&mut synth, at);
        assert_eq!(cutoff(&synth), Some(12));
        // Loading a program ends it.
        select(&mut synth, at);
        assert!(!synth.comparing && cutoff(&synth) == saved);
    }

    #[test]
    fn typed_lines_turn_knobs() {
        assert_eq!(typed_knob("osc1.shape=saw"), Some(nrpn::messages(1, 3, 1)));
        assert_eq!(typed_knob("osc1.shape=nothing"), None);
        assert_eq!(typed_knob("U1:01"), None);
    }

    #[test]
    fn typed_lines_play() {
        assert_eq!(typed_bytes("play 90 3c 64"), Some(vec![0x90, 60, 100]));
        assert_eq!(typed_bytes("play 90 xx"), None);
        assert_eq!(typed_bytes("U1:01"), None);
    }

    #[test]
    fn typed_lines_select_slots() {
        let at = |s: &str| s.parse::<Location>().unwrap();
        assert_eq!(typed_location(at("U1:01"), " u2:38 "), Some(at("U2:38")));
        assert_eq!(typed_location(at("U2:38"), "+"), Some(at("U2:39")));
        assert_eq!(typed_location(at("U2:38"), "-"), Some(at("U2:37")));
        // As on the synth, there's no stepping past either end of a bank.
        assert_eq!(typed_location(at("U2:99"), "+"), None);
        assert_eq!(typed_location(at("U2:01"), "-"), None);
    }

    #[test]
    fn names_parameter_changes() {
        let change = |number, value| nrpn::Change {
            channel: 1,
            number,
            value,
        };
        assert_eq!(change_text(change(602, 80)), "Layer B lpf.frequency = 80");
        assert_eq!(change_text(change(98, 24)), "Layer A feedback.tuning = 24");
        assert_eq!(change_text(change(1048, 1)), "global.program-change = on");
        assert!(change_text(change(900, 1)).contains("not a sound parameter"));
    }

    #[test]
    fn answers_like_the_synth() {
        let cli = cli();
        let programs = generated_banks();
        let edit_buffer = programs[&Location::new(0, 0).unwrap()].clone();
        let mut synth = Synth {
            compared: None,
            comparing: false,
            programs,
            edit_buffer,
            writes: 0,
            globals: globals(),
        };
        let ask = |synth: &mut Synth, m: Message| answer(synth, &cli, &m.to_bytes());

        assert_eq!(
            ask(&mut synth, Message::DeviceInquiry),
            Some(Message::DeviceInquiryReply {
                version: vec![1, 4, 2]
            })
        );
        let u2 = Location::new(1, 4).unwrap();
        let Some(Message::ProgramDump { location, program }) =
            ask(&mut synth, Message::RequestProgram(u2))
        else {
            panic!("no program dump")
        };
        assert_eq!(location, u2);

        // Writes: the first is stored, the second dropped (--fail-every 2),
        // and Factory banks are never written.
        let mut data = *program.as_bytes();
        data[440] = 127;
        let mut new = Program::from_bytes(&data).unwrap();
        new.set_name("Written").unwrap();
        let u1 = Location::new(0, 0).unwrap();
        assert_eq!(
            ask(
                &mut synth,
                Message::ProgramDump {
                    location: u1,
                    program: new.clone()
                }
            ),
            None
        );
        assert_eq!(synth.programs[&u1].name(), "Written");
        assert_ne!(synth.programs[&u1], new);
        assert!(new.is_stored_as(&synth.programs[&u1]));
        // The synth loads what it receives into the edit buffer.
        assert_eq!(synth.edit_buffer.name(), "Written");
        assert_eq!(
            ask(
                &mut synth,
                Message::ProgramDump {
                    location: u2,
                    program: new.clone()
                }
            ),
            None
        );
        assert_ne!(synth.programs[&u2].name(), "Written");
        let f1 = Location::new(4, 0).unwrap();
        ask(
            &mut synth,
            Message::ProgramDump {
                location: f1,
                program: new.clone(),
            },
        );
        assert_ne!(synth.programs[&f1].name(), "Written");

        assert!(
            matches!(ask(&mut synth, Message::RequestGlobals), Some(Message::GlobalsDump(d)) if d[2] == 1)
        );
        ask(&mut synth, Message::EditBufferDump(new));
        assert!(
            matches!(ask(&mut synth, Message::RequestEditBuffer), Some(Message::EditBufferDump(p)) if p.name() == "Written")
        );
    }
}
