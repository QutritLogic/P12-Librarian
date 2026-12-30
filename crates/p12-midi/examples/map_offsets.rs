//! A developer tool: finds the program byte each parameter is stored in, on a
//! real synth. It changes one parameter at a time by NRPN and reads the edit
//! buffer back. No program slot is written. The edit buffer is saved to a file
//! first and put back at the end.
//!
//! ```bash
//! cargo run --release -p p12-midi --example map_offsets -- PORT BACKUP.syx RESULT.tsv
//! ```
//!
//! Program NRPN numbers given after that (below 1024, so no Global parameter)
//! are probed with 127 and 0 instead of the parameters in the table.
//!
//! `--sweep` there instead tries every number below 1024 that isn't in the
//! table, and finds how far each list of named values goes. Some of those
//! numbers (500, 501 and their Layer B's) rewrite large parts of the sound.

use std::error::Error;
use std::path::Path;
use std::thread;
use std::time::Duration;

use p12_core::param::{self, Layer, Parameter};
use p12_core::sysex::{GLOBAL_MIDI_CHANNEL, GLOBAL_PARAM_RECEIVE, PARAM_NRPN, global_parameter};
use p12_core::{Message, Program, syx};
use p12_midi::Synth;

/// Time for the synth to take in a change before it is asked for its sound, and
/// the longer time tried when nothing seems to have changed.
const SETTLE: Duration = Duration::from_millis(20);
const LONG_SETTLE: Duration = Duration::from_millis(250);

/// Sets a parameter and reads the sound back.
fn after(
    synth: &mut Synth,
    channel: u8,
    number: u16,
    value: u16,
    settle: Duration,
) -> p12_midi::Result<Program> {
    synth.send_nrpn(channel, number, value)?;
    thread::sleep(settle);
    synth.fetch_edit_buffer()
}

/// The offsets that differ, with the byte at the highest and at the lowest value.
fn differences(high: &Program, low: &Program) -> Vec<(usize, u8, u8)> {
    high.as_bytes()
        .iter()
        .zip(low.as_bytes())
        .enumerate()
        .filter(|(_, (h, l))| h != l)
        .map(|(offset, (&h, &l))| (offset, h, l))
        .collect()
}

/// Changes the given NRPN numbers and prints which bytes moved.
fn probe(synth: &mut Synth, channel: u8, numbers: &[u16]) -> Result<(), Box<dyn Error>> {
    for &number in numbers {
        let high = after(synth, channel, number, 127, LONG_SETTLE)?;
        let low = after(synth, channel, number, 0, LONG_SETTLE)?;
        println!("{number}: {:?}", differences(&high, &low));
    }
    Ok(())
}

/// How far past the table's last value a list is tried.
const PAST_END: u16 = 40;
/// The NRPN numbers of the program names, which are known.
const NAMES: [std::ops::Range<u16>; 2] = [480..500, 992..1012];

/// Puts the sound back, and checks that it is.
fn restore(synth: &mut Synth, original: &Program) -> Result<(), Box<dyn Error>> {
    synth.send_edit_buffer(original)?;
    thread::sleep(Duration::from_millis(150));
    if synth.fetch_edit_buffer()? != *original {
        return Err("the edit buffer couldn't be restored".into());
    }
    Ok(())
}

/// The bytes that are no longer the original's, as "offset:now".
fn changed(now: &Program, original: &Program) -> String {
    let found = differences(now, original);
    let shown = found.iter().take(12);
    let mut text: Vec<String> = shown.map(|(o, now, _)| format!("{o}:{now}")).collect();
    if found.len() > 12 {
        text.push(format!("and {} more", found.len() - 12));
    }
    text.join(" ")
}

/// Tries the numbers that aren't in the table, then the ends of the lists.
fn sweep(
    synth: &mut Synth,
    channel: u8,
    original: &Program,
    result: &Path,
) -> Result<(), Box<dyn Error>> {
    let globals = synth.fetch_globals()?;
    let mut lines = Vec::new();
    let settle = Duration::from_millis(40);
    let unknown: Vec<u16> = (0..1024)
        .filter(|&n| param::by_number(n).is_none() && !NAMES.iter().any(|r| r.contains(&n)))
        .collect();
    for (i, &number) in unknown.iter().enumerate() {
        let mut seen = Vec::new();
        for value in [1, 127] {
            let now = after(synth, channel, number, value, settle)
                .map_err(|e| format!("at NRPN {number} = {value}: {e}"))?;
            if now != *original {
                seen.push(format!("{value}=>[{}]", changed(&now, original)));
            }
        }
        if !seen.is_empty() {
            for value in [255, 0] {
                let now = after(synth, channel, number, value, settle)?;
                seen.push(format!("{value}=>[{}]", changed(&now, original)));
            }
            lines.push(format!("nrpn\t{number}\t{}", seen.join(" ")));
            std::fs::write(result, lines.join("\n") + "\n")?;
            restore(synth, original)?;
        }
        if (i + 1) % 64 == 0 {
            eprintln!("{} of {} numbers", i + 1, unknown.len());
            if synth.fetch_globals()? != globals {
                return Err(format!("a Global setting changed by NRPN {number}").into());
            }
        }
    }
    if synth.fetch_globals()? != globals {
        return Err("a Global setting changed during the numbers".into());
    }
    eprintln!("Global settings unchanged.");

    let lists = param::parameters()
        .iter()
        .filter(|p| !p.values.is_empty() && p.values != ["off", "on"]);
    for parameter in lists {
        let top = parameter.to_wire(parameter.max);
        let at_top = after(synth, channel, parameter.number, top, settle)?;
        let at_zero = after(synth, channel, parameter.number, 0, settle)?;
        let [(offset, _, _)] = differences(&at_top, &at_zero)[..] else {
            lines.push(format!("list\t{}\t{top}\tnot one byte", parameter.name));
            continue;
        };
        let mut last = top;
        while last < top + PAST_END {
            let now = after(synth, channel, parameter.number, last + 1, settle)?;
            if u16::from(now.as_bytes()[offset]) != last + 1 {
                break;
            }
            last += 1;
        }
        lines.push(format!("list\t{}\t{top}\t{last}", parameter.name));
        std::fs::write(result, lines.join("\n") + "\n")?;
        restore(synth, original)?;
    }
    if synth.fetch_globals()? != globals {
        return Err("a Global setting changed during the lists".into());
    }
    std::fs::write(result, lines.join("\n") + "\n")?;
    Ok(())
}

fn map(synth: &mut Synth, channel: u8, result: &Path) -> Result<(), Box<dyn Error>> {
    let mut lines = vec!["parameter\tlayer\tnrpn\twire_max\toffset:at_max:at_min".to_string()];
    let targets: Vec<(&Parameter, Layer)> = [Layer::A, Layer::B]
        .into_iter()
        .flat_map(|layer| {
            param::parameters()
                .iter()
                .filter(move |p| layer == Layer::A || !p.shared)
                .map(move |p| (p, layer))
        })
        .collect();
    for (i, &(parameter, layer)) in targets.iter().enumerate() {
        let number = parameter.number_in(layer);
        let (top, bottom) = (
            parameter.to_wire(parameter.max),
            parameter.to_wire(parameter.min),
        );
        let mut found = Vec::new();
        for settle in [SETTLE, LONG_SETTLE] {
            let high = after(synth, channel, number, top, settle)?;
            let low = after(synth, channel, number, bottom, settle)?;
            found = differences(&high, &low);
            if !found.is_empty() {
                break;
            }
        }
        let bytes: Vec<String> = found
            .iter()
            .map(|(offset, high, low)| format!("{offset}:{high}:{low}"))
            .collect();
        lines.push(format!(
            "{}\t{layer:?}\t{number}\t{top}\t{}",
            parameter.name,
            bytes.join(" ")
        ));
        std::fs::write(result, lines.join("\n") + "\n")?;
        if (i + 1) % 50 == 0 {
            eprintln!("{} of {}", i + 1, targets.len());
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [port, backup, result, numbers @ ..] = args.as_slice() else {
        return Err("usage: map_offsets PORT BACKUP.syx RESULT.tsv [NRPN...]".into());
    };
    let sweeping = numbers == ["--sweep"];
    let numbers: Vec<u16> = numbers
        .iter()
        .filter(|_| !sweeping)
        .map(|n| n.parse())
        .collect::<Result<_, _>>()?;
    if numbers.iter().any(|&n| n >= 1024) {
        return Err("numbers from 1024 are Global parameters; nothing was sent".into());
    }
    let mut synth = Synth::connect(port, port)?;
    let globals = synth.fetch_globals()?;
    if global_parameter(&globals, GLOBAL_PARAM_RECEIVE) != Some(PARAM_NRPN) {
        return Err("MIDI Param Receive on the synth isn't NRPN; nothing was sent".into());
    }
    let channel = global_parameter(&globals, GLOBAL_MIDI_CHANNEL)
        .filter(|c| (1..=16).contains(c))
        .unwrap_or(1);

    let original = synth.fetch_edit_buffer()?;
    if Path::new(backup).exists() {
        return Err(format!("{backup} exists; nothing was sent").into());
    }
    std::fs::write(
        backup,
        syx::encode(&[Message::EditBufferDump(original.clone())]),
    )?;
    eprintln!("Saved the edit buffer {:?} to {backup}", original.name());

    let mapped = if sweeping {
        sweep(&mut synth, channel, &original, Path::new(result))
    } else if numbers.is_empty() {
        map(&mut synth, channel, Path::new(result))
    } else {
        probe(&mut synth, channel, &numbers)
    };

    // Put the sound back, whether or not that went well.
    synth.send_edit_buffer(&original)?;
    thread::sleep(Duration::from_millis(500));
    let now = synth.fetch_edit_buffer()?;
    if now == original {
        eprintln!("The edit buffer is back as it was.");
    } else {
        eprintln!(
            "The edit buffer differs in {} bytes; {backup} has the original.",
            differences(&now, &original).len()
        );
    }
    mapped
}
