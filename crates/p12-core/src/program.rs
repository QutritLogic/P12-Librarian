//! A single unpacked Prophet 12 program (1024 bytes).

use std::fmt;
use std::ops::Range;

use crate::arp::{self, Pattern, Step};
use crate::pack::{self, PROGRAM_SIZE};
use crate::param::{self, Layer};
use crate::{Error, Result, name, offsets};

/// Name byte ranges, found by inspecting real dumps (OS 1.x). Each layer
/// occupies 512 bytes (Layer B = Layer A + 512, like the NRPN numbering),
/// but byte offsets do NOT equal NRPN numbers: the name NRPNs are 480-499.
const LAYER_A_NAME: Range<usize> = 402..422;
const LAYER_B_NAME: Range<usize> = 914..934;
/// The NRPN number of the first character of Layer A's name, from the manual.
const NAME_NUMBER: u16 = 480;

/// Each layer is one half of the program. The synth's own "Copy A -> B"
/// makes the B half an exact copy of the A half, name included (verified by
/// diffing edit buffer dumps before and after it).
const LAYER_SIZE: usize = PROGRAM_SIZE / 2;

/// Where a layer keeps its arpeggiator pattern: the number of steps, the
/// notes and the velocities.
const ARP_LENGTH: usize = 301;
const ARP_NOTES: usize = 306;
const ARP_VELOCITIES: usize = 338;

/// Offsets (within a layer) that hold the same value in both layers of every
/// real program examined, even when the layers differ: probably program-wide
/// settings stored twice. Copying a layer from another program keeps the
/// target's own values here so the two copies stay in step.
const MIRRORED_OFFSETS: [usize; 2] = [23, 293];

/// An offset (within a layer) that the synth stores as 0 whatever it is sent
/// (OS 1.4.2, tried with 0, 1, 64 and 127). Its edit buffer keeps the value
/// sent, also when another program is selected, and has been seen to hold 127.
/// What it is for isn't known.
const UNSTORED_OFFSET: usize = 440;

#[derive(Clone, PartialEq, Eq)]
pub struct Program {
    data: Box<[u8; PROGRAM_SIZE]>,
}

impl Program {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let data: [u8; PROGRAM_SIZE] = bytes
            .try_into()
            .map_err(|_| Error::WrongProgramSize(bytes.len()))?;
        Ok(Self {
            data: Box::new(data),
        })
    }

    pub fn from_packed(packed: &[u8]) -> Result<Self> {
        Self::from_bytes(&pack::unpack(packed)?)
    }

    pub fn to_packed(&self) -> Vec<u8> {
        pack::pack(&self.data[..])
    }

    pub fn as_bytes(&self) -> &[u8; PROGRAM_SIZE] {
        &self.data
    }

    /// Whether a slot that was sent this program and now holds `held` stored it.
    /// Every byte has to match, but the one per layer that the synth doesn't
    /// store may also be 0.
    pub fn is_stored_as(&self, held: &Program) -> bool {
        let pairs = self.data.iter().zip(held.data.iter());
        pairs.enumerate().all(|(offset, (sent, held))| {
            sent == held || (offset % LAYER_SIZE == UNSTORED_OFFSET && *held == 0)
        })
    }

    /// The program name as shown on the panel (Layer A).
    pub fn name(&self) -> String {
        decode_name(&self.data[LAYER_A_NAME])
    }

    pub fn layer_b_name(&self) -> String {
        decode_name(&self.data[LAYER_B_NAME])
    }

    /// What the edit buffer should hold after programs have been stored. The
    /// synth loads every program it receives into the edit buffer, so `self`,
    /// the edit buffer as read before the writes, has to be sent back. `slots`
    /// is what each written slot held and what it holds now. If `self` was an
    /// unchanged copy of one of them there were no edits to keep, and that
    /// slot's new program is used, so that a rename or a swap doesn't leave the
    /// old sound behind.
    pub fn edit_buffer_after<'a>(&'a self, slots: &[(&Program, &'a Program)]) -> &'a Program {
        let mut new = slots
            .iter()
            .filter(|(held, _)| self.is_stored_as(held))
            .map(|&(_, holds)| holds);
        match new.next() {
            // Copies that now differ: no telling which one was being played.
            Some(first) if new.all(|other| other == first) => first,
            _ => self,
        }
    }

    /// This program with its Layer B replaced by `source`'s Layer A (sound and
    /// name), like the synth's "Copy A -> B" across two programs. Layer A is
    /// unchanged.
    pub fn with_layer_b_from(&self, source: &Program) -> Program {
        let mut data = self.data.clone();
        data[LAYER_SIZE..].copy_from_slice(&source.data[..LAYER_SIZE]);
        for offset in MIRRORED_OFFSETS {
            data[LAYER_SIZE + offset] = self.data[offset];
        }
        Program { data }
    }

    /// Identifies the sound: a hash of the program with its Layer A (panel) name
    /// left out, so it stays the same when the program is renamed, moved to
    /// another slot or saved to a file. Programs that sound the same share it.
    /// 16 hex digits (64-bit FNV-1a); stored in the tags file, so it must not
    /// change between versions.
    pub fn fingerprint(&self) -> String {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for (offset, &byte) in self.data.iter().enumerate() {
            if !LAYER_A_NAME.contains(&offset) {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0100_0000_01b3);
            }
        }
        format!("{hash:016x}")
    }

    /// The value of the parameter with NRPN `number`, if it is one of
    /// `param`'s and the byte is in its range.
    pub fn value(&self, number: u16) -> Option<i16> {
        let (parameter, offset) = locate(number)?;
        parameter.from_wire(self.data[offset].into())
    }

    /// Sets the parameter with NRPN `number`, as the synth does with its edit
    /// buffer. `value` is as shown, and ignored if out of range.
    pub fn set_value(&mut self, number: u16, value: i16) {
        let Some((parameter, offset)) = locate(number) else {
            return;
        };
        let Ok(byte) = u8::try_from(parameter.to_wire(value)) else {
            return;
        };
        if value < parameter.min || value > parameter.max {
            return;
        }
        self.data[offset] = byte;
        if parameter.shared {
            self.data[offset + LAYER_SIZE] = byte;
        }
    }

    /// Takes in an NRPN change to a parameter or to the arpeggiator's pattern,
    /// as the synth does with its edit buffer. Others are ignored.
    pub fn apply_nrpn(&mut self, number: u16, wire: u16) {
        if let Some(place) = arp::place(number) {
            let first = if place.velocity {
                ARP_VELOCITIES
            } else {
                ARP_NOTES
            };
            if let Ok(byte) = u8::try_from(wire) {
                self.data[layer_start(place.layer) + first + place.step] = byte;
            }
        } else if let Some((parameter, _)) = param::by_number(number)
            && let Some(value) = parameter.from_wire(wire)
        {
            self.set_value(number, value);
        } else if let Some(offset) = name_offset(number)
            && let Ok(byte @ 0x20..0x7F) = u8::try_from(wire)
        {
            self.data[offset] = byte;
        }
    }

    pub fn arp_pattern(&self, layer: Layer) -> Pattern {
        let start = layer_start(layer);
        let length = usize::from(self.data[start + ARP_LENGTH]).min(arp::STEPS);
        let steps = (0..length)
            .map(|i| {
                Step::from_bytes(
                    self.data[start + ARP_NOTES + i],
                    self.data[start + ARP_VELOCITIES + i],
                )
            })
            .collect();
        Pattern { steps }
    }

    /// Stores the first `arp::STEPS` steps. As the synth does, the slots after
    /// them are filled with rests of the first note.
    pub fn set_arp_pattern(&mut self, layer: Layer, pattern: &Pattern) {
        let start = layer_start(layer);
        let steps = &pattern.steps[..pattern.steps.len().min(arp::STEPS)];
        let unused = Step {
            note: steps.first().map_or(127, |s| s.note),
            rest: true,
            velocity: arp::DEFAULT_VELOCITY,
        };
        self.data[start + ARP_LENGTH] = steps.len() as u8;
        for i in 0..arp::STEPS {
            let step = steps.get(i).unwrap_or(&unused);
            self.data[start + ARP_NOTES + i] = step.note_byte();
            self.data[start + ARP_VELOCITIES + i] = step.velocity.clamp(1, 127);
        }
    }

    /// Sets the Layer A (panel) name, padded with spaces as the synth does.
    pub fn set_name(&mut self, name: &str) -> Result<()> {
        name::validate(name)?;
        let field = &mut self.data[LAYER_A_NAME];
        field.fill(b' ');
        field[..name.len()].copy_from_slice(name.as_bytes());
        Ok(())
    }
}

/// The NRPN numbers and values that give Layer B a name, padded with spaces as
/// the synth does.
pub fn layer_b_name_changes(name: &str) -> impl Iterator<Item = (u16, u16)> {
    let first = NAME_NUMBER + param::LAYER_B_OFFSET;
    let bytes = name.bytes().chain(std::iter::repeat(b' '));
    (first..).zip(bytes.take(LAYER_B_NAME.len()).map(u16::from))
}

/// The byte of a name's character with NRPN `number`, if it is one.
fn name_offset(number: u16) -> Option<usize> {
    let layers = [(0, LAYER_A_NAME), (param::LAYER_B_OFFSET, LAYER_B_NAME)];
    layers.into_iter().find_map(|(layer, mut name)| {
        let at = number.checked_sub(NAME_NUMBER + layer)?;
        name.nth(at.into())
    })
}

/// The parameter with NRPN `number`, and the byte it is stored in. Shared ones
/// are read from the Layer A half.
fn locate(number: u16) -> Option<(&'static param::Parameter, usize)> {
    let (parameter, layer) = param::by_number(number)?;
    Some((
        parameter,
        layer_start(layer) + offsets::offset(parameter.number)?,
    ))
}

fn layer_start(layer: Layer) -> usize {
    match layer {
        Layer::A => 0,
        Layer::B => LAYER_SIZE,
    }
}

fn decode_name(bytes: &[u8]) -> String {
    let name: String = bytes
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| {
            if (0x20..0x7F).contains(&b) {
                b as char
            } else {
                '?'
            }
        })
        .collect();
    name.trim_end().to_string()
}

impl fmt::Debug for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Program")
            .field("name", &self.name())
            .finish_non_exhaustive()
    }
}

/// Test helper: a blank program with the given Layer A name.
#[cfg(test)]
pub(crate) fn named(name: &str) -> Program {
    let mut data = [0u8; PROGRAM_SIZE];
    data[LAYER_A_NAME].fill(b' ');
    data[LAYER_A_NAME.start..][..name.len()].copy_from_slice(name.as_bytes());
    Program::from_bytes(&data).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_buffer_after_writes() {
        let named = |name: &str| {
            let mut p = Program::from_bytes(&[0; PROGRAM_SIZE]).unwrap();
            p.set_name(name).unwrap();
            p
        };
        let (a, b, c, edited) = (named("A"), named("B"), named("C"), named("Edited"));
        // Edits that are in no slot stay.
        assert_eq!(edited.edit_buffer_after(&[(&a, &b)]), &edited);
        // An unchanged copy of a written slot follows it.
        assert_eq!(a.edit_buffer_after(&[(&a, &b), (&b, &a)]), &b);
        // So do several copies that were given the same program.
        assert_eq!(a.edit_buffer_after(&[(&a, &b), (&a, &b)]), &b);
        // Copies given different programs can't be told apart.
        assert_eq!(a.edit_buffer_after(&[(&a, &b), (&a, &c)]), &a);
        // A slot that wasn't the one being played doesn't matter.
        assert_eq!(a.edit_buffer_after(&[(&b, &c)]), &a);
        assert_eq!(a.edit_buffer_after(&[]), &a);
        // The byte that slots don't keep is no edit; any other is.
        let with = |offset: usize| {
            let mut data = *a.as_bytes();
            data[offset] = 127;
            Program::from_bytes(&data).unwrap()
        };
        assert_eq!(with(440).edit_buffer_after(&[(&a, &b)]), &b);
        assert_eq!(with(441).edit_buffer_after(&[(&a, &b)]), &with(441));
    }

    #[test]
    fn only_the_byte_the_synth_does_not_store_may_differ() {
        let with = |offset: usize, value| {
            let mut data = [5; PROGRAM_SIZE];
            data[offset] = value;
            Program::from_bytes(&data).unwrap()
        };
        let sent = with(0, 5);
        assert!(sent.is_stored_as(&sent));
        for offset in 0..PROGRAM_SIZE {
            let unstored = [440, 952].contains(&offset);
            assert_eq!(sent.is_stored_as(&with(offset, 0)), unstored, "{offset}");
            // Neither what was sent nor 0.
            assert!(!sent.is_stored_as(&with(offset, 6)), "{offset}");
            // 0 was sent, so it is what has to be there.
            assert!(!with(offset, 0).is_stored_as(&sent), "{offset}");
        }
    }

    #[test]
    fn reads_padded_name() {
        assert_eq!(named("Brass Pad").name(), "Brass Pad");
    }

    #[test]
    fn every_parameter_has_a_byte_of_its_own() {
        let mut offsets: Vec<usize> = param::parameters()
            .iter()
            .flat_map(|p| {
                let b = (!p.shared).then(|| locate(p.number_in(Layer::B)));
                [Some(locate(p.number)), b].into_iter().flatten()
            })
            .map(|found| found.expect("mapped").1)
            .collect();
        let count = offsets.len();
        offsets.sort_unstable();
        offsets.dedup();
        assert_eq!(offsets.len(), count);
        for name in [LAYER_A_NAME, LAYER_B_NAME] {
            assert!(!offsets.iter().any(|o| name.contains(o)));
        }
    }

    #[test]
    fn reads_and_sets_parameters_where_the_synth_keeps_them() {
        let mut program = Program::from_bytes(&[0; PROGRAM_SIZE]).unwrap();
        let number = |name| param::find(name).unwrap().number;
        // Offsets measured on a real synth.
        for (name, offset, value, byte) in [
            ("osc1.pitch", 0, 60, 60),
            ("osc2.pitch", 1, 72, 72),
            ("delay1.time", 96, 200, 200),
            ("delay4.pan", 167, 64, 64),
            ("feedback.amount", 94, -20, 107),
            ("arp.bpm", 256, 125, 125),
            ("osc.fm-mode", 64, 1, 1),
        ] {
            program.set_value(number(name), value);
            assert_eq!(program.as_bytes()[offset], byte, "{name}");
            assert_eq!(program.value(number(name)), Some(value), "{name}");
        }
        // Layer B is the second half; the split settings are kept in both.
        program.set_value(number("osc1.pitch") + 512, 48);
        assert_eq!(program.as_bytes()[512], 48);
        assert_eq!(program.value(number("osc1.pitch")), Some(60));
        program.set_value(number("split.point"), 62);
        assert_eq!(program.as_bytes()[424], 62);
        assert_eq!(program.as_bytes()[936], 62);
        program.set_value(number("lpf.frequency"), 999);
        assert_eq!(program.value(number("lpf.frequency")), Some(0));
    }

    #[test]
    fn keeps_the_arpeggiator_pattern_as_the_synth_does() {
        let mut program = Program::from_bytes(&[0; PROGRAM_SIZE]).unwrap();
        assert!(program.arp_pattern(Layer::A).steps.is_empty());
        // Four notes, as in a program from the synth.
        let pattern = Pattern {
            steps: [70, 61, 54, 65].map(|n| Step::new(n, 97)).to_vec(),
        };
        program.set_arp_pattern(Layer::B, &pattern);
        let bytes = program.as_bytes();
        assert_eq!(bytes[512 + 301], 4);
        assert_eq!(bytes[512 + 306..512 + 311], [70, 61, 54, 65, 198]);
        assert_eq!(bytes[512 + 338..512 + 343], [97, 97, 97, 97, 100]);
        assert_eq!(program.arp_pattern(Layer::B), pattern);
        assert!(program.arp_pattern(Layer::A).steps.is_empty());

        // NRPN 814 is Layer B's second note, 846 its second velocity.
        program.apply_nrpn(814, 128 + 62);
        program.apply_nrpn(846, 3);
        let second = program.arp_pattern(Layer::B).steps[1];
        assert_eq!((second.note, second.rest, second.velocity), (62, true, 3));
        program.apply_nrpn(90, 80);
        assert_eq!(program.value(90), Some(80));
    }

    #[test]
    fn names_at_offsets_seen_in_real_dumps() {
        let mut data = [0u8; PROGRAM_SIZE];
        data[402..422].copy_from_slice(b"BOF Cascade 5th     ");
        data[914..934].copy_from_slice(b"Basic Program B     ");
        let program = Program::from_bytes(&data).unwrap();
        assert_eq!(program.name(), "BOF Cascade 5th");
        assert_eq!(program.layer_b_name(), "Basic Program B");
    }

    #[test]
    fn layer_b_is_named_by_nrpn() {
        let mut program = named("Pad");
        let mut numbers = Vec::new();
        for name in ["A name of 20 letters", "Strings"] {
            for (number, value) in layer_b_name_changes(name) {
                program.apply_nrpn(number, value);
                numbers.push(number);
            }
            assert_eq!(program.layer_b_name(), name);
        }
        assert_eq!((numbers[0], numbers[19], numbers.len()), (992, 1011, 40));
        assert_eq!(program.name(), "Pad");
        // None of them is a parameter or in a pattern.
        for number in numbers {
            assert!(param::by_number(number).is_none() && arp::place(number).is_none());
        }
    }

    #[test]
    fn set_name_pads_and_validates() {
        let mut program = named("A Much Longer Name");
        program.set_name("Short").unwrap();
        assert_eq!(&program.as_bytes()[LAYER_A_NAME], b"Short               ");
        assert_eq!(program.name(), "Short");
        assert!(program.set_name("No/Slash").is_err());
        assert_eq!(program.name(), "Short");
    }

    #[test]
    fn copies_source_layer_a_into_layer_b() {
        let mut target = [1u8; PROGRAM_SIZE];
        target[..LAYER_SIZE].fill(2);
        target[23] = 10;
        target[293] = 3;
        target[LAYER_A_NAME].copy_from_slice(b"Target              ");
        let target = Program::from_bytes(&target).unwrap();
        let mut source = [7u8; PROGRAM_SIZE];
        source[23] = 9;
        source[LAYER_A_NAME].copy_from_slice(b"Source Lead         ");
        let source = Program::from_bytes(&source).unwrap();

        let result = target.with_layer_b_from(&source);
        assert_eq!(
            &result.as_bytes()[..LAYER_SIZE],
            &target.as_bytes()[..LAYER_SIZE]
        );
        assert_eq!(result.name(), "Target");
        assert_eq!(result.layer_b_name(), "Source Lead");
        for i in 0..LAYER_SIZE {
            let expected = if MIRRORED_OFFSETS.contains(&i) {
                target.as_bytes()[i]
            } else {
                source.as_bytes()[i]
            };
            assert_eq!(result.as_bytes()[LAYER_SIZE + i], expected, "offset {i}");
        }
    }

    #[test]
    fn copying_own_layer_matches_the_synths_copy_a_to_b() {
        // Within one program the mirrored bytes are already equal, so the
        // result is exactly what the synth produces: B half = A half.
        let mut data: Vec<u8> = (0..PROGRAM_SIZE).map(|i| (i % 251) as u8).collect();
        for offset in MIRRORED_OFFSETS {
            data[LAYER_SIZE + offset] = data[offset];
        }
        let program = Program::from_bytes(&data).unwrap();
        let copied = program.with_layer_b_from(&program);
        assert_eq!(
            &copied.as_bytes()[LAYER_SIZE..],
            &program.as_bytes()[..LAYER_SIZE]
        );
    }

    #[test]
    fn fingerprint_ignores_the_panel_name_only() {
        let mut program = named("Brass Pad");
        let original = program.fingerprint();
        assert_eq!(original.len(), 16);
        program.set_name("Renamed").unwrap();
        assert_eq!(program.fingerprint(), original);

        let mut data = *program.as_bytes();
        data[0] ^= 1; // a sound parameter
        assert_ne!(Program::from_bytes(&data).unwrap().fingerprint(), original);
        let mut data = *program.as_bytes();
        data[LAYER_B_NAME.start] = b'X'; // Layer B's name is part of the sound's layer
        assert_ne!(Program::from_bytes(&data).unwrap().fingerprint(), original);
    }

    #[test]
    fn fingerprint_is_stable() {
        // Saved in users' tag files: changing the hash would lose their tags.
        let data: Vec<u8> = (0..PROGRAM_SIZE).map(|i| (i % 251) as u8).collect();
        assert_eq!(
            Program::from_bytes(&data).unwrap().fingerprint(),
            "3fe9ba672eb4fcf9"
        );
    }

    #[test]
    fn rejects_wrong_size() {
        assert_eq!(
            Program::from_bytes(&[0; 10]),
            Err(Error::WrongProgramSize(10))
        );
    }

    #[test]
    fn packed_round_trip() {
        let program = named("Round Trip");
        assert_eq!(Program::from_packed(&program.to_packed()).unwrap(), program);
    }
}
