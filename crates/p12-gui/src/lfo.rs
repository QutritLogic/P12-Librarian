//! The app's own LFO. It runs on the computer and moves the amount of one mod
//! matrix slot whose source is DC, so it can go anywhere the matrix can. The
//! synth follows those changes at once, where it smooths controllers.

use std::f32::consts::{PI, TAU};
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use p12_core::modulation::{self, End};
use p12_core::param::{Layer, Parameter};
use serde::{Deserialize, Serialize};

/// How often the value is worked out. The synth follows 500 changes a second.
const TICK: Duration = Duration::from_millis(5);
/// Speeds, in Hz. Above these the steps of the wave are too few.
pub const RATES: RangeInclusive<f32> = 0.05..=20.0;
/// The largest depth, the matrix's largest amount.
pub const DEPTH: u8 = 127;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Shape {
    #[default]
    Sine,
    Triangle,
    RampUp,
    RampDown,
    Square,
    /// A new random value each cycle.
    Steps,
    /// From one random value to the next.
    Drift,
}

impl Shape {
    pub const ALL: [Self; 7] = [
        Self::Sine,
        Self::Triangle,
        Self::RampUp,
        Self::RampDown,
        Self::Square,
        Self::Steps,
        Self::Drift,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Sine => "Sine",
            Self::Triangle => "Triangle",
            Self::RampUp => "Ramp up",
            Self::RampDown => "Ramp down",
            Self::Square => "Square",
            Self::Steps => "Random steps",
            Self::Drift => "Random drift",
        }
    }

    /// The wave at `phase` (0 to 1), from -1 to 1. The random ones go by the
    /// values drawn for the last cycle and this one.
    pub fn at(self, phase: f32, (from, to): (f32, f32)) -> f32 {
        match self {
            Self::Sine => (phase * TAU).sin(),
            Self::Triangle if phase < 0.25 => 4.0 * phase,
            Self::Triangle if phase < 0.75 => 2.0 - 4.0 * phase,
            Self::Triangle => 4.0 * phase - 4.0,
            Self::RampUp => 2.0 * phase - 1.0,
            Self::RampDown => 1.0 - 2.0 * phase,
            Self::Square if phase < 0.5 => 1.0,
            Self::Square => -1.0,
            Self::Steps => to,
            Self::Drift => from + (to - from) * (0.5 - 0.5 * (phase * PI).cos()),
        }
    }
}

/// What the LFO does, as set on the page and remembered.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub shape: Shape,
    /// Cycles a second.
    pub rate: f32,
    /// How far it goes to each side, as a matrix amount.
    pub depth: u8,
    /// Where it goes, by the matrix's destination numbers; 0 is nowhere.
    pub destination: i16,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            shape: Shape::Sine,
            rate: 1.0,
            depth: 32,
            destination: 0,
        }
    }
}

impl Settings {
    /// Within what the LFO can do, whatever a settings file says.
    pub fn clamped(mut self) -> Self {
        let (slowest, fastest) = RATES.into_inner();
        self.rate = if self.rate.is_finite() {
            self.rate.clamp(slowest, fastest)
        } else {
            1.0
        };
        self.depth = self.depth.min(DEPTH);
        self
    }
}

/// The mod matrix slot the LFO has taken.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// Its place in `modulation::paths`.
    pub index: usize,
    pub layer: Layer,
    pub destination: i16,
    /// What to give back: the NRPN numbers and values, as sent, of its source,
    /// amount and destination.
    pub before: [(u16, u16); 3],
}

impl Slot {
    /// The source, amount and destination parameters of a slot.
    pub fn parameters(index: usize) -> Option<[&'static Parameter; 3]> {
        let path = modulation::paths().get(index)?;
        match (path.source, path.destination) {
            (End::Chosen(source), End::Chosen(destination)) => {
                Some([source, path.amount, destination])
            }
            _ => None,
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The LFO at work. Stopping it doesn't give the slot back; whoever stops it
/// does that, unless another sound has taken the slot's place.
pub struct Running {
    slot: Slot,
    settings: Arc<Mutex<Settings>>,
    /// Where in its cycle it is, as the bits of an `f32`.
    phase: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Running {
    /// Takes the slot and starts, sending with `send`, which returns false when
    /// nothing more can be sent.
    pub fn start(
        mut send: impl FnMut(u16, u16) -> bool + Send + 'static,
        slot: Slot,
        settings: Settings,
    ) -> Option<Self> {
        let [source, amount, destination] = Slot::parameters(slot.index)?;
        let dc = source.to_wire(modulation::source("DC"));
        let [
            (source_number, _),
            (amount_number, _),
            (destination_number, _),
        ] = slot.before;
        let to = destination.to_wire(slot.destination);
        let settings = Arc::new(Mutex::new(settings.clamped()));
        let phase = Arc::new(AtomicU32::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (settings, phase, stop) = (settings.clone(), phase.clone(), stop.clone());
            thread::spawn(move || {
                // At no amount before it has a source, so that nothing jumps.
                let mut sent = 0;
                let ready = send(amount_number, amount.to_wire(0))
                    && send(destination_number, to)
                    && send(source_number, dc);
                if !ready {
                    return;
                }
                let mut wave = Wave::default();
                let mut last = Instant::now();
                while !stop.load(Ordering::Relaxed) {
                    let now = Instant::now();
                    let settings = *lock(&settings);
                    wave.advance((now - last).as_secs_f32() * settings.rate);
                    last = now;
                    phase.store(wave.phase.to_bits(), Ordering::Relaxed);
                    let level = settings.shape.at(wave.phase, wave.ends);
                    let value = (level * f32::from(settings.depth)).round() as i16;
                    if value != sent {
                        if !send(amount_number, amount.to_wire(value)) {
                            return;
                        }
                        sent = value;
                    }
                    thread::sleep(TICK);
                }
            })
        };
        Some(Self {
            slot,
            settings,
            phase,
            stop,
            thread: Some(thread),
        })
    }

    pub fn slot(&self) -> Slot {
        self.slot
    }

    pub fn settings(&self) -> Settings {
        *lock(&self.settings)
    }

    /// Changes the shape, speed or depth as it runs. Another destination needs
    /// another start.
    pub fn set(&self, settings: Settings) {
        *lock(&self.settings) = settings.clamped();
    }

    pub fn phase(&self) -> f32 {
        f32::from_bits(self.phase.load(Ordering::Relaxed))
    }

    /// Nothing is sent after this returns.
    pub fn stop(mut self) -> Slot {
        self.join();
        self.slot
    }

    fn join(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            // It panicking would have ended the sending all the same.
            let _ = thread.join();
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.join();
    }
}

/// Where the LFO is in its wave, and the random values it goes between.
struct Wave {
    phase: f32,
    ends: (f32, f32),
    seed: u32,
}

impl Default for Wave {
    fn default() -> Self {
        let mut wave = Self {
            phase: 0.0,
            ends: (0.0, 0.0),
            seed: 0x2545_F491,
        };
        wave.ends.1 = wave.random();
        wave
    }
}

impl Wave {
    /// From -1 to 1; varied enough to modulate with, no more.
    fn random(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 23) as f32 - 1.0
    }

    fn advance(&mut self, cycles: f32) {
        self.phase += cycles;
        if self.phase >= 1.0 {
            self.phase = self.phase.fract();
            self.ends = (self.ends.1, self.random());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_stay_within_range_and_start_where_they_should() {
        for shape in Shape::ALL {
            for step in 0..100 {
                let value = shape.at(step as f32 / 100.0, (-1.0, 1.0));
                assert!((-1.0..=1.0).contains(&value), "{shape:?} {value}");
            }
        }
        let at = |shape: Shape, phase| shape.at(phase, (0.0, 1.0));
        assert_eq!(at(Shape::Triangle, 0.25), 1.0);
        assert_eq!(at(Shape::Triangle, 0.75), -1.0);
        assert_eq!(at(Shape::RampUp, 0.0), -1.0);
        assert_eq!(at(Shape::Square, 0.6), -1.0);
        assert_eq!(at(Shape::Drift, 0.0), 0.0);
        assert!(at(Shape::Drift, 0.999) > 0.99);
    }

    #[test]
    fn takes_the_slot_and_then_moves_only_its_amount() {
        let [source, amount, destination] = Slot::parameters(0).unwrap();
        let slot = Slot {
            index: 0,
            layer: Layer::A,
            destination: 5,
            before: [source, amount, destination].map(|p| (p.number, p.to_wire(0))),
        };
        let sent = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&sent);
        let settings = Settings {
            rate: 20.0,
            depth: 40,
            ..Settings::default()
        };
        let send = move |number, value| {
            lock(&into).push((number, value));
            true
        };
        let running = Running::start(send, slot, settings).unwrap();
        thread::sleep(Duration::from_millis(80));
        running.stop();
        let messages = lock(&sent).clone();
        assert_eq!(
            messages[..3],
            [
                (amount.number, amount.to_wire(0)),
                (destination.number, 5),
                (source.number, source.to_wire(modulation::source("DC"))),
            ]
        );
        assert!(messages.len() > 6);
        let range = amount.to_wire(-40)..=amount.to_wire(40);
        for &(number, value) in &messages[3..] {
            assert_eq!(number, amount.number);
            assert!(range.contains(&value));
        }
        thread::sleep(Duration::from_millis(20));
        assert_eq!(lock(&sent).len(), messages.len());
    }

    #[test]
    fn settings_from_a_file_are_brought_into_range() {
        let settings = Settings {
            rate: 1000.0,
            depth: 200,
            ..Settings::default()
        };
        assert_eq!(settings.clamped().rate, 20.0);
        assert_eq!(settings.clamped().depth, 127);
    }
}
