//! What was changed on the page, to be taken back or done again. A step is
//! what one gesture changed: all of a drag, or everything a deleted cable
//! held.

use p12_core::param::Layer;
use p12_core::{arp, global};

use super::sources::CableKey;

/// The most steps kept.
const KEPT: usize = 200;

/// One thing changed, from what to what.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// A parameter's value by NRPN number, as shown and as sent.
    Value {
        number: u16,
        from: (i16, u16),
        to: (i16, u16),
    },
    /// The arpeggiator's pattern on a layer.
    Pattern {
        layer: Layer,
        from: arp::Pattern,
        to: arp::Pattern,
    },
    /// The amount a disabled modulation gets back, by the amount's NRPN number.
    Disabled {
        number: u16,
        from: Option<i16>,
        to: Option<i16>,
    },
    /// Layer B's name.
    NameB { from: String, to: String },
    /// Cables were deleted, which changed the other things in the step.
    Cables(Deleted),
}

/// The cables deleted together, to be selected when they are back.
#[derive(Clone, Debug, PartialEq)]
pub struct Deleted {
    pub layer: Layer,
    pub cables: Vec<CableKey>,
    /// The modulations they stood for, by their places in `modulation::paths`.
    pub paths: Vec<usize>,
}

impl Edit {
    /// Takes in a later edit of the same thing. False if it is of another.
    fn absorb(&mut self, later: &Self) -> bool {
        match (self, later) {
            (
                Self::Value { number, to, .. },
                Self::Value {
                    number: other,
                    to: new,
                    ..
                },
            ) if number == other => *to = *new,
            (
                Self::Pattern { layer, to, .. },
                Self::Pattern {
                    layer: other,
                    to: new,
                    ..
                },
            ) if layer == other => *to = new.clone(),
            (
                Self::Disabled { number, to, .. },
                Self::Disabled {
                    number: other,
                    to: new,
                    ..
                },
            ) if number == other => *to = *new,
            (Self::NameB { to, .. }, Self::NameB { to: new, .. }) => *to = new.clone(),
            _ => return false,
        }
        true
    }

    /// Whether it ended up as it began.
    fn undone(&self) -> bool {
        match self {
            Self::Value { from, to, .. } => from == to,
            Self::Pattern { from, to, .. } => from == to,
            Self::Disabled { from, to, .. } => from == to,
            Self::NameB { from, to } => from == to,
            Self::Cables(_) => false,
        }
    }

    /// Of a Global setting, which outlasts the sound.
    fn global(&self) -> bool {
        matches!(self, Self::Value { number, .. } if *number >= global::NRPN)
    }
}

#[derive(Default)]
pub struct History {
    done: Vec<Vec<Edit>>,
    undone: Vec<Vec<Edit>>,
    /// What is still being changed, as during a drag.
    open: Vec<Edit>,
}

impl History {
    /// Adds to the step being made. What was taken back can't be done again
    /// after this.
    pub fn record(&mut self, edit: Edit) {
        self.undone.clear();
        if !self.open.iter_mut().any(|open| open.absorb(&edit)) {
            self.open.push(edit);
        }
    }

    /// Ends the step being made.
    pub fn close(&mut self) {
        let mut step = std::mem::take(&mut self.open);
        step.retain(|edit| !edit.undone());
        if step.is_empty() {
            return;
        }
        if self.done.len() == KEPT {
            self.done.remove(0);
        }
        self.done.push(step);
    }

    /// The last step, to be taken back.
    pub fn undo(&mut self) -> Option<Vec<Edit>> {
        self.close();
        let step = self.done.pop()?;
        self.undone.push(step.clone());
        Some(step)
    }

    /// The step last taken back, to be done again.
    pub fn redo(&mut self) -> Option<Vec<Edit>> {
        let step = self.undone.pop()?;
        self.done.push(step.clone());
        Some(step)
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty() || !self.open.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    /// Drops what belongs to a sound that is no longer the one edited.
    pub fn forget_sound(&mut self) {
        self.open.retain(Edit::global);
        for steps in [&mut self.done, &mut self.undone] {
            for step in steps.iter_mut() {
                step.retain(Edit::global);
            }
            steps.retain(|step| !step.is_empty());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(number: u16, from: i16, to: i16) -> Edit {
        Edit::Value {
            number,
            from: (from, from as u16),
            to: (to, to as u16),
        }
    }

    #[test]
    fn a_drag_is_one_step() {
        let mut history = History::default();
        history.record(value(1, 10, 11));
        history.record(value(1, 11, 12));
        history.close();
        assert_eq!(history.undo(), Some(vec![value(1, 10, 12)]));
        assert_eq!(history.undo(), None);
        assert_eq!(history.redo(), Some(vec![value(1, 10, 12)]));
    }

    #[test]
    fn dragging_back_leaves_no_step_and_a_change_ends_redo() {
        let mut history = History::default();
        history.record(value(1, 10, 11));
        history.record(value(1, 11, 10));
        history.close();
        assert!(!history.can_undo());
        history.record(value(1, 10, 20));
        history.undo();
        assert!(history.can_redo());
        history.record(value(2, 0, 1));
        assert!(!history.can_redo());
    }

    #[test]
    fn a_new_sound_leaves_the_global_settings() {
        let mut history = History::default();
        history.record(value(1, 0, 1));
        history.record(value(global::NRPN, 0, 1));
        history.close();
        history.forget_sound();
        assert_eq!(history.undo(), Some(vec![value(global::NRPN, 0, 1)]));
    }
}
