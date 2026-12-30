//! The synth's Global settings. Each is one byte of the Global parameter dump,
//! and its NRPN number is 1024 plus that position.
//!
//! The first 21 follow the manual's table, except that a real synth has MIDI
//! Param Send and Receive's values the other way round. OS 1.4.2.3 sends 26
//! bytes; the places of the last five, which the manual's table lacks, were
//! read from what a real synth sent as each was changed on it.

use std::sync::LazyLock;

use crate::param::Parameter;

/// The NRPN number of the first Global setting.
pub const NRPN: u16 = 1024;

const OFF_ON: &[&str] = &["off", "on"];
const CHANNELS: &[&str] = &[
    "all", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16",
];
const CLOCK_MODES: &[&str] = &["off", "master", "slave", "slave-thru"];
const CLOCK_CABLES: &[&str] = &["MIDI port", "USB"];
const PARAM_MODES: &[&str] = &["off", "CC", "NRPN"];
const SYSEX_CABLES: &[&str] = &["none", "MIDI port", "USB"];
const OUTPUTS: &[&str] = &["off", "MIDI", "USB", "MIDI+USB"];
const STEREO: &[&str] = &["stereo", "mono"];
const POT_MODES: &[&str] = &["relative", "passthru", "jump"];
const SWITCHES: &[&str] = &["normally-open", "normally-closed"];
const SUSTAIN: &[&str] = &["sustain", "arp-on-off"];
const PEDALS: &[&str] = &[
    "breath-control",
    "foot-controller",
    "expression",
    "master-volume",
    "LPF full range",
    "LPF half range",
];
const CURVES: &[&str] = &["1", "2", "3", "4"];

fn setting(name: &str, index: u16, min: i16, max: i16) -> Parameter {
    Parameter {
        name: format!("global.{name}"),
        number: NRPN + index,
        min,
        max,
        values: &[],
        shared: true,
    }
}

fn named(name: &str, index: u16, values: &'static [&'static str]) -> Parameter {
    Parameter {
        values,
        ..setting(name, index, 0, values.len() as i16 - 1)
    }
}

static SETTINGS: LazyLock<Vec<Parameter>> = LazyLock::new(|| {
    vec![
        setting("master-coarse", 0, -12, 12),
        setting("master-fine", 1, -50, 50),
        named("midi-channel", 2, CHANNELS),
        named("clock-mode", 3, CLOCK_MODES),
        named("clock-cable", 4, CLOCK_CABLES),
        named("param-send", 5, PARAM_MODES),
        named("param-receive", 6, PARAM_MODES),
        named("control-enable", 7, OFF_ON),
        named("sysex-enable", 8, OFF_ON),
        named("sysex-cable", 9, SYSEX_CABLES),
        named("midi-out", 10, OUTPUTS),
        named("local-control", 11, OFF_ON),
        named("output", 12, STEREO),
        named("pot-mode", 13, POT_MODES),
        named("sustain-switch", 14, SWITCHES),
        named("sustain-pedal", 15, SUSTAIN),
        named("pedal1", 16, PEDALS),
        named("pedal2", 17, PEDALS),
        named("aftertouch", 18, OFF_ON),
        named("aftertouch-curve", 19, CURVES),
        named("velocity-curve", 20, CURVES),
        named("midi-multi-mode", 21, OFF_ON),
        named("screen-saver", 22, OFF_ON),
        named("midi-arp-notes", 23, OFF_ON),
        named("program-change", 24, OFF_ON),
        // 0 is the standard tuning; the others are the 16 alternative ones.
        setting("alt-tuning", 25, 0, 16),
    ]
});

/// Every Global setting, in dump order.
pub fn settings() -> &'static [Parameter] {
    &SETTINGS
}

/// The setting with NRPN `number`.
pub fn by_number(number: u16) -> Option<&'static Parameter> {
    settings().iter().find(|s| s.number == number)
}

/// Its position in the Global parameter dump.
pub fn index(setting: &Parameter) -> usize {
    usize::from(setting.number - NRPN)
}

/// Whether changing it could stop the synth from hearing a program over MIDI,
/// so that only its own panel should.
pub fn cuts_connection(setting: &Parameter) -> bool {
    // Param Receive, Control Enable, SysEx Enable and Cable, MIDI Out Select.
    (6..=10).contains(&index(setting))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sysex::{GLOBAL_MIDI_CHANNEL, GLOBAL_PARAM_RECEIVE, GLOBAL_PARAM_SEND, PARAM_NRPN};

    #[test]
    fn matches_the_positions_checked_on_a_synth() {
        for (at, name) in [
            (GLOBAL_MIDI_CHANNEL, "global.midi-channel"),
            (GLOBAL_PARAM_SEND, "global.param-send"),
            (GLOBAL_PARAM_RECEIVE, "global.param-receive"),
            (21, "global.midi-multi-mode"),
            (22, "global.screen-saver"),
            (23, "global.midi-arp-notes"),
            (24, "global.program-change"),
            (25, "global.alt-tuning"),
        ] {
            assert_eq!(by_number(NRPN + at as u16).unwrap().name, name);
        }
        let receive = by_number(1030).unwrap();
        assert_eq!(receive.parse("nrpn").unwrap(), i16::from(PARAM_NRPN));
        assert!(cuts_connection(receive));
        assert!(!cuts_connection(by_number(1026).unwrap()));
    }

    #[test]
    fn one_setting_for_each_byte_of_the_dump() {
        let positions: Vec<usize> = settings().iter().map(index).collect();
        assert_eq!(positions, (0..26).collect::<Vec<_>>());
    }

    #[test]
    fn transpose_counts_from_its_lowest() {
        let coarse = by_number(1024).unwrap();
        assert_eq!((coarse.to_wire(0), coarse.from_wire(24)), (12, Some(12)));
        assert_eq!(coarse.from_wire(25), None);
    }
}
