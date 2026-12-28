//! The arpeggiator's pattern: the notes the synth plays when Arp Lock is on,
//! one for each layer.
//!
//! Found on a real synth and in real programs: 32 note bytes (the high bit
//! makes a step a rest), 32 velocities, and before them the number of steps.
//! The notes and velocities have NRPN numbers; the number of steps has none,
//! so changing it takes the whole edit buffer.

use crate::param::{LAYER_B_OFFSET, Layer};

/// The most steps a pattern holds.
pub const STEPS: usize = 32;
/// The NRPN number of the first step's note, and of its velocity, in Layer A.
/// The manual has both one higher.
pub const NOTE_NUMBER: u16 = 301;
pub const VELOCITY_NUMBER: u16 = 333;
/// The velocity the synth gives a step nothing has set.
pub const DEFAULT_VELOCITY: u8 = 100;

/// One step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    /// MIDI note number, 0-127; 60 is middle C. A rest keeps its note.
    pub note: u8,
    pub rest: bool,
    /// 1-127.
    pub velocity: u8,
}

impl Step {
    pub fn new(note: u8, velocity: u8) -> Self {
        Self {
            note: note.min(127),
            rest: false,
            velocity: velocity.clamp(1, 127),
        }
    }

    /// The note as stored and sent.
    pub fn note_byte(&self) -> u8 {
        self.note.min(127) | if self.rest { 0x80 } else { 0 }
    }

    pub fn from_bytes(note: u8, velocity: u8) -> Self {
        Self {
            note: note & 0x7F,
            rest: note & 0x80 != 0,
            velocity: velocity.clamp(1, 127),
        }
    }
}

/// A layer's pattern: up to `STEPS` steps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pattern {
    pub steps: Vec<Step>,
}

/// What an NRPN number stands for in a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub layer: Layer,
    /// From 0.
    pub step: usize,
    pub velocity: bool,
}

/// The pattern value with NRPN `number`, if it is one.
pub fn place(number: u16) -> Option<Place> {
    let layer = if number < LAYER_B_OFFSET {
        Layer::A
    } else {
        Layer::B
    };
    let number = number % LAYER_B_OFFSET;
    let within = |first: u16| {
        number
            .checked_sub(first)
            .map(usize::from)
            .filter(|&step| step < STEPS)
    };
    let (step, velocity) = within(NOTE_NUMBER)
        .map(|step| (step, false))
        .or_else(|| Some((within(VELOCITY_NUMBER)?, true)))?;
    Some(Place {
        layer,
        step,
        velocity,
    })
}

impl Place {
    pub fn number(&self) -> u16 {
        let first = if self.velocity {
            VELOCITY_NUMBER
        } else {
            NOTE_NUMBER
        };
        let start = match self.layer {
            Layer::A => 0,
            Layer::B => LAYER_B_OFFSET,
        };
        start + first + self.step as u16
    }
}

/// A note's name, e.g. "C4" for 60.
pub fn note_name(note: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    format!(
        "{}{}",
        NAMES[usize::from(note % 12)],
        i16::from(note / 12) - 1
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_name_steps_of_either_layer() {
        for (number, layer, step, velocity) in [
            (301, Layer::A, 0, false),
            (332, Layer::A, 31, false),
            (333, Layer::A, 0, true),
            (364, Layer::A, 31, true),
            (813, Layer::B, 0, false),
            (876, Layer::B, 31, true),
        ] {
            let expected = Place {
                layer,
                step,
                velocity,
            };
            assert_eq!(place(number), Some(expected), "{number}");
            assert_eq!(expected.number(), number);
        }
        for number in [0, 300, 365, 812, 877] {
            assert_eq!(place(number), None, "{number}");
        }
    }

    #[test]
    fn a_rest_keeps_its_note() {
        let step = Step::from_bytes(188, 120);
        assert_eq!((step.note, step.rest, step.velocity), (60, true, 120));
        assert_eq!(step.note_byte(), 188);
        assert_eq!(note_name(60), "C4");
        assert_eq!(note_name(46), "A#2");
        assert_eq!(note_name(0), "C-1");
    }
}
