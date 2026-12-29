//! What is being played on the synth, from the app and from a keyboard plugged
//! into the computer, kept track of so that nothing is left sounding.

use std::collections::{BTreeMap, BTreeSet};

use p12_core::channel;

/// Where something is played from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The keyboard panel: its keys, or the computer's.
    App,
    /// A keyboard plugged into the computer.
    Keyboard,
}

/// Takes a message to the synth.
pub type Out = Box<dyn FnMut(&[u8]) + Send>;

/// What one source holds, with the status byte each is to be let go with, as
/// the synth's channel may be changed meanwhile.
#[derive(Default)]
struct Held {
    /// Notes, and the channel they sound on, 0-15.
    notes: BTreeMap<u8, u8>,
    /// The sustain pedal, the pitch bend and channel pressure, while away from
    /// rest: the channel.
    sustain: Option<u8>,
    bend: Option<u8>,
    wheel: Option<u8>,
    pressure: Option<u8>,
}

/// The pitch bend at rest.
pub const CENTRE: u16 = 8192;

pub struct Play {
    /// Sends to the synth, while connected.
    out: Option<Out>,
    app: Held,
    keyboard: Held,
    /// Where the pitch bend and mod wheel were last put, by either.
    bend: u16,
    wheel: u8,
}

impl Default for Play {
    fn default() -> Self {
        Self {
            out: None,
            app: Held::default(),
            keyboard: Held::default(),
            bend: CENTRE,
            wheel: 0,
        }
    }
}

impl Play {
    pub fn connect(&mut self, out: Out) {
        self.disconnect();
        self.out = Some(out);
    }

    /// Lets everything go, and sends nothing more.
    pub fn disconnect(&mut self) {
        self.release(Source::App);
        self.release(Source::Keyboard);
        self.out = None;
    }

    /// The notes being held.
    pub fn notes(&self) -> BTreeSet<u8> {
        let held = self.app.notes.keys().chain(self.keyboard.notes.keys());
        held.copied().collect()
    }

    /// Where the pitch bend (0-16383) and the mod wheel (0-127) are.
    pub fn wheels(&self) -> (u16, u8) {
        (self.bend, self.wheel)
    }

    /// Passes a message on to the synth on `channel` (1-16), if it is one to
    /// play with. Nothing is held while not connected.
    pub fn send(&mut self, source: Source, message: &[u8], channel: u8) {
        let Some(mut message) = channel::playable(message, channel) else {
            return;
        };
        let Some(out) = &mut self.out else {
            return;
        };
        let (held, other) = match source {
            Source::App => (&mut self.app, &self.keyboard),
            Source::Keyboard => (&mut self.keyboard, &self.app),
        };
        let on = message[0] & 0x0F;
        let away = |is_away: bool| is_away.then_some(on);
        match message[0] & 0xF0 {
            0x90 if message[2] > 0 => {
                held.notes.insert(message[1], on);
            }
            0x80 | 0x90 => {
                if let Some(was) = held.notes.remove(&message[1]) {
                    // Still held at the other keyboard: it sounds on.
                    if other.notes.contains_key(&message[1]) {
                        return;
                    }
                    message[0] = (message[0] & 0xF0) | was;
                }
            }
            0xB0 if message[1] == 64 => held.sustain = away(message[2] >= 64),
            0xD0 => held.pressure = away(message[1] > 0),
            0xB0 if message[1] == 1 => {
                held.wheel = away(message[2] > 0);
                self.wheel = message[2];
            }
            0xE0 => {
                self.bend = u16::from(message[1]) | u16::from(message[2]) << 7;
                held.bend = away(self.bend != CENTRE);
            }
            _ => {}
        }
        out(&message);
    }

    /// Lets go of what `source` holds.
    pub fn release(&mut self, source: Source) {
        let held = match source {
            Source::App => &self.app,
            Source::Keyboard => &self.keyboard,
        };
        let notes: Vec<_> = held.notes.iter().map(|(&n, &c)| (n, c)).collect();
        let (sustain, bend) = (held.sustain, held.bend);
        let (wheel, pressure) = (held.wheel, held.pressure);
        for (note, on) in notes {
            self.send(source, &[0x80, note, 0], on + 1);
        }
        if let Some(on) = sustain {
            self.send(source, &[0xB0, 64, 0], on + 1);
        }
        if let Some(on) = bend {
            self.send(source, &[0xE0, 0, 64], on + 1);
        }
        // Left up, it would go on changing the sound with nothing to show it.
        if let Some(on) = wheel {
            self.send(source, &[0xB0, 1, 0], on + 1);
        }
        if let Some(on) = pressure {
            self.send(source, &[0xD0, 0], on + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A connected `Play`, and what it has sent since last asked.
    fn connected() -> (Play, impl Fn() -> Vec<Vec<u8>>) {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let to = Arc::clone(&sent);
        let mut play = Play::default();
        play.connect(Box::new(move |m: &[u8]| {
            to.lock().unwrap().push(m.to_vec())
        }));
        let take = move || std::mem::take(&mut *sent.lock().unwrap());
        (play, take)
    }

    #[test]
    fn a_note_held_at_both_keyboards_sounds_until_both_let_go() {
        let (mut play, sent) = connected();
        play.send(Source::App, &[0x90, 60, 100], 1);
        play.send(Source::Keyboard, &[0x90, 60, 90], 1);
        assert_eq!(sent().len(), 2);
        play.send(Source::App, &[0x80, 60, 0], 1);
        assert!(sent().is_empty());
        assert_eq!(play.notes().len(), 1);
        // A Note On at no velocity lets go too.
        play.send(Source::Keyboard, &[0x90, 60, 0], 1);
        assert_eq!(sent(), [[0x90, 60, 0]]);
        assert!(play.notes().is_empty());
    }

    #[test]
    fn letting_go_covers_notes_the_pedal_and_the_wheels() {
        let (mut play, sent) = connected();
        // As a keyboard on channel 10 sends them, to a synth on channel 2.
        for message in [
            &[0x99, 40, 100][..],
            &[0xB9, 64, 127],
            &[0xE9, 0, 80],
            &[0xB9, 1, 90],
            &[0xD9, 30],
        ] {
            play.send(Source::Keyboard, message, 2);
        }
        sent();
        assert_eq!(play.wheels(), (80 << 7, 90));
        play.release(Source::App);
        assert!(sent().is_empty());
        // On the channel they were played on, though the synth's has changed.
        play.release(Source::Keyboard);
        assert_eq!(
            sent(),
            [
                &[0x81, 40, 0][..],
                &[0xB1, 64, 0],
                &[0xE1, 0, 64],
                &[0xB1, 1, 0],
                &[0xD1, 0]
            ]
        );
        assert_eq!(play.wheels(), (CENTRE, 0));
        play.release(Source::Keyboard);
        assert!(sent().is_empty());
    }

    #[test]
    fn disconnecting_lets_go_first() {
        let (mut play, sent) = connected();
        play.send(Source::App, &[0x90, 60, 100], 1);
        play.disconnect();
        assert_eq!(sent(), [[0x90, 60, 100], [0x80, 60, 0]]);
        play.send(Source::App, &[0x90, 62, 100], 1);
        assert!(sent().is_empty());
        assert!(play.notes().is_empty());
    }
}
