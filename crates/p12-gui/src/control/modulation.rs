//! Modulating a knob where it is: what modulates it, taking a matrix slot for
//! another source, and the menu that does so.

use eframe::egui::{self, RichText, Stroke, Ui};
use p12_core::modulation::{self, End, Path, SLOTS};
use p12_core::param::Parameter;

use super::{Controls, Sent, change, set_disabled, value_of};
use crate::style;
use crate::themes::Palette;

/// Something modulating a knob.
pub struct Modulation {
    /// Its place in `modulation::paths`.
    pub path: usize,
    pub source: i16,
    pub destination: i16,
    pub amount: Option<i16>,
    /// The amount it gets back, if disabled.
    pub off: Option<i16>,
}

fn end(controls: &Controls, end: End) -> Option<i16> {
    match end {
        End::Fixed(value) => Some(value),
        End::Chosen(parameter) => value_of(controls, parameter),
    }
}

/// The key under which the modulation a knob's ring sets is remembered.
fn key(controls: &Controls, parameter: &Parameter) -> u16 {
    parameter.number_in(controls.layer())
}

/// What modulates a parameter on the layer shown, matrix slots first.
pub fn on(controls: &Controls, parameter: &Parameter) -> Vec<Modulation> {
    let destinations = modulation::destinations(parameter);
    if destinations.is_empty() {
        return Vec::new();
    }
    let chosen = controls.chosen.get(&key(controls, parameter));
    let found = |(index, path): (usize, &Path)| {
        // A knob doesn't modulate itself.
        if path.amount.number == parameter.number {
            return None;
        }
        let source = end(controls, path.source).filter(|&s| s != 0)?;
        let destination = end(controls, path.destination).filter(|d| destinations.contains(d))?;
        let amount = value_of(controls, path.amount);
        // The LFOs' and envelopes' own paths do nothing at no amount.
        let off = disabled(controls, index);
        if index >= SLOTS && amount.unwrap_or(0) == 0 && off.is_none() && chosen != Some(&index) {
            return None;
        }
        Some(Modulation {
            path: index,
            source,
            destination,
            amount,
            off,
        })
    };
    modulation::paths()
        .iter()
        .enumerate()
        .filter_map(found)
        .collect()
}

/// Which of `list` the ring sets: one from the source clicked in the bar, or
/// else the one chosen for the knob, or else the first.
pub fn active(controls: &Controls, parameter: &Parameter, list: &[Modulation]) -> Option<usize> {
    let chosen = controls.chosen.get(&key(controls, parameter));
    let picked = |m: &Modulation| chosen == Some(&m.path);
    let focused = |m: &Modulation| controls.focus == Some(m.source);
    list.iter()
        .position(|m| focused(m) && picked(m))
        .or_else(|| list.iter().position(focused))
        .or_else(|| list.iter().position(picked))
        .or((!list.is_empty()).then_some(0))
}

/// Something modulated, whether or not its knob is on the page.
pub struct Assignment {
    /// Its place in `modulation::paths`.
    pub path: usize,
    pub source: i16,
    pub destination: i16,
}

impl Assignment {
    /// Whether it modulates a parameter, by itself or with others. None
    /// modulates its own amount.
    pub fn reaches(&self, parameter: &Parameter) -> bool {
        parameter.number != modulation::paths()[self.path].amount.number
            && modulation::destinations(parameter).contains(&self.destination)
    }
}

/// Everything modulated on the layer shown that some knob shows.
pub fn assignments(controls: &Controls) -> Vec<Assignment> {
    let found = |(index, path): (usize, &Path)| {
        let source = end(controls, path.source).filter(|&s| s != 0)?;
        let destination = end(controls, path.destination).filter(|&d| d != 0)?;
        let amount = value_of(controls, path.amount).unwrap_or(0);
        if index >= SLOTS && amount == 0 && disabled(controls, index).is_none() {
            return None;
        }
        let assignment = Assignment {
            path: index,
            source,
            destination,
        };
        let shown = p12_core::param::parameters()
            .iter()
            .any(|p| assignment.reaches(p));
        shown.then_some(assignment)
    };
    modulation::paths()
        .iter()
        .enumerate()
        .filter_map(found)
        .collect()
}

/// The amount a disabled modulation gets back.
pub fn disabled(controls: &Controls, index: usize) -> Option<i16> {
    let amount = modulation::paths()[index].amount;
    let number = amount.number_in(controls.layer());
    let was = controls.disabled.get(&number).copied()?;
    (value_of(controls, amount) == Some(0)).then_some(was)
}

/// Disables a modulation, or enables one that is: its amount is taken to none,
/// and given back.
pub fn toggle(controls: &mut Controls, index: usize, sent: &mut Vec<Sent>) {
    let amount = modulation::paths()[index].amount;
    if let Some(was) = disabled(controls, index) {
        change(controls, amount, Some(was), sent);
    } else if let Some(was) = value_of(controls, amount).filter(|&a| a != 0) {
        change(controls, amount, Some(0), sent);
        set_disabled(controls, amount.number_in(controls.layer()), Some(was));
    }
}

/// Whether a modulation's amount is other than none.
fn works(controls: &Controls, index: usize) -> bool {
    value_of(controls, modulation::paths()[index].amount).is_some_and(|a| a != 0)
}

/// Whether a modulation does nothing now: it is disabled, or its amount is none
/// and nothing else moves that.
pub fn idle(controls: &Controls, index: usize) -> bool {
    let amount = modulation::paths()[index].amount;
    if disabled(controls, index).is_some() {
        return true;
    }
    if value_of(controls, amount) != Some(0) {
        return false;
    }
    let destinations = modulation::destinations(amount);
    let moves = |(other, path): (usize, &Path)| {
        works(controls, other)
            && end(controls, path.source).is_some_and(|s| s != 0)
            && end(controls, path.destination).is_some_and(|d| destinations.contains(&d))
    };
    !modulation::paths().iter().enumerate().any(moves)
}

/// Those of `paths` that `toggle_all` is to toggle, and whether that enables
/// them: the ones with an amount, or with none of those, the disabled ones.
fn to_toggle(controls: &Controls, paths: &[usize]) -> (Vec<usize>, bool) {
    let on = |index: &usize| works(controls, *index);
    let working: Vec<usize> = paths.iter().copied().filter(on).collect();
    if !working.is_empty() {
        return (working, false);
    }
    let off = |index: &usize| disabled(controls, *index).is_some();
    (paths.iter().copied().filter(off).collect(), true)
}

/// Whether `toggle_all` would enable these modulations rather than disable
/// them. None if it would do nothing, as with no amount to take or give back.
pub fn would_enable(controls: &Controls, paths: &[usize]) -> Option<bool> {
    let (toggled, enables) = to_toggle(controls, paths);
    (!toggled.is_empty()).then_some(enables)
}

/// Disables several modulations, or enables them if none of them is working.
/// Each is to be in `paths` once.
pub fn toggle_all(controls: &mut Controls, paths: &[usize], sent: &mut Vec<Sent>) {
    for index in to_toggle(controls, paths).0 {
        toggle(controls, index, sent);
    }
}

/// How many matrix slots are taken on the layer shown: those `free_slot` would
/// not take, including any with a source or destination the app doesn't know.
/// None until the sound has been read.
pub fn used(controls: &Controls) -> Option<usize> {
    let slots: Vec<_> = modulation::paths()[..SLOTS]
        .iter()
        .map(|path| (end(controls, path.source), end(controls, path.destination)))
        .collect();
    if slots.iter().all(|&(s, d)| s.is_none() && d.is_none()) {
        return None;
    }
    let free = |ends: &&(Option<i16>, Option<i16>)| matches!(**ends, (Some(s), Some(d)) if s == 0 || d == 0);
    Some(SLOTS - slots.iter().filter(free).count())
}

/// A matrix slot nothing uses, or else one that leads nowhere.
fn free_slot(controls: &Controls) -> Option<usize> {
    let ends = |path: &Path| {
        let source = end(controls, path.source)?;
        Some((source, end(controls, path.destination)?))
    };
    let slot = |free: fn(i16, i16) -> bool| {
        modulation::paths()[..SLOTS]
            .iter()
            .position(|path| ends(path).is_some_and(|(s, d)| free(s, d)))
    };
    slot(|s, d| s == 0 && d == 0)
        .or_else(|| slot(|_, d| d == 0))
        .or_else(|| slot(|s, _| s == 0))
}

/// Has `source` modulate the knob through `destination`: the path that already
/// does, or else a free matrix slot at no amount. False if there is none.
pub fn add(
    controls: &mut Controls,
    parameter: &Parameter,
    (source, destination): (i16, i16),
    sent: &mut Vec<Sent>,
) -> bool {
    let existing = on(controls, parameter)
        .into_iter()
        .find(|m| m.source == source && m.destination == destination)
        .map(|m| m.path);
    let index = match existing {
        Some(index) => index,
        None => {
            let Some(index) = free_slot(controls) else {
                return false;
            };
            let path = modulation::paths()[index];
            let (End::Chosen(from), End::Chosen(to)) = (path.source, path.destination) else {
                return false;
            };
            // The amount first, so that nothing jumps.
            change(controls, path.amount, Some(0), sent);
            change(controls, from, Some(source), sent);
            change(controls, to, Some(destination), sent);
            index
        }
    };
    controls.chosen.insert(key(controls, parameter), index);
    if controls.focus.is_some() {
        controls.focus = Some(source);
    }
    true
}

/// Ends a modulation: a matrix slot is emptied, an LFO's or envelope's
/// destination is set to off, and a fixed one's amount to none.
pub fn remove(controls: &mut Controls, index: usize, sent: &mut Vec<Sent>) {
    let path = modulation::paths()[index];
    if let End::Chosen(source) = path.source {
        change(controls, source, Some(0), sent);
    }
    match path.destination {
        End::Chosen(destination) => change(controls, destination, Some(0), sent),
        End::Fixed(_) => change(controls, path.amount, Some(0), sent),
    }
    if index < SLOTS {
        change(controls, path.amount, Some(0), sent);
    }
    // A fixed one's amount was already at none if it was disabled.
    set_disabled(controls, path.amount.number_in(controls.layer()), None);
    controls.chosen.retain(|_, &mut chosen| chosen != index);
}

fn source_name(source: i16) -> String {
    param_name("mod1.source", source)
}

fn destination_name(destination: i16) -> String {
    param_name("mod1.destination", destination)
}

fn param_name(parameter: &str, value: i16) -> String {
    p12_core::param::find(parameter).map_or_else(|_| value.to_string(), |p| p.describe(value))
}

/// A source's name short enough to stand under a knob.
pub fn short_name(source: i16) -> String {
    let name = source_name(source);
    match name.as_str() {
        "Lowpass Env" => "LP env".into(),
        "VCA Env" => "VCA env".into(),
        "Mod Wheel" => "Wheel".into(),
        "Slider 1 Position" => "Slider 1".into(),
        "Slider 2 Position" => "Slider 2".into(),
        "Slider 1 Pressure" => "Press 1".into(),
        "Slider 2 Pressure" => "Press 2".into(),
        "Aftertouch" => "AT".into(),
        "Foot Pedal" => "Pedal".into(),
        "Expression" => "Expr".into(),
        "Note Number" => "Note".into(),
        _ => name,
    }
}

/// An amount with its sign, "–" if it hasn't been read.
pub fn signed(amount: Option<i16>) -> String {
    match amount {
        Some(amount) if amount > 0 => format!("+{amount}"),
        Some(amount) => amount.to_string(),
        None => "–".into(),
    }
}

/// Where a modulation is, and what it goes through if not the knob's own
/// destination: "(slot 3)".
fn whereabouts(modulation: &Modulation, parameter: &Parameter) -> String {
    let place = if modulation.path < SLOTS {
        format!("slot {}", modulation.path + 1)
    } else {
        "its own".into()
    };
    // Said when it moves more than this knob.
    let own = modulation::destinations(parameter).first() == Some(&modulation.destination);
    let through = if own {
        String::new()
    } else {
        format!(", {}", destination_name(modulation.destination))
    };
    format!("({place}{through})")
}

/// How a modulation is described: "LFO 1  +40  (slot 3)".
pub fn line(modulation: &Modulation, parameter: &Parameter) -> String {
    let amount = match modulation.off {
        Some(was) => format!("off, {} when enabled", signed(Some(was))),
        None => signed(modulation.amount),
    };
    format!(
        "{}  {amount}  {}",
        source_name(modulation.source),
        whereabouts(modulation, parameter)
    )
}

/// The menu of a knob that can be modulated.
pub fn menu(
    ui: &mut Ui,
    controls: &mut Controls,
    parameter: &Parameter,
    title: &str,
    p: &Palette,
    sent: &mut Vec<Sent>,
) {
    ui.label(RichText::new(format!("Modulate {title}")).font(style::bold(style::BODY)));
    let list = on(controls, parameter);
    let now = active(controls, parameter, &list);
    for (i, modulation) in list.iter().enumerate() {
        ui.horizontal(|ui| {
            let text = format!(
                "{}  {}",
                source_name(modulation.source),
                whereabouts(modulation, parameter)
            );
            let tip = "The ring around the knob sets this one's amount";
            if ui
                .selectable_label(now == Some(i), text)
                .on_hover_text(tip)
                .clicked()
            {
                let key = key(controls, parameter);
                controls.chosen.insert(key, modulation.path);
                controls.focus = None;
                ui.close();
            }
            let amount = modulation::paths()[modulation.path].amount;
            let mut value = modulation.amount.unwrap_or(0);
            let field = egui::DragValue::new(&mut value)
                .range(amount.min..=amount.max)
                .speed(0.5)
                // Not each digit on the way to the number.
                .update_while_editing(false)
                .custom_formatter(|v, _| signed(Some(v as i16)));
            let tip = "Click to type the amount, or drag";
            let typed = ui.scope(|ui| {
                // Menus have frameless buttons; this one has to look like a field.
                let inactive = &mut ui.visuals_mut().widgets.inactive;
                inactive.weak_bg_fill = p.surface_2;
                inactive.bg_stroke = Stroke::new(1.0, p.border);
                ui.add(field).on_hover_text(tip)
            });
            if typed.inner.changed() {
                let key = key(controls, parameter);
                controls.chosen.insert(key, modulation.path);
                change(controls, amount, Some(value), sent);
            }
            let (text, tip) = match modulation.off {
                Some(_) => ("Enable", "Give it its amount back"),
                None => ("Disable", "Take its amount to none for now"),
            };
            let can = modulation.off.is_some() || value != 0;
            let button = ui.add_enabled(can, egui::Button::new(text).small());
            if button.on_hover_text(tip).clicked() {
                toggle(controls, modulation.path, sent);
            }
            if ui.small_button("Remove").clicked() {
                remove(controls, modulation.path, sent);
            }
        });
    }
    ui.separator();

    let destinations = modulation::destinations(parameter);
    let through = ui.scope_id().with(("through", parameter.number));
    let mut destination = ui
        .data(|d| d.get_temp::<i16>(through))
        .filter(|d| destinations.contains(d))
        .or_else(|| destinations.first().copied())
        .unwrap_or(0);
    if destinations.len() > 1 {
        ui.horizontal_wrapped(|ui| {
            ui.label(style::muted("Through", p));
            for &d in &destinations {
                ui.radio_value(&mut destination, d, destination_name(d));
            }
        });
        ui.data_mut(|data| data.insert_temp(through, destination));
    }

    // A source already there can still be picked with every slot in use.
    let full = free_slot(controls).is_none();
    if full {
        ui.label(RichText::new(format!("All {SLOTS} matrix slots are in use.")).color(p.danger));
    }
    let sources = modulation::source("Audio Out");
    let rows = sources.div_euclid(3) + i16::from(sources % 3 != 0);
    egui::Grid::new("sources")
        .num_columns(3)
        .spacing([12.0, 2.0])
        .show(ui, |ui| {
            for row in 0..rows {
                for column in 0..3 {
                    let source = 1 + column * rows + row;
                    if source > sources {
                        continue;
                    }
                    let there = list
                        .iter()
                        .any(|m| m.source == source && m.destination == destination);
                    let button = egui::Button::new(source_name(source)).frame(false);
                    if ui.add_enabled(there || !full, button).clicked() {
                        add(controls, parameter, (source, destination), sent);
                        ui.close();
                    }
                }
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use p12_core::Program;
    use p12_core::param::{self, Parameter};

    use super::*;

    fn find(name: &str) -> &'static Parameter {
        param::find(name).unwrap()
    }

    /// A sound with nothing modulated.
    fn controls() -> Controls {
        let mut sound = Program::from_bytes(&[0; 1024]).unwrap();
        for path in modulation::paths() {
            sound.set_value(path.amount.number, 0);
        }
        let mut controls = Controls::default();
        controls.load(&sound);
        controls
    }

    #[test]
    fn takes_free_slots_and_frees_them() {
        let knob = find("osc1.shape-mod");
        let mut controls = controls();
        let lfo = modulation::source("LFO 1");
        let wheel = modulation::source("Mod Wheel");
        let own = modulation::destination("Osc 1 Shape Mod");
        let all = modulation::destination("Osc All Shape Mod");

        let mut sent = Vec::new();
        assert!(add(&mut controls, knob, (lfo, own), &mut sent));
        // Source and destination; the amount was none already.
        let slot = find("mod1.source").number;
        assert_eq!(
            sent,
            [
                Sent::Parameter(slot, lfo as u16),
                Sent::Parameter(slot + 2, own as u16)
            ]
        );
        assert!(add(&mut controls, knob, (wheel, all), &mut sent));
        let list = on(&controls, knob);
        assert_eq!(list.len(), 2);
        assert_eq!(active(&controls, knob, &list), Some(1));
        // The one for all the oscillators shows on another, not this one.
        assert_eq!(on(&controls, find("osc2.shape-mod")).len(), 1);

        // A source already there is chosen, not given another slot.
        sent.clear();
        assert!(add(&mut controls, knob, (lfo, own), &mut sent));
        assert!(sent.is_empty());
        assert_eq!(on(&controls, knob).len(), 2);

        remove(&mut controls, 0, &mut sent);
        assert_eq!(on(&controls, knob).len(), 1);
        assert_eq!(value_of(&controls, find("mod1.destination")), Some(0));
    }

    #[test]
    fn counts_the_matrix_slots_in_use() {
        let knob = find("osc1.shape-mod");
        let mut controls = controls();
        let own = modulation::destination("Osc 1 Shape Mod");
        let mut sent = Vec::new();
        assert_eq!(used(&Controls::default()), None);
        assert_eq!(used(&controls), Some(0));
        for source in 1..=SLOTS as i16 {
            assert!(add(&mut controls, knob, (source, own), &mut sent));
        }
        assert_eq!(used(&controls), Some(SLOTS));
        assert!(!add(
            &mut controls,
            knob,
            (SLOTS as i16 + 1, own),
            &mut sent
        ));
        remove(&mut controls, 0, &mut sent);
        assert_eq!(used(&controls), Some(SLOTS - 1));
        // One with a value the app doesn't know isn't free.
        controls.values.remove(&find("mod1.source").number);
        assert_eq!(used(&controls), Some(SLOTS));
    }

    #[test]
    fn shows_an_lfos_own_destination() {
        let knob = find("lpf.frequency");
        let mut controls = controls();
        let mut sent = Vec::new();
        let own = find("lfo2.destination");
        change(
            &mut controls,
            own,
            Some(modulation::destination("LPF Cutoff")),
            &mut sent,
        );
        assert!(on(&controls, knob).is_empty());
        change(&mut controls, find("lfo2.amount"), Some(30), &mut sent);
        let list = on(&controls, knob);
        assert_eq!(list.len(), 1);
        assert_eq!(line(&list[0], knob), "LFO 2  +30  (its own)");

        remove(&mut controls, list[0].path, &mut sent);
        assert_eq!(value_of(&controls, own), Some(0));
        assert_eq!(value_of(&controls, find("lfo2.amount")), Some(30));
    }

    #[test]
    fn says_when_every_slot_is_in_use() {
        let knob = find("lpf.frequency");
        let mut controls = controls();
        let mut sent = Vec::new();
        for slot in 1..=SLOTS {
            for part in ["source", "destination"] {
                let parameter = find(&format!("mod{slot}.{part}"));
                change(&mut controls, parameter, Some(1), &mut sent);
            }
        }
        sent.clear();
        let own = modulation::destination("LPF Cutoff");
        assert!(!add(&mut controls, knob, (1, own), &mut sent));
        assert!(sent.is_empty());
    }
}
