//! What can modulate a parameter: the mod matrix's slots, and the LFOs' and
//! envelopes' own paths.

use std::sync::OnceLock;

use crate::param::{self, Parameter};

/// The mod matrix's slots; they are the first of `paths`.
pub const SLOTS: usize = 16;

/// A source or destination: always the same, or set by a parameter.
#[derive(Clone, Copy, Debug)]
pub enum End {
    Fixed(i16),
    Chosen(&'static Parameter),
}

/// One way to modulate: a source, how much of it, and where it goes.
#[derive(Clone, Copy, Debug)]
pub struct Path {
    /// A value of the matrix's source list.
    pub source: End,
    pub amount: &'static Parameter,
    /// A value of the destination list.
    pub destination: End,
}

fn parameter(name: &str) -> &'static Parameter {
    param::find(name).expect("a parameter of the table")
}

/// A source's value, by its name in the list.
pub fn source(name: &str) -> i16 {
    parameter("mod1.source")
        .parse(name)
        .expect("a name of the source list")
}

/// A destination's value, by its name in the list.
pub fn destination(name: &str) -> i16 {
    parameter("mod1.destination")
        .parse(name)
        .expect("a name of the destination list")
}

/// The matrix's slots in order, then the paths of LFO 1–4 and the envelopes.
pub fn paths() -> &'static [Path] {
    static PATHS: OnceLock<Vec<Path>> = OnceLock::new();
    PATHS.get_or_init(|| {
        let chosen = |name: String| End::Chosen(parameter(&name));
        let mut paths: Vec<Path> = (1..=SLOTS)
            .map(|n| Path {
                source: chosen(format!("mod{n}.source")),
                amount: parameter(&format!("mod{n}.amount")),
                destination: chosen(format!("mod{n}.destination")),
            })
            .collect();
        paths.extend((1..=4).map(|n| Path {
            source: End::Fixed(source(&format!("LFO {n}"))),
            amount: parameter(&format!("lfo{n}.amount")),
            destination: chosen(format!("lfo{n}.destination")),
        }));
        for (envelope, name, to) in [
            (
                "lpf-env",
                "Lowpass Env",
                End::Fixed(destination("LPF Cutoff")),
            ),
            ("vca", "VCA Env", End::Fixed(destination("VCA"))),
            ("env3", "Env 3", chosen("env3.destination".into())),
            ("env4", "Env 4", chosen("env4.destination".into())),
        ] {
            paths.push(Path {
                source: End::Fixed(source(name)),
                amount: parameter(&format!("{envelope}.amount")),
                destination: to,
            });
        }
        paths
    })
}

/// The destinations that move a parameter, as values of the destination list:
/// its own first, then those that move it along with others. Empty if it
/// can't be modulated.
pub fn destinations(parameter: &Parameter) -> Vec<i16> {
    names(&parameter.name)
        .iter()
        .map(|name| destination(name))
        .collect()
}

fn names(parameter: &str) -> Vec<String> {
    let one = |name: &str| vec![name.to_string()];
    let (group, last) = parameter.split_once('.').unwrap_or((parameter, ""));
    let number = group.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let envelope = match group {
        "lpf-env" => Some("LPF Env"),
        "vca" => Some("Amp Env"),
        "env3" => Some("Env 3"),
        "env4" => Some("Env 4"),
        _ => None,
    };
    if let Some(envelope) = envelope {
        let stage = match last {
            // The amplifier's amount is also how loud the voice is.
            "amount" if group == "vca" => {
                return vec!["Amp Env Amount".into(), "VCA".into()];
            }
            "amount" => return vec![format!("{envelope} Amount")],
            "attack" => "Attack",
            "decay" => "Decay",
            "release" => "Release",
            _ => return Vec::new(),
        };
        return vec![format!("{envelope} {stage}"), format!("All Env {stage}")];
    }
    match (group.trim_end_matches(|c: char| c.is_ascii_digit()), last) {
        ("osc", _) => {
            let what = match last {
                "pitch" => "Freq",
                "level" => return vec![format!("Osc {number} Level")],
                "shape-mod" => "Shape Mod",
                "fm" => "FM",
                "am" => "AM",
                "slop" => "Slop",
                _ => return Vec::new(),
            };
            vec![format!("Osc {number} {what}"), format!("Osc All {what}")]
        }
        ("sub", "level") => one("Sub Osc Level"),
        ("character", "air") => one("Air"),
        ("character", "girth") => one("Girth"),
        ("character", "hack") => one("Hack"),
        ("character", "decimate") => one("Decimate"),
        ("character", "drive") => one("Drive"),
        ("lpf", "frequency") => one("LPF Cutoff"),
        ("lpf", "resonance") => one("LPF Resonance"),
        ("hpf", "frequency") => one("HPF Cutoff"),
        ("hpf", "resonance") => one("HPF Resonance"),
        ("voice", "pan-spread") => vec!["Pan Spread".into(), "Pan".into()],
        ("feedback", "amount") => one("Feedback Amount"),
        ("feedback", "tuning") => one("Feedback Tuning"),
        ("delay", "time") => vec![format!("Delay {number} Time"), "Delay All Time".into()],
        ("delay", "amount") => vec![format!("Delay {number} Amount")],
        ("delay", "feedback") => vec![format!("Delay {number} Feedback")],
        ("delay", "pan") => vec![format!("Delay {number} Pan")],
        ("lfo", "frequency") => vec![format!("LFO {number} Freq")],
        ("lfo", "amount") => vec![format!("LFO {number} Amount")],
        ("mod", "amount") => vec![format!("Mod {number} Amount")],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_destination_is_some_knobs() {
        let mut reached: Vec<i16> = param::parameters().iter().flat_map(destinations).collect();
        reached.sort_unstable();
        reached.dedup();
        let all = parameter("mod1.destination").max;
        assert_eq!(reached, (1..=all).collect::<Vec<_>>());
    }

    #[test]
    fn a_knobs_own_destination_comes_first() {
        let names = |name: &str| -> Vec<String> {
            destinations(parameter(name))
                .iter()
                .map(|&d| parameter("mod1.destination").describe(d))
                .collect()
        };
        assert_eq!(
            names("osc2.shape-mod"),
            ["Osc 2 Shape Mod", "Osc All Shape Mod"]
        );
        assert_eq!(names("osc3.pitch"), ["Osc 3 Freq", "Osc All Freq"]);
        assert_eq!(names("env3.attack"), ["Env 3 Attack", "All Env Attack"]);
        assert_eq!(names("lpf.frequency"), ["LPF Cutoff"]);
        assert_eq!(names("delay4.time"), ["Delay 4 Time", "Delay All Time"]);
        assert!(names("osc1.fine").is_empty());
        assert!(names("vca.sustain").is_empty());
    }

    #[test]
    fn slots_come_first() {
        assert_eq!(paths().len(), SLOTS + 8);
        assert_eq!(paths()[0].amount.name, "mod1.amount");
        assert_eq!(paths()[SLOTS].amount.name, "lfo1.amount");
    }
}
