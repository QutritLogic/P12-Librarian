//! What is being played on the synth, from the app and from a keyboard plugged
//! into the computer, kept track of so that nothing is left sounding, and what
//! is played on the synth itself, to show it.

use std::collections::{BTreeMap, BTreeSet};

use p12_core::channel;
use p12_midi::Played;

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
    /// Notes let go from now on keep sounding.
    hold: bool,
    /// The notes Hold keeps sounding, which nothing holds, and their channels.
    kept: BTreeMap<u8, u8>,
    /// The synth's own keys that are down. Only shown: they aren't the app's to
    /// let go of.
    synth: BTreeSet<u8>,
    /// The keyboard's clock is passed on.
    clock: bool,
    /// A clock passed on has been started, and not stopped.
    running: bool,
    /// Where the pitch bend and mod wheel were last put, by either or on the synth.
    bend: u16,
    wheel: u8,
}

impl Default for Play {
    fn default() -> Self {
        Self {
            out: None,
            app: Held::default(),
            keyboard: Held::default(),
            hold: false,
            kept: BTreeMap::new(),
            synth: BTreeSet::new(),
            clock: false,
            running: false,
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
        self.stop();
        self.out = None;
        self.synth.clear();
        (self.bend, self.wheel) = (CENTRE, 0);
    }

    /// Takes in what is played on the synth itself. Nothing is sent: it has
    /// sounded already.
    pub fn played(&mut self, played: Played) {
        // From a synth being disconnected: nothing would let a key go.
        if self.out.is_none() {
            return;
        }
        match played {
            Played::Note { note, down: true } => {
                self.synth.insert(note);
            }
            Played::Note { note, down: false } => {
                self.synth.remove(&note);
            }
            Played::Bend(to) => self.bend = to,
            Played::Wheel(to) => self.wheel = to,
        }
    }

    /// Lets go of everything, Hold included.
    pub fn stop(&mut self) {
        self.release(Source::App);
        self.release(Source::Keyboard);
        self.set_hold(false);
    }

    /// Turning Hold off lets go of what it has kept sounding.
    pub fn set_hold(&mut self, on: bool) {
        self.hold = on;
        if on {
            return;
        }
        let kept = std::mem::take(&mut self.kept);
        if let Some(out) = &mut self.out {
            for (note, channel) in kept {
                out(&[0x80 | channel, note, 0]);
            }
        }
    }

    pub fn holding(&self) -> bool {
        self.hold
    }

    /// Whether the keyboard's clock is passed on. Turning it off stops one that
    /// is running.
    pub fn set_clock(&mut self, on: bool) {
        self.clock = on;
        if !on {
            self.stop_clock();
        }
    }

    /// Passes the keyboard's clock, Start, Continue or Stop on to the synth, if
    /// that is wanted.
    pub fn clock(&mut self, message: &[u8]) {
        if !self.clock || !channel::is_clock(message) {
            return;
        }
        let Some(out) = &mut self.out else {
            return;
        };
        match message[0] {
            0xFA | 0xFB => self.running = true,
            0xFC => self.running = false,
            _ => {}
        }
        out(message);
    }

    /// Stops a clock that nothing will stop any more.
    fn stop_clock(&mut self) {
        if std::mem::take(&mut self.running)
            && let Some(out) = &mut self.out
        {
            out(&[0xFC]);
        }
    }

    /// The notes sounding: those held, here or on the synth, and those Hold keeps.
    pub fn notes(&self) -> BTreeSet<u8> {
        let held = self.app.notes.keys().chain(self.keyboard.notes.keys());
        let kept = held.chain(self.kept.keys());
        kept.chain(&self.synth).copied().collect()
    }

    /// Where the pitch bend (0-16383) and the mod wheel (0-127) are.
    pub fn wheels(&self) -> (u16, u8) {
        (self.bend, self.wheel)
    }

    /// Passes a message on to the synth on `channel` (1-16), if it is one to
    /// play with. Nothing is held while not connected.
    pub fn send(&mut self, source: Source, message: &[u8], channel: u8) {
        self.pass(source, message, channel, self.hold);
    }

    /// As `send`; a note let go is kept sounding if `keep`.
    fn pass(&mut self, source: Source, message: &[u8], channel: u8, keep: bool) {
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
                // Struck again: let go first, or it takes another voice.
                if let Some(was) = self.kept.remove(&message[1]) {
                    out(&[0x80 | was, message[1], 0]);
                }
                held.notes.insert(message[1], on);
            }
            0x80 | 0x90 => {
                if let Some(was) = held.notes.remove(&message[1]) {
                    // Still held at the other keyboard: it sounds on.
                    if other.notes.contains_key(&message[1]) {
                        return;
                    }
                    if keep {
                        self.kept.insert(message[1], was);
                        return;
                    }
                    message[0] = (message[0] & 0xF0) | was;
                } else if self.kept.contains_key(&message[1]) {
                    return;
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

    /// Lets go of what `source` holds, without Hold keeping any of it, and stops
    /// its clock.
    pub fn release(&mut self, source: Source) {
        if source == Source::Keyboard {
            self.stop_clock();
        }
        let held = match source {
            Source::App => &self.app,
            Source::Keyboard => &self.keyboard,
        };
        let notes: Vec<_> = held.notes.iter().map(|(&n, &c)| (n, c)).collect();
        let (sustain, bend) = (held.sustain, held.bend);
        let (wheel, pressure) = (held.wheel, held.pressure);
        for (note, on) in notes {
            self.pass(source, &[0x80, note, 0], on + 1, false);
        }
        if let Some(on) = sustain {
            self.pass(source, &[0xB0, 64, 0], on + 1, false);
        }
        if let Some(on) = bend {
            self.pass(source, &[0xE0, 0, 64], on + 1, false);
        }
        // Left up, it would go on changing the sound with nothing to show it.
        if let Some(on) = wheel {
            self.pass(source, &[0xB0, 1, 0], on + 1, false);
        }
        if let Some(on) = pressure {
            self.pass(source, &[0xD0, 0], on + 1, false);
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
    fn clock_is_passed_on_only_if_wanted_and_stopped_if_left_running() {
        let (mut play, sent) = connected();
        play.clock(&[0xFA]);
        play.clock(&[0xF8]);
        assert!(sent().is_empty());
        play.set_clock(true);
        for message in [&[0xFA][..], &[0xF8], &[0xFC], &[0xFB], &[0xF8], &[0xFE]] {
            play.clock(message);
        }
        assert_eq!(sent(), [[0xFA], [0xF8], [0xFC], [0xFB], [0xF8]]);
        // Of the two, only the keyboard has a clock.
        play.release(Source::App);
        assert!(sent().is_empty());
        play.release(Source::Keyboard);
        assert_eq!(sent(), [[0xFC]]);
        play.release(Source::Keyboard);
        assert!(sent().is_empty());

        play.clock(&[0xFA]);
        play.set_clock(false);
        play.clock(&[0xF8]);
        assert_eq!(sent(), [[0xFA], [0xFC]]);

        // Kept on for the next synth, and stopped on the one that is left.
        play.set_clock(true);
        play.clock(&[0xFA]);
        play.disconnect();
        assert_eq!(sent(), [[0xFA], [0xFC]]);
        play.clock(&[0xF8]);
        assert!(sent().is_empty());
    }

    #[test]
    fn what_is_played_on_the_synth_is_only_shown() {
        let (mut play, sent) = connected();
        let note = |note, down| Played::Note { note, down };
        play.played(note(60, true));
        play.played(note(64, true));
        play.played(Played::Bend(16383));
        play.played(Played::Wheel(90));
        assert_eq!(play.notes(), BTreeSet::from([60, 64]));
        assert_eq!(play.wheels(), (16383, 90));
        // Hold here doesn't keep them, nor does letting everything go end them.
        play.set_hold(true);
        play.played(note(60, false));
        play.stop();
        assert_eq!(play.notes(), BTreeSet::from([64]));
        // One also held here stays lit until both let go.
        play.send(Source::App, &[0x90, 64, 100], 1);
        play.played(note(64, false));
        assert_eq!(play.notes(), BTreeSet::from([64]));
        play.send(Source::App, &[0x80, 64, 0], 1);
        assert!(play.notes().is_empty());
        assert_eq!(sent(), [[0x90, 64, 100], [0x80, 64, 0]]);

        play.played(note(67, true));
        play.disconnect();
        play.played(note(69, true));
        assert!(play.notes().is_empty() && sent().is_empty());
        assert_eq!(play.wheels(), (CENTRE, 0));
    }

    #[test]
    fn hold_keeps_notes_sounding_until_turned_off() {
        let (mut play, sent) = connected();
        play.set_hold(true);
        play.send(Source::App, &[0x90, 60, 100], 1);
        play.send(Source::Keyboard, &[0x90, 64, 100], 1);
        sent();
        play.send(Source::App, &[0x80, 60, 0], 1);
        play.send(Source::Keyboard, &[0x80, 64, 0], 1);
        // Nor does a second Note Off end them.
        play.send(Source::Keyboard, &[0x80, 64, 0], 1);
        assert!(sent().is_empty());
        assert_eq!(play.notes().len(), 2);
        // Struck again, a note is let go first.
        play.send(Source::App, &[0x90, 60, 90], 1);
        assert_eq!(sent(), [[0x80, 60, 0], [0x90, 60, 90]]);
        play.send(Source::App, &[0x80, 60, 0], 1);
        // Unplugging a keyboard doesn't end what was held before.
        play.release(Source::Keyboard);
        assert!(sent().is_empty());
        play.set_hold(false);
        assert_eq!(sent(), [[0x80, 60, 0], [0x80, 64, 0]]);
        assert!(play.notes().is_empty());
    }

    #[test]
    fn unplugging_and_disconnecting_with_hold_on_leave_nothing() {
        let (mut play, sent) = connected();
        play.set_hold(true);
        // Still down as the keyboard goes: let go, not kept.
        play.send(Source::Keyboard, &[0x90, 60, 100], 1);
        play.release(Source::Keyboard);
        assert_eq!(sent(), [[0x90, 60, 100], [0x80, 60, 0]]);
        play.send(Source::App, &[0x90, 62, 100], 1);
        play.send(Source::App, &[0x80, 62, 0], 1);
        play.disconnect();
        assert_eq!(sent(), [[0x90, 62, 100], [0x80, 62, 0]]);
        assert!(!play.holding() && play.notes().is_empty());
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
