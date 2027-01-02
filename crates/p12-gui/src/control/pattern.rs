//! The arpeggiator's pattern: a piano roll of its steps, with their velocities
//! and rests.

use std::time::Instant;

use eframe::egui::{
    self, Align2, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use p12_core::Program;
use p12_core::arp::{self, Pattern, Place, STEPS, Step};
use p12_core::param::{self, Layer};

use super::history::Edit;
use super::{Controls, HOLD, Sent, cell, panel};
use crate::plan;
use crate::style;
use crate::themes::Palette;

/// Notes in view when the pattern fits in them: two octaves and their top C.
const ROWS: u8 = 25;
/// Width of the note names beside the roll.
const KEYS: f32 = 40.0;
const ROLL: f32 = 300.0;
const VELOCITIES: f32 = 90.0;
const RESTS: f32 = 22.0;

#[derive(Default)]
pub struct State {
    /// Layer A's and B's, once read from the synth.
    patterns: [Option<Pattern>; 2],
    /// The lowest note in view and how many are, chosen when first shown.
    view: [Option<(u8, u8)>; 2],
    touched: Option<Instant>,
    /// The step the open menu is about.
    menu: usize,
}

impl State {
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    pub fn held(&self) -> bool {
        self.touched.is_some_and(|t| t.elapsed() < HOLD)
    }

    /// Layer A's and B's, as far as read.
    pub fn patterns(&self) -> &[Option<Pattern>; 2] {
        &self.patterns
    }

    pub fn load(&mut self, sound: &Program) {
        if !self.held() {
            self.patterns = [Layer::A, Layer::B].map(|layer| Some(sound.arp_pattern(layer)));
        }
    }

    /// Takes in a note or velocity changed on the synth. Returns whether it did:
    /// not right after a change made here.
    pub fn received(&mut self, place: Place, value: u16) -> bool {
        let takes = !self.held();
        if takes {
            set_step(&mut self.patterns, place, value);
        }
        takes
    }

    /// Chooses the notes in view anew, for another pattern.
    pub fn fit_again(&mut self, layer: Layer) {
        self.view[layer as usize] = None;
    }

    /// Takes a pattern edited on the page and queues what changed: the notes
    /// and velocities, or all of it if the number of steps did.
    pub fn set(&mut self, layer: Layer, new: Pattern, sent: &mut Vec<Sent>) {
        let Some(old) = &mut self.patterns[layer as usize] else {
            return;
        };
        if *old == new {
            return;
        }
        if old.steps.len() == new.steps.len() {
            for (step, (was, is)) in old.steps.iter().zip(&new.steps).enumerate() {
                let mut send = |velocity, value: u8| {
                    let place = Place {
                        layer,
                        step,
                        velocity,
                    };
                    sent.push(Sent::Parameter(place.number(), value.into()));
                };
                if was.note_byte() != is.note_byte() {
                    send(false, is.note_byte());
                }
                if was.velocity != is.velocity {
                    send(true, is.velocity);
                }
            }
        } else {
            sent.push(Sent::Pattern(layer, new.clone()));
        }
        *old = new;
        self.touched = Some(Instant::now());
    }
}

/// Changes a note or velocity as the synth says it.
pub fn set_step(patterns: &mut [Option<Pattern>; 2], place: Place, value: u16) {
    let step = patterns[place.layer as usize]
        .as_mut()
        .and_then(|pattern| pattern.steps.get_mut(place.step));
    let (Some(step), Ok(value)) = (step, u8::try_from(value)) else {
        return;
    };
    *step = if place.velocity {
        Step::from_bytes(step.note_byte(), value)
    } else {
        Step::from_bytes(value, step.velocity)
    };
}

/// A step like the last one, to add after it.
fn another(pattern: &Pattern) -> Step {
    let note = pattern.steps.last().map_or(60, |s| s.note);
    Step::new(note, arp::DEFAULT_VELOCITY)
}

/// The notes to have in view: the pattern's in the middle.
fn fit(pattern: &Pattern) -> (u8, u8) {
    let notes = pattern.steps.iter().map(|s| s.note);
    let low = notes.clone().min().unwrap_or(60);
    let high = notes.max().unwrap_or(60);
    let rows = (high - low).saturating_add(3).clamp(ROWS, 128);
    let spare = rows - 1 - (high - low).min(rows - 1);
    (low.saturating_sub(spare / 2).min(128 - rows), rows)
}

/// The step under `x`, among the columns of `rect` after the keys.
fn column(rect: Rect, x: f32) -> Option<usize> {
    let at = (x - rect.left() - KEYS) / ((rect.width() - KEYS) / STEPS as f32);
    (at >= 0.0 && at < STEPS as f32).then_some(at as usize)
}

/// The left and right of a step's column.
fn across(rect: Rect, step: usize) -> (f32, f32) {
    let width = (rect.width() - KEYS) / STEPS as f32;
    let left = rect.left() + KEYS + width * step as f32;
    (left, left + width)
}

/// Where the pointer is, while its main button is held on `response`.
fn pressed_at(ui: &Ui, response: &Response) -> Option<Pos2> {
    response
        .is_pointer_button_down_on()
        .then(|| response.interact_pointer_pos())
        .flatten()
        .filter(|_| ui.input(|i| i.pointer.primary_down()))
}

pub fn show(ui: &mut Ui, controls: &mut Controls, p: &Palette, sent: &mut Vec<Sent>) {
    panel(ui, p, |ui| {
        ui.horizontal_wrapped(|ui| {
            for name in ["arp.on", "arp.lock", "arp.mode", "arp.divide", "arp.bpm"] {
                if let Ok(parameter) = param::find(name) {
                    cell(ui, controls, parameter, p, sent);
                }
            }
        });
    });
    let layer = controls.layer();
    let state = &mut controls.pattern;
    let Some(mut pattern) = state.patterns[layer as usize].clone() else {
        ui.label(style::muted(
            "The pattern hasn't been read from the synth.",
            p,
        ));
        return;
    };
    let view = &mut state.view[layer as usize];
    let (mut lowest, rows) = *view.get_or_insert_with(|| fit(&pattern));
    let length = pattern.steps.len();

    panel(ui, p, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{length} of {STEPS} steps")).font(style::bold(14.0)))
                .on_hover_text(
                    "The synth plays this pattern when Lock is on. Drag in the roll to draw \
                     notes and across the bars to set velocities. Right-click a step to insert \
                     or delete one.",
                );
            if style::add_button(
                ui,
                length > 1,
                egui::Button::new("−"),
                "Remove the last step",
            )
            .clicked()
            {
                pattern.steps.pop();
            }
            if style::add_button(ui, length < STEPS, egui::Button::new("+"), "Add a step").clicked()
            {
                let step = another(&pattern);
                pattern.steps.push(step);
            }
            ui.add_space(16.0);
            if ui.button("Higher").clicked() {
                lowest = lowest.saturating_add(12).min(128 - rows);
            }
            if ui.button("Lower").clicked() {
                lowest = lowest.saturating_sub(12);
            }
        });
        *view = Some((lowest, rows));
        let width = ui.available_width();
        roll(ui, &mut pattern, p, (lowest, rows), width, &mut state.menu);
        velocities(ui, &mut pattern, p, width);
        rests(ui, &mut pattern, p, width);
    });
    let was = state.patterns[layer as usize].clone();
    state.set(layer, pattern.clone(), sent);
    if let Some(from) = was.filter(|was| *was != pattern) {
        let edit = Edit::Pattern {
            layer,
            from,
            to: pattern,
        };
        controls.history.record(edit);
    }
}

fn roll(
    ui: &mut Ui,
    pattern: &mut Pattern,
    p: &Palette,
    (lowest, rows): (u8, u8),
    width: f32,
    menu: &mut usize,
) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, ROLL), Sense::click_and_drag());
    let height = ROLL / f32::from(rows);
    let top_of = |note: u8| rect.bottom() - height * f32::from(note - lowest + 1);
    let note_at = |y: f32| {
        let up = ((rect.bottom() - y) / height).floor();
        lowest + up.clamp(0.0, f32::from(rows - 1)) as u8
    };

    if let Some(at) = pressed_at(ui, &response)
        && let Some(step) = column(rect, at.x).and_then(|i| pattern.steps.get_mut(i))
    {
        step.note = note_at(at.y);
        step.rest = false;
    }
    if response.secondary_clicked()
        && let Some(at) = response.interact_pointer_pos()
        && let Some(step) = column(rect, at.x)
    {
        *menu = step;
    }
    let step = *menu;
    response.context_menu(|ui| {
        let length = pattern.steps.len();
        let there = step < length;
        if ui
            .add_enabled(
                there && length < STEPS,
                egui::Button::new("Insert a step before"),
            )
            .clicked()
        {
            let copy = pattern.steps[step];
            pattern.steps.insert(step, copy);
            ui.close();
        }
        if ui
            // The synth keeps a step when told there are none.
            .add_enabled(there && length > 1, egui::Button::new("Delete this step"))
            .clicked()
        {
            pattern.steps.remove(step);
            ui.close();
        }
    });

    let painter = ui.painter_at(rect);
    for note in lowest..lowest + rows {
        let row = Rect::from_min_size(
            Pos2::new(rect.left() + KEYS, top_of(note)),
            Vec2::new(rect.width() - KEYS, height),
        );
        let black = matches!(note % 12, 1 | 3 | 6 | 8 | 10);
        painter.rect_filled(row, 0.0, if black { p.surface_2 } else { p.bg });
        if note % 12 == 0 {
            painter.hline(row.x_range(), row.bottom(), Stroke::new(1.0, p.border));
            painter.text(
                Pos2::new(rect.left() + KEYS - 6.0, row.center().y),
                Align2::RIGHT_CENTER,
                plan::note_name(note),
                style::mono(style::TINY),
                p.muted,
            );
        }
    }
    for i in 0..=STEPS {
        let x = across(rect, i).0;
        // A stronger line every beat of four.
        let colour = if i % 4 == 0 { p.muted } else { p.border };
        painter.vline(x, rect.y_range(), Stroke::new(1.0, colour));
    }
    for (i, step) in pattern.steps.iter().enumerate() {
        if step.note < lowest || step.note >= lowest + rows {
            continue;
        }
        let (left, right) = across(rect, i);
        let block = Rect::from_min_max(
            Pos2::new(left + 1.0, top_of(step.note)),
            Pos2::new(right - 1.0, top_of(step.note) + height.max(4.0)),
        );
        if step.rest {
            painter.rect_stroke(block, 2.0, Stroke::new(1.0, p.muted), StrokeKind::Inside);
        } else {
            painter.rect_filled(block, 2.0, p.accent);
        }
    }
    // Steps past the end are greyed.
    let end = across(rect, pattern.steps.len()).0;
    let past = Rect::from_min_max(Pos2::new(end, rect.top()), rect.max);
    painter.rect_filled(past, 0.0, p.surface.gamma_multiply(0.7));

    if let Some(at) = response.hover_pos()
        && let Some(i) = column(rect, at.x)
        && let Some(step) = pattern.steps.get(i)
    {
        let name = plan::note_name(step.note);
        let what = if step.rest { "rest" } else { &name };
        let text = format!(
            "Step {}: {what}, velocity {}. Pointer at {}.",
            i + 1,
            step.velocity,
            plan::note_name(note_at(at.y))
        );
        response.on_hover_text_at_pointer(text);
    }
}

fn velocities(ui: &mut Ui, pattern: &mut Pattern, p: &Palette, width: f32) {
    let (rect, response) =
        ui.allocate_exact_size(Vec2::new(width, VELOCITIES), Sense::click_and_drag());
    if let Some(at) = pressed_at(ui, &response)
        && let Some(step) = column(rect, at.x).and_then(|i| pattern.steps.get_mut(i))
    {
        let up = (rect.bottom() - at.y) / rect.height();
        step.velocity = (up * 127.0).round().clamp(1.0, 127.0) as u8;
    }
    let painter = ui.painter_at(rect);
    painter.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        "Vel.",
        style::mono(style::TINY),
        p.muted,
    );
    for (i, step) in pattern.steps.iter().enumerate() {
        let (left, right) = across(rect, i);
        let top = rect.bottom() - rect.height() * f32::from(step.velocity) / 127.0;
        let bar = Rect::from_min_max(
            Pos2::new(left + 2.0, top),
            Pos2::new(right - 2.0, rect.bottom()),
        );
        painter.rect_filled(bar, 1.0, if step.rest { p.border } else { p.accent });
    }
}

fn rests(ui: &mut Ui, pattern: &mut Pattern, p: &Palette, width: f32) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, RESTS), Sense::click());
    if response.clicked()
        && let Some(at) = response.interact_pointer_pos()
        && let Some(step) = column(rect, at.x).and_then(|i| pattern.steps.get_mut(i))
    {
        step.rest = !step.rest;
    }
    let painter = ui.painter_at(rect);
    painter.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        "Rest",
        style::mono(style::TINY),
        p.muted,
    );
    for (i, step) in pattern.steps.iter().enumerate() {
        let (left, right) = across(rect, i);
        let mark = Rect::from_min_max(
            Pos2::new(left + 2.0, rect.top() + 2.0),
            Pos2::new(right - 2.0, rect.bottom() - 2.0),
        );
        if step.rest {
            painter.rect_filled(mark, 3.0, p.accent);
        } else {
            painter.rect_stroke(mark, 3.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        }
    }
    response.on_hover_text("Click a step to make it a rest, or a note again.");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded(notes: &[u8]) -> State {
        let steps = notes.iter().map(|&n| Step::new(n, 100)).collect();
        State {
            patterns: [Some(Pattern { steps }), None],
            ..State::default()
        }
    }

    #[test]
    fn sends_what_changed() {
        let mut state = loaded(&[60, 64]);
        let mut new = state.patterns[0].clone().unwrap();
        new.steps[1].note = 67;
        new.steps[1].velocity = 30;
        let mut sent = Vec::new();
        state.set(Layer::A, new.clone(), &mut sent);
        assert_eq!(sent, [Sent::Parameter(302, 67), Sent::Parameter(334, 30)]);
        sent.clear();
        new.steps[0].rest = true;
        state.set(Layer::A, new.clone(), &mut sent);
        assert_eq!(sent, [Sent::Parameter(301, 188)]);
        // Another number of steps takes the whole pattern.
        sent.clear();
        new.steps.push(another(&new));
        state.set(Layer::A, new.clone(), &mut sent);
        assert_eq!(sent, [Sent::Pattern(Layer::A, new)]);
    }

    #[test]
    fn keeps_the_pattern_in_view() {
        assert_eq!(fit(&Pattern::default()), (48, ROWS));
        for notes in [&[60, 60][..], &[0, 2], &[127, 120], &[24, 100]] {
            let pattern = loaded(notes).patterns[0].clone().unwrap();
            let (lowest, rows) = fit(&pattern);
            assert!(rows >= ROWS && u16::from(lowest) + u16::from(rows) <= 128);
            for &note in notes {
                assert!((lowest..lowest + rows).contains(&note), "{notes:?}");
            }
        }
    }
}
