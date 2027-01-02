//! Channel messages from a keyboard, made fit to pass on to the synth.
//!
//! What is played goes through; what could change what the synth has stored,
//! selected or set up doesn't: SysEx and the other system messages, Program
//! Change and Bank Select, and the controllers that make up NRPN.

/// Controllers that aren't passed on: Bank Select (0, 32), data entry and the
/// parameter numbers of NRPN and RPN (6, 38, 96-101), and the channel mode
/// messages that reset controllers, switch Local Control or change the mode.
fn held_back(controller: u8) -> bool {
    matches!(controller, 0 | 6 | 32 | 38 | 96..=101 | 121 | 122 | 124..=127)
}

/// Whether `message` is MIDI clock, or the Start, Continue or Stop that go with
/// it. They have no channel.
pub fn is_clock(message: &[u8]) -> bool {
    matches!(message, [0xF8 | 0xFA..=0xFC])
}

/// `message` as it is sent to the synth on `channel` (1-16), or `None` if it
/// isn't passed on. It is a note, pressure, pitch bend or controller message.
pub fn playable(message: &[u8], channel: u8) -> Option<Vec<u8>> {
    let (&status, data) = message.split_first()?;
    let length = match status & 0xF0 {
        0x80 | 0x90 | 0xA0 | 0xB0 | 0xE0 => 2,
        0xD0 => 1,
        _ => return None,
    };
    if data.len() != length || data.iter().any(|&b| b > 0x7F) {
        return None;
    }
    if status & 0xF0 == 0xB0 && held_back(data[0]) {
        return None;
    }
    let mut sent = vec![(status & 0xF0) | (channel.clamp(1, 16) - 1)];
    sent.extend_from_slice(data);
    Some(sent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_is_told_from_the_rest() {
        for status in [0xF8, 0xFA, 0xFB, 0xFC] {
            assert!(is_clock(&[status]));
            assert_eq!(playable(&[status], 1), None);
        }
        // Time code, song position, active sensing, reset and a note.
        for message in [
            &[0xF1, 0][..],
            &[0xF2, 0, 0],
            &[0xFE],
            &[0xFF],
            &[0x90, 60, 1],
            &[],
        ] {
            assert!(!is_clock(message));
        }
    }

    #[test]
    fn playing_is_passed_on_in_the_synths_channel() {
        for message in [
            &[0x90, 60, 100][..],
            &[0x80, 60, 0],
            &[0xA0, 60, 20],
            &[0xB0, 1, 64],
            &[0xB0, 64, 127],
            &[0xB0, 123, 0],
            &[0xD0, 90],
            &[0xE0, 0, 64],
        ] {
            let mut from = message.to_vec();
            from[0] |= 9;
            let sent = playable(&from, 3).expect("passed on");
            assert_eq!(sent[0], message[0] | 2, "{message:?}");
            assert_eq!(sent[1..], message[1..]);
        }
    }

    #[test]
    fn what_could_change_the_synth_is_not() {
        for message in [
            &[0xF0, 0x01, 0x2A, 0x02, 0xF7][..], // SysEx
            &[0xC0, 5],                          // Program Change
            &[0xB0, 32, 1],                      // Bank Select
            &[0xB0, 99, 8],                      // NRPN
            &[0xB0, 6, 1],                       // Data entry
            &[0xB0, 122, 0],                     // Local Control
            &[0xF8],                             // Clock
            &[0x90, 60],                         // Cut short
            &[0x90, 0x80, 1],                    // Not data bytes
            &[60, 100],                          // No status
            &[],
        ] {
            assert_eq!(playable(message, 1), None, "{message:?}");
        }
    }
}
