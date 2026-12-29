//! The app's LFO on the page: its panel, and the matrix slot it takes. It is
//! drawn with dashes, to tell it from the synth's own LFOs.

use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, Pos2, RichText, Sense, Shape, Stroke, Ui, Vec2};
use p12_core::modulation::{self as paths, SLOTS};
use p12_core::param::{self, Layer, Parameter};

use super::{Controls, Sent, modulation};
use crate::lfo;
use crate::style;
use crate::themes::Palette;

/// Its place among the sources in the bar. The synth's are 0 and up.
pub const SOURCE: i16 = -1;
pub const NAME: &str = "App LFO";

/// The LFO as the page knows it.
#[derive(Default)]
pub struct State {
    pub settings: lfo::Settings,
    /// The slot it has, while running, and where in its cycle it is.
    pub slot: Option<lfo::Slot>,
    pub phase: f32,
    /// Something else was put in its slot: it is to stop, and leave that be.
    pub taken: bool,
}

impl State {
    /// What its slot's source and destination must go on being: each with its
    /// NRPN number and value. Anything else there means the slot is another's.
    pub fn expected(&self) -> Vec<(&'static Parameter, u16, i16)> {
        let Some(slot) = self.slot else {
            return Vec::new();
        };
        let Some([source, _, destination]) = lfo::Slot::parameters(slot.index) else {
            return Vec::new();
        };
        [
            (source, paths::source("DC")),
            (destination, slot.destination),
        ]
        .map(|(parameter, value)| (parameter, parameter.number_in(slot.layer), value))
        .to_vec()
    }

    /// Whether the matrix slot at `index` of `layer` is the LFO's.
    pub fn claims(&self, index: usize, layer: Layer) -> bool {
        self.slot
            .is_some_and(|slot| slot.index == index && slot.layer == layer)
    }
}

pub fn colour(p: &Palette) -> Color32 {
    p.text
}

/// The names of the matrix's destinations, by number.
fn destinations() -> &'static [&'static str] {
    lfo::Slot::parameters(0).map_or(&[], |[_, _, destination]| destination.values)
}

/// Puts the page's values for the slot back to what they were before.
fn release(controls: &mut Controls) -> bool {
    let Some(slot) = controls.lfo.slot.take() else {
        return false;
    };
    for (number, wire) in slot.before {
        if let Some((parameter, _)) = param::by_number(number)
            && let Some(value) = parameter.from_wire(wire)
        {
            controls.values.insert(number, value);
            controls.touched.insert(number, Instant::now());
        }
    }
    true
}

/// Takes a free slot for the destination set, on the layer shown.
fn claim(controls: &mut Controls) -> Option<lfo::Slot> {
    let destination = controls.lfo.settings.destination;
    if destination == 0 || controls.name.is_none() || controls.stale {
        return None;
    }
    let index = modulation::free_slot(controls)?;
    let parameters = lfo::Slot::parameters(index)?;
    let layer = controls.layer();
    let mut before = [(0, 0); 3];
    for (kept, parameter) in before.iter_mut().zip(parameters) {
        let number = parameter.number_in(layer);
        *kept = (number, parameter.to_wire(*controls.values.get(&number)?));
    }
    let taken = [paths::source("DC"), 0, destination];
    for (parameter, value) in parameters.iter().zip(taken) {
        let number = parameter.number_in(layer);
        controls.values.insert(number, value);
        controls.touched.insert(number, Instant::now());
    }
    Some(lfo::Slot {
        index,
        layer,
        destination,
        before,
    })
}

/// Starts it, or moves it to the destination now set. False if no slot is free.
pub fn start(controls: &mut Controls, sent: &mut Vec<Sent>) -> bool {
    let was_running = release(controls);
    controls.lfo.slot = claim(controls);
    match controls.lfo.slot {
        Some(slot) => sent.push(Sent::LfoStart(slot)),
        None if was_running => sent.push(Sent::LfoStop),
        None => {}
    }
    controls.lfo.slot.is_some()
}

pub fn stop(controls: &mut Controls, sent: &mut Vec<Sent>) {
    if release(controls) {
        sent.push(Sent::LfoStop);
    }
}

/// Dashes around the knobs on the page that it moves.
pub fn mark(ui: &Ui, controls: &Controls, p: &Palette) {
    let Some(slot) = controls.lfo.slot else {
        return;
    };
    if slot.layer != controls.layer() {
        return;
    }
    for jack in &controls.drawn.knobs {
        if paths::destinations(jack.parameter).contains(&slot.destination)
            && controls.drawn.shows(jack)
        {
            let points: Vec<Pos2> = (0..=40)
                .map(|i| {
                    let angle = i as f32 / 40.0 * std::f32::consts::TAU;
                    jack.centre + jack.radius * Vec2::angled(angle)
                })
                .collect();
            let stroke = Stroke::new(1.5, colour(p));
            ui.painter()
                .extend(Shape::dashed_line(&points, stroke, 5.0, 4.0));
        }
    }
}

/// A picture of its wave, with a dot where it is.
fn picture(ui: &mut Ui, controls: &Controls, p: &Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(180.0, 48.0), Sense::hover());
    ui.painter().rect_filled(rect, 4.0, p.bg);
    let inside = rect.shrink2(Vec2::new(6.0, 7.0));
    let shape = controls.lfo.settings.shape;
    // The random ones are drawn with values that show what they do.
    let ends = (-0.6, 0.7);
    let at = |phase: f32| {
        let level = shape.at(phase, ends);
        Pos2::new(
            inside.left() + phase * inside.width(),
            inside.center().y - level * inside.height() / 2.0,
        )
    };
    let points: Vec<Pos2> = (0..=90).map(|i| at((i as f32 / 90.0).min(0.999))).collect();
    let stroke = Stroke::new(1.5, colour(p));
    ui.painter()
        .extend(Shape::dashed_line(&points, stroke, 6.0, 3.0));
    if controls.lfo.slot.is_some() {
        ui.painter()
            .circle_filled(at(controls.lfo.phase), 4.0, p.accent);
        ui.ctx().request_repaint_after(Duration::from_millis(33));
    }
}

/// Its controls, under the panel's title.
pub fn contents(
    ui: &mut Ui,
    controls: &mut Controls,
    p: &Palette,
    ready: bool,
    sent: &mut Vec<Sent>,
) {
    let note = "Runs in this app, not in the synth, and is not saved with the sound.";
    ui.label(style::muted(note, p).size(style::SMALL));
    let running = controls.lfo.slot.is_some();
    let before = controls.lfo.settings;
    let mut settings = before;
    let free = modulation::used(controls).is_some_and(|used| used < SLOTS);
    ui.add_enabled_ui(ready, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
            let can = running || (settings.destination != 0 && free);
            let text = RichText::new(if running { "Stop" } else { "Start" });
            if ui
                .add_enabled(can, style::toggle(text, running, p))
                .clicked()
            {
                if running {
                    stop(controls, sent);
                } else {
                    start(controls, sent);
                }
            }
            ui.label("Destination");
            let names = destinations();
            let name = |i: i16| match usize::try_from(i) {
                Ok(0) | Err(_) => "Choose…",
                Ok(i) => names.get(i).copied().unwrap_or("Choose…"),
            };
            egui::ComboBox::from_id_salt("app lfo destination")
                .width(150.0)
                .selected_text(name(settings.destination))
                .show_ui(ui, |ui| {
                    for i in 1..names.len() as i16 {
                        ui.selectable_value(&mut settings.destination, i, name(i));
                    }
                });
            ui.label("Shape");
            egui::ComboBox::from_id_salt("app lfo shape")
                .width(110.0)
                .selected_text(settings.shape.name())
                .show_ui(ui, |ui| {
                    for shape in lfo::Shape::ALL {
                        ui.selectable_value(&mut settings.shape, shape, shape.name());
                    }
                });
            ui.label("Rate");
            let rate = egui::Slider::new(&mut settings.rate, lfo::RATES)
                .logarithmic(true)
                .trailing_fill(true)
                .max_decimals(2)
                .suffix(" Hz");
            ui.add(rate);
            ui.label("Depth");
            let depth = egui::Slider::new(&mut settings.depth, 0..=lfo::DEPTH);
            ui.add(depth.trailing_fill(true))
                .on_hover_text("How far it moves the destination to each side");
        });
    });
    // Starting and stopping above has already seen to the destination.
    controls.lfo.settings = settings;
    if settings.destination != before.destination && controls.lfo.slot.is_some() {
        start(controls, sent);
    }
    ui.horizontal(|ui| {
        picture(ui, controls, p);
        let (text, colour) = match controls.lfo.slot {
            Some(slot) => {
                let layer = match slot.layer {
                    Layer::A => "A",
                    Layer::B => "B",
                };
                let text = format!(
                    "Running, using mod slot {} on Layer {layer}. Save from the app: saving on \
                     the synth would store the slot as it is at that moment.",
                    slot.index + 1
                );
                (text, p.muted)
            }
            None if !free && ready => (format!("All {SLOTS} mod slots are in use."), p.danger),
            None => (
                format!(
                    "Choose a destination and press Start, or drag {NAME} from the bar onto a knob."
                ),
                p.muted,
            ),
        };
        let text = RichText::new(text).size(style::SMALL).color(colour);
        ui.add(egui::Label::new(text).wrap());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read() -> Controls {
        let mut controls = Controls {
            name: Some("Test".into()),
            ..Controls::default()
        };
        for parameter in param::parameters() {
            for layer in [Layer::A, Layer::B] {
                controls.values.insert(parameter.number_in(layer), 0);
            }
        }
        controls
    }

    #[test]
    fn takes_a_free_slot_hides_it_and_gives_it_back() {
        let mut controls = read();
        let values = controls.values.clone();
        controls.lfo.settings.destination = 36;
        let mut sent = Vec::new();
        assert!(start(&mut controls, &mut sent));
        let slot = controls.lfo.slot.unwrap();
        assert_eq!(sent, [Sent::LfoStart(slot)]);
        assert!(controls.lfo.claims(slot.index, Layer::A));
        // Counted as in use, but not as a modulation of a knob.
        assert_eq!(modulation::used(&controls), Some(1));
        assert!(modulation::assignments(&controls).is_empty());
        stop(&mut controls, &mut sent);
        assert_eq!(sent.last(), Some(&Sent::LfoStop));
        assert_eq!(controls.values, values);
    }

    #[test]
    fn notices_when_something_else_takes_its_slot() {
        let mut controls = read();
        controls.lfo.settings.destination = 36;
        assert!(start(&mut controls, &mut Vec::new()));
        let [(source, number, dc), _] = controls.lfo.expected()[..] else {
            panic!("a source and a destination");
        };
        let turned = |value| p12_core::nrpn::Change {
            channel: 1,
            number,
            value: source.to_wire(value),
        };
        // Its own, sent back, is no other.
        controls.received(turned(dc));
        assert!(!controls.lfo.taken);
        controls.received(turned(1));
        assert!(controls.lfo.taken);
    }

    #[test]
    fn needs_a_destination_and_a_free_slot() {
        let mut controls = read();
        let mut sent = Vec::new();
        assert!(!start(&mut controls, &mut sent));
        for index in 0..SLOTS {
            let [source, _, destination] = lfo::Slot::parameters(index).unwrap();
            controls.values.insert(source.number, 1);
            controls.values.insert(destination.number, 1);
        }
        controls.lfo.settings.destination = 36;
        assert!(!start(&mut controls, &mut sent));
        assert!(sent.is_empty());
    }
}
