//! NRPN messages: a parameter number and a value, each in two 7-bit halves,
//! sent as four Control Changes (CC 99, 98, 6 and 38).

const NUMBER_MSB: u8 = 99;
const NUMBER_LSB: u8 = 98;
const VALUE_MSB: u8 = 6;
const VALUE_LSB: u8 = 38;

/// The messages that set `number` to `value` on `channel` (1-16).
pub fn messages(channel: u8, number: u16, value: u16) -> [[u8; 3]; 4] {
    let status = 0xB0 | (channel.clamp(1, 16) - 1);
    let half = |n: u16, shift: u16| ((n >> shift) & 0x7F) as u8;
    [
        [status, NUMBER_MSB, half(number, 7)],
        [status, NUMBER_LSB, half(number, 0)],
        [status, VALUE_MSB, half(value, 7)],
        [status, VALUE_LSB, half(value, 0)],
    ]
}

/// A parameter change received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    /// 1-16.
    pub channel: u8,
    pub number: u16,
    pub value: u16,
}

/// Puts NRPN messages back together into parameter changes.
#[derive(Default)]
pub struct Decoder {
    number: [u8; 2],
    value_msb: u8,
}

impl Decoder {
    /// Takes in one MIDI message; a change is complete with its last message.
    pub fn feed(&mut self, message: &[u8]) -> Option<Change> {
        let &[status @ 0xB0..=0xBF, controller, data] = message else {
            return None;
        };
        match controller {
            NUMBER_MSB => self.number[0] = data,
            NUMBER_LSB => self.number[1] = data,
            VALUE_MSB => self.value_msb = data,
            VALUE_LSB => {
                let join = |msb: u8, lsb: u8| u16::from(msb) << 7 | u16::from(lsb);
                return Some(Change {
                    channel: (status & 0x0F) + 1,
                    number: join(self.number[0], self.number[1]),
                    value: join(self.value_msb, data),
                });
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_into_halves() {
        assert_eq!(
            messages(1, 602, 130),
            [[0xB0, 99, 4], [0xB0, 98, 90], [0xB0, 6, 1], [0xB0, 38, 2]]
        );
    }

    #[test]
    fn decodes_what_was_encoded() {
        let mut decoder = Decoder::default();
        let changes: Vec<_> = messages(3, 1048, 1)
            .iter()
            .filter_map(|m| decoder.feed(m))
            .collect();
        assert_eq!(
            changes,
            [Change {
                channel: 3,
                number: 1048,
                value: 1
            }]
        );
        assert_eq!(decoder.feed(&[0x90, 38, 1]), None);
    }
}
