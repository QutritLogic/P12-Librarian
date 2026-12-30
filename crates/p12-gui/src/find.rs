//! Finding the slot that holds the sound being edited. The synth gives the sound
//! but can't be asked which program it is on, so programs are read one at a
//! time until one holds it.

use std::collections::VecDeque;

use p12_core::location::{BANKS, PROGRAMS_PER_BANK};
use p12_core::param::{self, Layer};
use p12_core::{Location, Program};

/// A search under way.
pub struct Search {
    sound: Program,
    to_read: VecDeque<Location>,
    /// The slot the sound was last known to be in, where its names are enough:
    /// it may have been changed since it was stored.
    remembered: Option<Location>,
    /// Elsewhere, the closest slot with the same names so far, and how many
    /// bytes of it differ.
    closest: Option<(usize, Location)>,
    /// The slot being read.
    awaited: Option<Location>,
    /// How many slots have been asked for.
    pub asked: usize,
}

impl Search {
    /// Looks for `sound` in the `remembered` slot, then in its bank, then in
    /// all the others, User banks first.
    pub fn new(sound: Program, remembered: Option<Location>) -> Self {
        let mut slots: Vec<Location> = (0..BANKS)
            .flat_map(|bank| (0..PROGRAMS_PER_BANK).map(move |p| Location::new(bank, p)))
            .filter_map(Result::ok)
            .collect();
        if let Some(r) = remembered {
            slots.sort_by_key(|&l| (l != r, l.bank() != r.bank()));
        }
        Self {
            sound,
            to_read: slots.into(),
            remembered,
            closest: None,
            awaited: None,
            asked: 0,
        }
    }

    /// The next slot to read; `None` while one is being read.
    pub fn next_slot(&mut self) -> Option<Location> {
        if self.awaited.is_some() {
            return None;
        }
        self.awaited = self.to_read.pop_front();
        self.asked += usize::from(self.awaited.is_some());
        self.awaited
    }

    /// Whether `location` is the slot being read.
    pub fn awaits(&self, location: Location) -> bool {
        self.awaited == Some(location)
    }

    /// Takes in what the awaited slot holds. Once the search is over, the slot
    /// found, or `Some(None)` if the sound is stored nowhere under its names.
    pub fn take(
        &mut self,
        location: Location,
        stored: &Program,
    ) -> Option<Option<(Location, bool)>> {
        if !self.awaits(location) {
            return None;
        }
        self.awaited = None;
        if stored.name() == self.sound.name() && stored.layer_b_name() == self.sound.layer_b_name()
        {
            let pairs = stored.as_bytes().iter().zip(self.sound.as_bytes());
            let differing = pairs.filter(|(a, b)| a != b).count();
            let as_stored = differing == 0 || same_sound(stored, &self.sound);
            if as_stored || self.remembered == Some(location) {
                return Some(Some((location, as_stored)));
            }
            if self.closest.is_none_or(|(least, _)| differing < least) {
                self.closest = Some((differing, location));
            }
        }
        let closest = self.closest.map(|(_, location)| (location, false));
        self.to_read.is_empty().then_some(closest)
    }
}

/// Whether two programs hold the same sound: every parameter and both patterns.
fn same_sound(a: &Program, b: &Program) -> bool {
    let layers = [Layer::A, Layer::B];
    param::parameters().iter().all(|p| {
        layers
            .iter()
            .all(|&l| a.value(p.number_in(l)) == b.value(p.number_in(l)))
    }) && layers.iter().all(|&l| a.arp_pattern(l) == b.arp_pattern(l))
}

#[cfg(test)]
mod tests {
    use super::*;
    use p12_core::pack::PROGRAM_SIZE;

    fn at(slot: &str) -> Location {
        slot.parse().unwrap()
    }

    fn sound(name: &str, byte: u8) -> Program {
        let mut data = [0; PROGRAM_SIZE];
        data[0] = byte;
        let mut program = Program::from_bytes(&data).unwrap();
        program.set_name(name).unwrap();
        program
    }

    /// Answers the search from `holds` until it is over, returning what it
    /// found and how many slots it read.
    fn run(mut search: Search, holds: &[(&str, Program)]) -> (Option<(Location, bool)>, usize) {
        loop {
            let location = search.next_slot().expect("still searching");
            let stored = holds
                .iter()
                .find(|(slot, _)| at(slot) == location)
                .map_or_else(|| sound("Other", 0), |(_, p)| p.clone());
            if let Some(found) = search.take(location, &stored) {
                return (found, search.asked);
            }
        }
    }

    #[test]
    fn the_remembered_slot_is_enough_by_its_names() {
        let search = Search::new(sound("Lead", 1), Some(at("U2:10")));
        let holds = [("U2:10", sound("Lead", 9)), ("U1:01", sound("Lead", 1))];
        assert_eq!(run(search, &holds), (Some((at("U2:10"), false)), 1));
    }

    #[test]
    fn elsewhere_an_identical_sound_ends_the_search() {
        let search = Search::new(sound("Lead", 1), Some(at("U2:10")));
        // Its bank is read before U1.
        let holds = [("U2:02", sound("Lead", 1)), ("U1:01", sound("Lead", 1))];
        assert_eq!(run(search, &holds), (Some((at("U2:02"), true)), 3));
    }

    #[test]
    fn a_changed_sound_is_the_closest_of_its_name() {
        let mut far = *sound("Lead", 7).as_bytes();
        far[1] = 3;
        let holds = [
            ("U1:05", Program::from_bytes(&far).unwrap()),
            ("F4:99", sound("Lead", 2)),
        ];
        let search = Search::new(sound("Lead", 1), None);
        assert_eq!(run(search, &holds), (Some((at("F4:99"), false)), 792));
    }

    #[test]
    fn a_sound_stored_nowhere_is_not_found() {
        let search = Search::new(sound("Lead", 1), None);
        assert_eq!(run(search, &[]), (None, 792));
    }
}
