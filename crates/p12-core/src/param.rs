//! The parameters of a program that can be set over NRPN, from the MIDI
//! implementation in the Prophet 12 operation manual (module manual v1.2).
//!
//! A real synth (OS 1.4.2.3) differs from the manual: BPM is 296 (the manual
//! gives it the A/B mode's 288), the delay pans are 429-432, the mod
//! destinations and unison modes go further, and the arpeggiator's pattern is
//! 301-332 (notes) and 333-364 (velocities).
//!
//! Number 77, not in the manual, is OS 1.4's choice of linear FM.
//!
//! The arpeggiator's pattern is in `arp`, the Global settings in `global`. The
//! synth's eight fixed-source mod paths are the LFOs' and envelopes' amounts
//! and destinations here; turning the envelope slots' destination on its
//! screen also changes program bytes 441 and 442, which nothing shows.
//!
//! Not here yet: names, two switches it has at 102 and 297 whose purpose isn't
//! known, and the Global parameters.
//! NRPN 500 and 501 rewrite large parts of the sound; never send them.

use std::sync::LazyLock;

use crate::{Error, Result};

/// Added to a parameter's NRPN number for Layer B.
pub const LAYER_B_OFFSET: u16 = 512;

/// One of a program's two layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Layer {
    A,
    B,
}

/// A sound parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    /// Name as typed, e.g. `osc1.shape`.
    pub name: String,
    /// NRPN number for Layer A.
    pub number: u16,
    /// Lowest value; negative for the parameters that go both ways.
    pub min: i16,
    pub max: i16,
    /// Names of the values from `min` up, when they have names.
    pub values: &'static [&'static str],
    /// One setting for the program, not one for each layer.
    pub shared: bool,
}

const OFF_ON: &[&str] = &["off", "on"];
const SHAPES: &[&str] = &[
    "off",
    "saw",
    "pulse",
    "triangle",
    "sine",
    "tines",
    "mellow",
    "church",
    "muted",
    "nasal",
    "boing",
    "gothic",
    "ahhh",
    "shrill",
    "ohhhh",
    "buzzzz",
    "meh",
    "red-noise",
    "white-noise",
    "violet-noise",
];
const LFO_SHAPES: &[&str] = &[
    "triangle", "rev-saw", "saw", "square", "pulse1", "pulse2", "pulse3", "random",
];
const LFO_RATES: &[&str] = &[
    "32nd-triplet",
    "32nd",
    "16th-triplet",
    "16th",
    "8th-triplet",
    "8th",
    "quarter-triplet",
    "quarter",
    "dotted-quarter",
    "half",
    "3-quarters",
    "4-quarters",
    "6-quarters",
    "8-quarters",
    "16-quarters",
    "32-quarters",
];
const DELAY_RATES: &[&str] = &[
    "64th",
    "32nd",
    "dotted-32nd",
    "16th",
    "dotted-16th",
    "8th",
    "dotted-8th",
    "quarter",
    "dotted-quarter",
    "half",
    "dotted-half",
    "whole",
];
/// All four oscillators' FM, which the synth's screen sets from any of them.
const FM_MODES: &[&str] = &["exponential", "linear"];
const GLIDE_MODES: &[&str] = &["fix-rate", "fix-rate-a", "fix-time", "fix-time-a"];
const POLES: &[&str] = &["2-pole", "4-pole"];
/// A real synth takes these 12 values and its screen lists "1 voice" to
/// "12 voices"; the manual has only two.
const UNISON_MODES: &[&str] = &[
    "1-voice",
    "2-voices",
    "3-voices",
    "4-voices",
    "5-voices",
    "6-voices",
    "7-voices",
    "8-voices",
    "9-voices",
    "10-voices",
    "11-voices",
    "12-voices",
];
const KEY_ASSIGNS: &[&str] = &[
    "low-note",
    "low-retrig",
    "high-note",
    "high-retrig",
    "last-note",
    "last-retrig",
];

const WAVES: &[&str] = &[
    "tines", "mellow", "church", "muted", "nasal", "boing", "gothic", "ahhh", "shrill", "ohhhh",
    "buzzzz", "meh",
];
/// Seen on a real synth (OS 1.4.2), and in programs named as splits. The manual
/// has the last two the other way round.
const AB_MODES: &[&str] = &["normal", "stack", "split"];
const ARP_MODES: &[&str] = &["up", "down", "up-down", "assign", "random"];
const ARP_RANGES: &[&str] = &["1-octave", "2-octaves", "3-octaves"];
const ARP_DIVIDES: &[&str] = &[
    "half",
    "quarter",
    "8th",
    "8th-half-swing",
    "8th-full-swing",
    "8th-triplet",
    "16th",
    "16th-half-swing",
    "16th-full-swing",
    "16th-triplet",
    "32nd",
];
/// Modulation sources in NRPN order (manual, "Mod Source").
const SOURCES: &[&str] = &[
    "Off",
    "Osc 1",
    "Osc 2",
    "Osc 3",
    "Osc 4",
    "LFO 1",
    "LFO 2",
    "LFO 3",
    "LFO 4",
    "Lowpass Env",
    "VCA Env",
    "Env 3",
    "Env 4",
    "Pitchbend",
    "Mod Wheel",
    "Slider 1 Position",
    "Slider 2 Position",
    "Slider 1 Pressure",
    "Slider 2 Pressure",
    "Aftertouch",
    "Breath",
    "Foot Pedal",
    "Expression",
    "Velocity",
    "Note Number",
    "Random",
    "DC",
    "Audio Out",
];
/// Modulation destinations in NRPN order: the manual's "Mod Destination" list,
/// with the six that OS 1.4 put into it. Where those went was checked on a real
/// synth, and moves the numbers of everything after them.
const DESTINATIONS: &[&str] = &[
    "Off",
    "Osc 1 Freq",
    "Osc 2 Freq",
    "Osc 3 Freq",
    "Osc 4 Freq",
    "Osc All Freq",
    "Osc 1 Level",
    "Osc 2 Level",
    "Osc 3 Level",
    "Osc 4 Level",
    "Osc 1 Shape Mod",
    "Osc 2 Shape Mod",
    "Osc 3 Shape Mod",
    "Osc 4 Shape Mod",
    "Osc All Shape Mod",
    "Sub Osc Level",
    "Osc 1 FM",
    "Osc 2 FM",
    "Osc 3 FM",
    "Osc 4 FM",
    "Osc All FM",
    "Osc 1 AM",
    "Osc 2 AM",
    "Osc 3 AM",
    "Osc 4 AM",
    "Osc All AM",
    "Osc 1 Slop",
    "Osc 2 Slop",
    "Osc 3 Slop",
    "Osc 4 Slop",
    "Osc All Slop",
    "Air",
    "Girth",
    "Hack",
    "Decimate",
    "Drive",
    "LPF Cutoff",
    "LPF Resonance",
    "HPF Cutoff",
    "HPF Resonance",
    "VCA",
    "Pan",
    "Pan Spread",
    "Feedback Amount",
    "Feedback Tuning",
    "Delay 1 Amount",
    "Delay 2 Amount",
    "Delay 3 Amount",
    "Delay 4 Amount",
    "Delay 1 Time",
    "Delay 2 Time",
    "Delay 3 Time",
    "Delay 4 Time",
    "Delay All Time",
    "Delay 1 Feedback",
    "Delay 2 Feedback",
    "Delay 3 Feedback",
    "Delay 4 Feedback",
    "Delay 1 Pan",
    "Delay 2 Pan",
    "Delay 3 Pan",
    "Delay 4 Pan",
    "LFO 1 Freq",
    "LFO 2 Freq",
    "LFO 3 Freq",
    "LFO 4 Freq",
    "LFO 1 Amount",
    "LFO 2 Amount",
    "LFO 3 Amount",
    "LFO 4 Amount",
    "LPF Env Amount",
    "Amp Env Amount",
    "Env 3 Amount",
    "Env 4 Amount",
    "LPF Env Attack",
    "Amp Env Attack",
    "Env 3 Attack",
    "Env 4 Attack",
    "All Env Attack",
    "LPF Env Decay",
    "Amp Env Decay",
    "Env 3 Decay",
    "Env 4 Decay",
    "All Env Decay",
    "LPF Env Release",
    "Amp Env Release",
    "Env 3 Release",
    "Env 4 Release",
    "All Env Release",
    "Mod 1 Amount",
    "Mod 2 Amount",
    "Mod 3 Amount",
    "Mod 4 Amount",
    "Mod 5 Amount",
    "Mod 6 Amount",
    "Mod 7 Amount",
    "Mod 8 Amount",
    "Mod 9 Amount",
    "Mod 10 Amount",
    "Mod 11 Amount",
    "Mod 12 Amount",
    "Mod 13 Amount",
    "Mod 14 Amount",
    "Mod 15 Amount",
    "Mod 16 Amount",
];

#[derive(Default)]
struct Table(Vec<Parameter>);

impl Table {
    /// A parameter from 0 to `max`.
    fn add(&mut self, name: impl Into<String>, number: u16, max: i16) {
        self.0.push(Parameter {
            name: name.into(),
            number,
            min: 0,
            max,
            values: &[],
            shared: false,
        });
    }

    /// A parameter from -127 to 127.
    fn signed(&mut self, name: impl Into<String>, number: u16) {
        self.0.push(Parameter {
            name: name.into(),
            number,
            min: -127,
            max: 127,
            values: &[],
            shared: false,
        });
    }

    /// A parameter whose values have names.
    fn named(&mut self, name: impl Into<String>, number: u16, values: &'static [&'static str]) {
        self.0.push(Parameter {
            name: name.into(),
            number,
            min: 0,
            max: values.len() as i16 - 1,
            values,
            shared: false,
        });
    }

    /// Makes the parameter added last one for both layers.
    fn shared(&mut self) {
        if let Some(parameter) = self.0.last_mut() {
            parameter.shared = true;
        }
    }

    /// A parameter from `min`, above 0, to `max`.
    fn between(&mut self, name: impl Into<String>, number: u16, min: i16, max: i16) {
        self.add(name, number, max);
        if let Some(parameter) = self.0.last_mut() {
            parameter.min = min;
        }
    }

    /// The stages and repeat switch of an envelope, from its Delay on.
    fn stages(&mut self, envelope: &str, delay: u16) {
        for (i, stage) in ["delay", "attack", "decay", "sustain", "release"]
            .iter()
            .enumerate()
        {
            self.add(format!("{envelope}.{stage}"), delay + i as u16, 127);
        }
        self.named(format!("{envelope}.repeat"), delay + 5, OFF_ON);
    }
}

fn table() -> Vec<Parameter> {
    let mut t = Table::default();

    for osc in 1..=4 {
        let base = (osc - 1) * 18;
        let name = |p: &str| format!("osc{osc}.{p}");
        t.add(name("pitch"), base, 120);
        t.add(name("fine"), base + 1, 100);
        t.add(name("level"), base + 2, 127);
        t.named(name("shape"), base + 3, SHAPES);
        t.add(name("shape-mod"), base + 4, 127);
        t.named(name("wave-left"), base + 5, WAVES);
        t.named(name("wave-right"), base + 6, WAVES);
        t.add(name("fm"), base + 7, 255);
        t.add(name("am"), base + 8, 255);
        t.add(name("slop"), base + 9, 127);
        t.add(name("glide"), base + 10, 127);
        t.named(name("sync"), base + 11, OFF_ON);
        t.named(name("key-follow"), base + 12, OFF_ON);
        t.named(name("wave-reset"), base + 13, OFF_ON);
    }
    t.add("sub.level", 72, 127);
    t.named("glide.mode", 73, GLIDE_MODES);
    t.named("glide.on", 74, OFF_ON);
    t.add("pitchbend.up", 75, 12);
    t.add("pitchbend.down", 76, 24);

    for (i, name) in ["air", "girth", "hack", "decimate", "drive"]
        .iter()
        .enumerate()
    {
        t.add(format!("character.{name}"), 80 + i as u16, 127);
    }

    t.add("lpf.frequency", 90, 164);
    t.add("lpf.resonance", 91, 127);
    t.add("lpf.key-amount", 92, 127);
    t.named("lpf.poles", 93, POLES);
    t.add("hpf.frequency", 94, 127);
    t.add("hpf.resonance", 95, 127);
    t.add("hpf.key-amount", 96, 127);

    t.signed("feedback.amount", 97);
    t.add("feedback.tuning", 98, 48);
    t.add("voice.volume", 99, 127);
    t.add("voice.pan-spread", 100, 127);
    t.add("distortion", 101, 127);

    t.add("vca.amount", 103, 127);
    t.add("vca.velocity", 104, 127);
    t.stages("vca", 105);
    t.signed("lpf-env.amount", 114);
    t.add("lpf-env.velocity", 115, 127);
    t.stages("lpf-env", 116);
    for (envelope, base) in [("env3", 125), ("env4", 136)] {
        t.signed(format!("{envelope}.amount"), base);
        t.add(format!("{envelope}.velocity"), base + 1, 127);
        t.stages(envelope, base + 2);
        t.named(format!("{envelope}.destination"), base + 8, DESTINATIONS);
    }

    for lfo in 1..=4 {
        let base = 147 + (lfo - 1) * 10;
        let name = |p: &str| format!("lfo{lfo}.{p}");
        t.add(name("frequency"), base, 255);
        t.named(name("sync-rate"), base + 1, LFO_RATES);
        t.named(name("sync"), base + 2, OFF_ON);
        t.named(name("shape"), base + 3, LFO_SHAPES);
        t.add(name("amount"), base + 4, 127);
        t.add(name("slew"), base + 5, 127);
        t.add(name("phase"), base + 6, 127);
        t.named(name("wave-reset"), base + 7, OFF_ON);
        t.named(name("destination"), base + 8, DESTINATIONS);
    }

    for delay in 1..=4 {
        let base = 187 + (delay - 1) * 8;
        let name = |p: &str| format!("delay{delay}.{p}");
        t.add(name("time"), base, 255);
        t.named(name("sync-rate"), base + 1, DELAY_RATES);
        t.named(name("sync"), base + 2, OFF_ON);
        t.add(name("amount"), base + 3, 127);
        t.add(name("feedback"), base + 4, 127);
        t.add(name("lpf"), base + 5, 127);
        t.add(name("hpf"), base + 6, 127);
        t.add(name("filter-mode"), base + 7, 1);
        // The manual says 427-430; a real synth has them two higher.
        t.add(name("pan"), 429 + delay - 1, 127);
    }

    for slot in 1..=16 {
        let base = 219 + (slot - 1) * 4;
        t.named(format!("mod{slot}.source"), base, SOURCES);
        t.signed(format!("mod{slot}.amount"), base + 1);
        t.named(format!("mod{slot}.destination"), base + 2, DESTINATIONS);
    }

    t.named("unison.on", 283, OFF_ON);
    t.add("unison.detune", 284, 127);
    t.named("unison.mode", 285, UNISON_MODES);
    t.named("unison.key-assign", 286, KEY_ASSIGNS);

    t.named("osc.fm-mode", 77, FM_MODES);

    t.add("split.point", 287, 127);
    t.shared();
    t.named("split.mode", 288, AB_MODES);
    t.shared();

    t.named("arp.on", 289, OFF_ON);
    t.named("arp.mode", 290, ARP_MODES);
    t.named("arp.range", 291, ARP_RANGES);
    t.named("arp.divide", 292, ARP_DIVIDES);
    t.add("arp.repeats", 293, 3);
    t.named("arp.latch", 294, OFF_ON);
    t.named("arp.lock", 295, OFF_ON);
    t.between("arp.bpm", 296, 30, 250);

    t.0
}

static PARAMETERS: LazyLock<Vec<Parameter>> = LazyLock::new(table);

/// Every parameter, grouped as on the panel.
pub fn parameters() -> &'static [Parameter] {
    &PARAMETERS
}

/// A name without case, hyphens, underscores and spaces, for matching.
fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '-' | '_' | ' '))
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// The parameter called `name`, ignoring case and hyphens.
pub fn find(name: &str) -> Result<&'static Parameter> {
    let wanted = plain(name);
    parameters()
        .iter()
        .find(|p| plain(&p.name) == wanted)
        .ok_or_else(|| Error::UnknownParameter(name.to_string()))
}

/// The parameter and layer an NRPN number stands for. A shared parameter
/// counts as Layer A.
pub fn by_number(number: u16) -> Option<(&'static Parameter, Layer)> {
    let (number, layer) = match number.checked_sub(LAYER_B_OFFSET) {
        Some(number) => (number, Layer::B),
        None => (number, Layer::A),
    };
    let parameter = parameters()
        .iter()
        .find(|p| p.number == number && (layer == Layer::A || !p.shared))?;
    Some((parameter, layer))
}

impl Parameter {
    /// Reads a value: a number, or the value's name.
    pub fn parse(&self, text: &str) -> Result<i16> {
        let wanted = plain(text);
        let named = self.values.iter().position(|v| plain(v) == wanted);
        named
            .map(|i| self.min + i as i16)
            .or_else(|| {
                text.trim()
                    .parse()
                    .ok()
                    .filter(|v| (self.min..=self.max).contains(v))
            })
            .ok_or_else(|| Error::InvalidValue {
                parameter: self.name.clone(),
                value: text.to_string(),
                expected: self.range(),
            })
    }

    /// What the parameter takes, e.g. "0 to 127" or "off, on".
    pub fn range(&self) -> String {
        if self.values.is_empty() {
            format!("{} to {}", self.min, self.max)
        } else if self.values.len() > 24 {
            format!("{} to {}, or a name", self.min, self.max)
        } else {
            self.values.join(", ")
        }
    }

    /// A value as text: its name if it has one.
    pub fn describe(&self, value: i16) -> String {
        usize::try_from(value - self.min)
            .ok()
            .and_then(|i| self.values.get(i))
            .map_or_else(|| value.to_string(), ToString::to_string)
    }

    /// The NRPN number for `layer`.
    pub fn number_in(&self, layer: Layer) -> u16 {
        match layer {
            Layer::A => self.number,
            Layer::B if self.shared => self.number,
            Layer::B => self.number + LAYER_B_OFFSET,
        }
    }

    /// The NRPN value that stands for `value`: the value itself, or counted
    /// from `min` when that is negative.
    pub fn to_wire(&self, value: i16) -> u16 {
        (value.clamp(self.min, self.max) - self.min.min(0)) as u16
    }

    /// The value an NRPN value stands for, if it is in range.
    pub fn from_wire(&self, wire: u16) -> Option<i16> {
        let value = i32::from(wire) + i32::from(self.min.min(0));
        i16::try_from(value)
            .ok()
            .filter(|v| (self.min..=self.max).contains(v))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn names_and_numbers_are_unique() {
        let names: BTreeSet<_> = parameters().iter().map(|p| plain(&p.name)).collect();
        assert_eq!(names.len(), parameters().len());
        let numbers: BTreeSet<_> = parameters().iter().map(|p| p.number).collect();
        assert_eq!(numbers.len(), parameters().len());
        // Below the Layer B offset, so a number stands for one layer only.
        assert!(numbers.iter().all(|&n| n < LAYER_B_OFFSET));
    }

    #[test]
    fn numbers_match_the_manual() {
        for (name, number) in [
            ("osc1.pitch", 0),
            ("osc2.shape", 21),
            ("osc4.wave-reset", 67),
            ("lpf.frequency", 90),
            ("vca.repeat", 110),
            ("lpf-env.repeat", 121),
            ("env3.destination", 133),
            ("env4.destination", 144),
            ("lfo4.destination", 185),
            ("delay4.filter-mode", 218),
            ("delay4.pan", 432),
            ("mod1.source", 219),
            ("mod16.destination", 281),
            ("unison.key-assign", 286),
            ("split.mode", 288),
            ("arp.lock", 295),
        ] {
            assert_eq!(find(name).unwrap().number, number, "{name}");
        }
    }

    #[test]
    fn stack_comes_before_split() {
        let mode = find("split.mode").unwrap();
        assert_eq!(mode.parse("stack"), Ok(1));
        assert_eq!(mode.parse("split"), Ok(2));
    }

    #[test]
    fn reads_values() {
        let shape = find("OSC1.Shape").unwrap();
        assert_eq!(shape.parse("saw").unwrap(), 1);
        assert_eq!(shape.parse("Red Noise").unwrap(), 17);
        assert_eq!(shape.parse("19").unwrap(), 19);
        assert!(shape.parse("20").is_err());
        assert!(shape.parse("square").is_err());
        assert_eq!(shape.describe(4), "sine");
        assert_eq!(find("lpf.poles").unwrap().parse("4pole").unwrap(), 1);
        assert!(find("osc5.shape").is_err());
        let destination = find("mod1.destination").unwrap();
        assert_eq!(destination.parse("lpf cutoff").unwrap(), 36);
        assert_eq!(destination.max, 104);
        // As a real synth counts them.
        for (value, name) in [
            (14, "Osc All Shape Mod"),
            (26, "Osc 1 Slop"),
            (30, "Osc All Slop"),
            (53, "Delay All Time"),
            (89, "Mod 1 Amount"),
            (104, "Mod 16 Amount"),
        ] {
            assert_eq!(destination.describe(value), name);
        }
        assert_eq!(find("mod1.source").unwrap().parse("velocity").unwrap(), 23);
    }

    #[test]
    fn signed_values_count_from_127() {
        let amount = find("mod1.amount").unwrap();
        for (value, wire) in [(-127, 0), (-1, 126), (0, 127), (1, 128), (127, 254)] {
            assert_eq!(amount.to_wire(value), wire);
            assert_eq!(amount.from_wire(wire), Some(value));
        }
        assert!(amount.parse("-128").is_err());
        assert_eq!(amount.from_wire(255), None);
    }

    #[test]
    fn bpm_is_sent_as_it_is() {
        let bpm = find("arp.bpm").unwrap();
        assert_eq!((bpm.to_wire(120), bpm.from_wire(120)), (120, Some(120)));
        assert_eq!(bpm.from_wire(29), None);
        assert_eq!(bpm.to_wire(0), 30);
        assert!(bpm.parse("29").is_err());
        assert_eq!(bpm.range(), "30 to 250");
    }

    #[test]
    fn layer_b_is_512_higher() {
        let cutoff = find("lpf.frequency").unwrap();
        assert_eq!(cutoff.number_in(Layer::B), 602);
        assert_eq!(by_number(602), Some((cutoff, Layer::B)));
        assert_eq!(by_number(90), Some((cutoff, Layer::A)));
        assert_eq!(by_number(1026), None);
        let split = find("split.point").unwrap();
        assert_eq!(split.number_in(Layer::B), 287);
        assert_eq!(by_number(799), None);
    }
}
