//! Copying a part of the sound, a panel, a whole tab or a layer, into another one of its
//! kind: on the same layer, the other one, or in another sound.

use eframe::egui::{self, Response, Ui};
use p12_core::arp::Pattern;
use p12_core::param::{self, Layer, Parameter};

use super::history::Edit;
use super::{Controls, Section, Sent, change, in_panel, set_disabled, value_of};
use crate::style;

/// A part of the sound that can be copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// Everything on a tab.
    Tab(Section),
    /// One of a tab's panels, by its place in `Section::panels`.
    Panel(Section, usize),
    /// Everything on a layer. What both share, as how they are split, isn't on it.
    Layer(Layer),
}

/// What a part can be pasted into: another of the same kind.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// One of a tab's four panels alike, such as the LFOs.
    OneOfFour(Section),
    Layer,
    Only(Part),
}

impl Part {
    fn kind(self) -> Kind {
        match self {
            Self::Panel(section, at) if section.has_four() && at < 4 => Kind::OneOfFour(section),
            Self::Layer(_) => Kind::Layer,
            _ => Kind::Only(self),
        }
    }

    fn title(self) -> String {
        match self {
            Self::Tab(section) => section.title().into(),
            Self::Panel(section, at) => {
                let panel = section.panels().into_iter().nth(at);
                panel.map(|(title, _)| title).unwrap_or_default()
            }
            Self::Layer(Layer::A) => "Layer A".into(),
            Self::Layer(Layer::B) => "Layer B".into(),
        }
    }

    /// Its parameters, each with what it is called in any part of this kind.
    fn parameters(self) -> Vec<(&'static str, &'static Parameter)> {
        let (section, only) = match self {
            Self::Layer(_) => {
                let own = param::parameters().iter().filter(|p| !p.shared);
                return own.map(|p| (p.name.as_str(), p)).collect();
            }
            Self::Tab(section) => (section, None),
            Self::Panel(section, at) => (section, Some(at)),
        };
        let alike = matches!(self.kind(), Kind::OneOfFour(_));
        let panels = section.panels().into_iter().enumerate();
        panels
            .filter(|(at, _)| only.is_none_or(|only| only == *at))
            .flat_map(|(_, (_, prefixes))| in_panel(&prefixes).collect::<Vec<_>>())
            .map(|p| {
                let whole = p.name.as_str();
                let own = whole.split_once('.').map_or(whole, |(_, own)| own);
                (if alike { own } else { whole }, p)
            })
            .collect()
    }
}

/// A part that has been copied.
pub struct Copied {
    /// What and from which sound, as in "LFO 1 of Bright Brass".
    from: String,
    kind: Kind,
    values: Vec<CopiedValue>,
    /// Of a layer, and the tab with the arpeggiator's pattern.
    pattern: Option<Pattern>,
    /// Of a layer.
    name: Option<String>,
}

struct CopiedValue {
    name: &'static str,
    value: i16,
    /// What a disabled modulation's amount, of none, was before.
    disabled: Option<i16>,
}

impl Controls {
    /// Copies a part of the layer shown, or the layer that is the part, as it is
    /// heard.
    pub fn copy_part(&mut self, part: Part) {
        let before = self.layer;
        if let Part::Layer(layer) = part {
            self.layer = Some(layer);
        }
        let values = part.parameters().into_iter().filter_map(|(name, p)| {
            let number = p.number_in(self.layer());
            let value = value_of(self, p)?;
            let disabled = self.disabled.get(&number).copied();
            Some(CopiedValue {
                name,
                value,
                disabled: disabled.filter(|_| value == 0),
            })
        });
        let values = values.collect();
        let pattern = self.pattern.patterns()[self.layer() as usize].clone();
        let name = self.name.as_deref().unwrap_or_default();
        let name = match self.layer() {
            Layer::B if !self.name_b.trim().is_empty() => self.name_b.as_str(),
            _ => name,
        };
        let layer = matches!(part, Part::Layer(_));
        let own_name = layer.then(|| name.to_string());
        self.layer = before;
        let from = format!("{} of {}", part.title(), name.trim());
        self.said = Some(format!("Copied {from}."));
        self.copied = Some(Copied {
            from,
            kind: part.kind(),
            values,
            pattern: pattern.filter(|_| layer || part == Part::Tab(Section::Pattern)),
            name: own_name,
        });
    }

    fn fits(&self, part: Part) -> bool {
        self.copied.as_ref().is_some_and(|c| c.kind == part.kind())
    }

    /// Puts what was copied into `part` of the layer shown, or into the layer
    /// that is the part, which is then shown. It is one step to undo. What it hasn't, or not in that range, stays as it is: the
    /// amplifier's envelope has no destination, for one.
    pub fn paste_part(&mut self, part: Part, sent: &mut Vec<Sent>) {
        if !self.fits(part) || self.stale || self.comparing() {
            return;
        }
        let Some(copied) = self.copied.take() else {
            return;
        };
        // Apart from a drag or the like just before.
        self.history.close();
        if let Part::Layer(layer) = part {
            self.layer = Some(layer);
            self.typing = None;
        }
        let layer = self.layer();
        let mut disabled = Vec::new();
        for (name, parameter) in part.parameters() {
            let Some(new) = copied.values.iter().find(|value| value.name == name) else {
                continue;
            };
            if (parameter.min..=parameter.max).contains(&new.value) {
                change(self, parameter, Some(new.value), sent);
                disabled.extend(new.disabled.map(|was| (parameter.number_in(layer), was)));
            }
        }
        // Last, as another source or destination enables a modulation.
        for (amount, was) in disabled {
            set_disabled(self, amount, Some(was));
        }
        let was = self.pattern.patterns()[layer as usize].clone();
        if let (Some(from), Some(to)) = (was, &copied.pattern)
            && from != *to
        {
            self.pattern.set(layer, to.clone(), sent);
            self.pattern.fit_again(layer);
            self.history.record(Edit::Pattern {
                layer,
                from,
                to: to.clone(),
            });
        }
        // The name of Layer A is the sound's, which is chosen when saving it.
        if let Some(name) = copied.name.as_ref().filter(|_| layer == Layer::B)
            && *name != self.name_b
        {
            self.history.record(Edit::NameB {
                from: self.name_b.clone(),
                to: name.clone(),
            });
            self.name_layer_b(name, sent);
        }
        self.history.close();
        self.said = Some(format!("Pasted {} into {}.", copied.from, part.title()));
        self.copied = Some(copied);
    }

    /// What was copied or pasted since this was last asked, to be told.
    pub fn take_said(&mut self) -> Option<String> {
        self.said.take()
    }
}

/// The menu of a part's title or tab.
pub fn menu(
    response: &Response,
    controls: &mut Controls,
    part: Part,
    ready: bool,
    sent: &mut Vec<Sent>,
) {
    response.context_menu(|ui| choices(ui, controls, part, ready, sent));
}

/// Copy and paste, in a menu. A part can be copied as long as it is shown, but
/// pasted into only when `ready`.
pub fn choices(
    ui: &mut Ui,
    controls: &mut Controls,
    part: Part,
    ready: bool,
    sent: &mut Vec<Sent>,
) {
    let readable = controls.name.is_some() && !controls.stale;
    let copy = egui::Button::new(format!("Copy {}", part.title()));
    if ui.add_enabled(readable, copy).clicked() {
        controls.copy_part(part);
        ui.close();
    }
    let fits = controls.fits(part);
    let (text, tip) = match &controls.copied {
        Some(copied) if fits => (format!("Paste {}", copied.from), String::new()),
        Some(copied) => ("Paste".into(), format!("{} doesn't fit here", copied.from)),
        None => ("Paste".into(), "Nothing has been copied".into()),
    };
    let can = fits && ready && readable;
    if style::add_button(ui, can, egui::Button::new(text), &tip).clicked() {
        controls.paste_part(part, sent);
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use p12_core::arp::Step;
    use p12_core::{Program, global, program};

    use super::*;
    use crate::control::step;

    /// A sound with these values.
    fn sound(name: &str, values: &[(&str, i16)]) -> Program {
        let mut sound = Program::from_bytes(&[0; 1024]).unwrap();
        sound.set_name(name).unwrap();
        for (name, value) in values {
            sound.set_value(param::find(name).unwrap().number, *value);
        }
        sound
    }

    fn value(controls: &Controls, name: &str) -> Option<i16> {
        value_of(controls, param::find(name).unwrap())
    }

    #[test]
    fn one_lfo_goes_into_another_in_another_sound() {
        let mut controls = Controls::default();
        controls.load(&sound(
            "First",
            &[("lfo1.frequency", 90), ("lfo1.shape", 2), ("lfo2.slew", 9)],
        ));
        controls.copy_part(Part::Panel(Section::Lfos, 0));
        assert_eq!(controls.take_said().unwrap(), "Copied LFO 1 of First.");
        controls.replaced();
        // Not while the old one is still shown.
        let mut sent = Vec::new();
        controls.paste_part(Part::Panel(Section::Lfos, 2), &mut sent);
        assert!(sent.is_empty());
        let second = sound("Second", &[("lfo3.slew", 50), ("lfo1.slew", 60)]);
        controls.load(&second);
        controls.layer = Some(Layer::B);
        controls.paste_part(Part::Panel(Section::Lfos, 2), &mut sent);
        assert_eq!(value(&controls, "lfo3.frequency"), Some(90));
        assert_eq!(value(&controls, "lfo3.shape"), Some(2));
        assert_eq!(value(&controls, "lfo3.slew"), Some(0));
        // Nothing else, and not on the other layer.
        let copy = controls.copy().unwrap();
        let differ = |layer| {
            let numbers = param::parameters().iter().map(|p| (p, p.number_in(layer)));
            let changed = numbers.filter(|&(_, n)| copy.value(n) != second.value(n));
            changed.map(|(p, _)| p.name.as_str()).collect::<Vec<_>>()
        };
        assert!(differ(Layer::A).is_empty());
        let changed = differ(Layer::B);
        assert!(!changed.is_empty() && changed.iter().all(|name| name.starts_with("lfo3.")));
        // One step to undo.
        step(&mut controls, false, &mut Vec::new());
        assert!(!controls.can_undo() && !controls.unsaved());
        // And it can be pasted again.
        assert!(controls.fits(Part::Panel(Section::Lfos, 3)));
    }

    #[test]
    fn parts_go_only_into_their_kind() {
        let mut controls = Controls::default();
        controls.load(&sound("First", &[]));
        controls.copy_part(Part::Panel(Section::Lfos, 0));
        assert!(controls.fits(Part::Panel(Section::Lfos, 3)));
        for part in [
            Part::Tab(Section::Lfos),
            Part::Panel(Section::Delay, 0),
            Part::Panel(Section::Filter, 0),
        ] {
            assert!(!controls.fits(part), "{part:?}");
        }
        // The fifth panel isn't one of the four.
        controls.copy_part(Part::Panel(Section::Oscillators, 4));
        assert!(!controls.fits(Part::Panel(Section::Oscillators, 0)));
        assert!(controls.fits(Part::Panel(Section::Oscillators, 4)));
    }

    #[test]
    fn an_envelope_keeps_what_the_other_has_not() {
        let mut controls = Controls::default();
        let amount = ("env3.amount", -20);
        controls.load(&sound(
            "First",
            &[
                amount,
                ("env3.attack", 33),
                ("env3.destination", 4),
                ("vca.amount", 70),
            ],
        ));
        controls.copy_part(Part::Panel(Section::Envelopes, 2));
        controls.paste_part(Part::Panel(Section::Envelopes, 0), &mut Vec::new());
        assert_eq!(value(&controls, "vca.attack"), Some(33));
        // It can't be negative there.
        assert_eq!(value(&controls, "vca.amount"), Some(70));
        controls.copy_part(Part::Panel(Section::Envelopes, 0));
        controls.paste_part(Part::Panel(Section::Envelopes, 2), &mut Vec::new());
        assert_eq!(value(&controls, "env3.amount"), Some(70));
        assert_eq!(value(&controls, "env3.destination"), Some(4));
    }

    #[test]
    fn every_parameter_is_in_one_tab() {
        let tabs = Section::ALL.map(Part::Tab);
        let mut names: Vec<_> = tabs.iter().flat_map(|tab| tab.parameters()).collect();
        assert_eq!(names.len(), param::parameters().len());
        assert!(names.iter().all(|(_, p)| p.number < global::NRPN));
        names.sort_by_key(|(name, _)| *name);
        names.dedup_by_key(|(name, _)| *name);
        assert_eq!(names.len(), param::parameters().len());
    }

    #[test]
    fn the_matrix_and_the_pattern_go_to_the_other_layer() {
        let mut controls = Controls::default();
        let values = [
            ("mod1.source", 3),
            ("mod1.destination", 10),
            ("mod1.amount", 0),
            ("mod2.source", 5),
            ("mod2.destination", 12),
            ("mod2.amount", 40),
        ];
        let mut first = sound("First", &values);
        let pattern = Pattern {
            steps: vec![Step::new(60, 90), Step::new(64, 91), Step::new(67, 92)],
        };
        first.set_arp_pattern(Layer::A, &pattern);
        controls.load(&first);
        let amount = param::find("mod1.amount").unwrap();
        controls.disabled.insert(amount.number, 25);

        controls.copy_part(Part::Tab(Section::Matrix));
        controls.layer = Some(Layer::B);
        controls.paste_part(Part::Tab(Section::Matrix), &mut Vec::new());
        assert_eq!(value(&controls, "mod2.amount"), Some(40));
        // Still one that is disabled.
        let amount = amount.number_in(Layer::B);
        assert_eq!(controls.disabled.get(&amount), Some(&25));

        controls.layer = Some(Layer::A);
        controls.copy_part(Part::Tab(Section::Pattern));
        controls.layer = Some(Layer::B);
        let mut sent = Vec::new();
        controls.paste_part(Part::Tab(Section::Pattern), &mut sent);
        assert_eq!(controls.pattern.patterns()[1].as_ref(), Some(&pattern));
        assert!(!sent.is_empty());
        step(&mut controls, false, &mut Vec::new());
        assert_ne!(controls.pattern.patterns()[1].as_ref(), Some(&pattern));
        step(&mut controls, false, &mut Vec::new());
        assert!(!controls.can_undo() && !controls.disabled.contains_key(&amount));
    }

    #[test]
    fn a_part_comes_back_from_the_saved_sound() {
        let mut controls = Controls::default();
        controls.load(&sound(
            "First",
            &[("lpf.frequency", 90), ("hpf.frequency", 8)],
        ));
        for name in ["lpf.frequency", "hpf.frequency"] {
            change(
                &mut controls,
                param::find(name).unwrap(),
                Some(30),
                &mut Vec::new(),
            );
        }
        controls.compare(true);
        let filter = Part::Panel(Section::Filter, 1);
        controls.copy_part(filter);
        controls.paste_part(filter, &mut Vec::new());
        controls.compare(false);
        assert_eq!(value(&controls, "lpf.frequency"), Some(30));
        controls.paste_part(filter, &mut Vec::new());
        assert_eq!(value(&controls, "lpf.frequency"), Some(90));
        assert_eq!(value(&controls, "hpf.frequency"), Some(30));
    }

    /// A sound with other values on each layer, an edited one of it, and what
    /// was sent for that.
    fn layered() -> (Program, Controls) {
        let values = [
            ("osc1.pitch", 40),
            ("arp.bpm", 90),
            ("split.mode", 2),
            ("mod1.amount", 9),
        ];
        let mut first = sound("First", &values);
        let pattern = Pattern {
            steps: vec![Step::new(60, 90), Step::new(64, 91)],
        };
        first.set_arp_pattern(Layer::A, &pattern);
        // Zero isn't a tempo.
        first.set_value(param::find("arp.bpm").unwrap().number_in(Layer::B), 120);
        for (number, value) in program::layer_b_name_changes("Strings") {
            first.apply_nrpn(number, value);
        }
        let mut controls = Controls::default();
        controls.load(&first);
        (first, controls)
    }

    #[test]
    fn a_layer_goes_into_the_other() {
        let (first, mut controls) = layered();
        controls.copy_part(Part::Layer(Layer::A));
        assert_eq!(controls.take_said().unwrap(), "Copied Layer A of First.");
        let mut sent = Vec::new();
        controls.paste_part(Part::Layer(Layer::B), &mut sent);
        assert_eq!(
            (controls.layer(), controls.name_b.as_str()),
            (Layer::B, "First")
        );
        // It is what the synth's own Copy A -> B makes, as far as is known of it.
        let copy = controls.copy().unwrap();
        for p in param::parameters() {
            let on = |layer| copy.value(p.number_in(layer));
            assert_eq!(on(Layer::A), on(Layer::B), "{}", p.name);
            assert_eq!(on(Layer::A), first.value(p.number), "{}", p.name);
        }
        assert_eq!(copy.arp_pattern(Layer::B), first.arp_pattern(Layer::A));
        assert_eq!(
            (copy.name(), copy.layer_b_name()),
            ("First".into(), "First".into())
        );
        // What was sent makes the same of the sound on the synth.
        let mut synth = first.clone();
        for sent in &sent {
            match sent {
                Sent::Parameter(number, value) => synth.apply_nrpn(*number, *value),
                Sent::Pattern(layer, pattern) => synth.set_arp_pattern(*layer, pattern),
            }
        }
        assert_eq!(synth, copy);

        step(&mut controls, false, &mut Vec::new());
        assert!(!controls.can_undo() && !controls.unsaved());
        assert_eq!(controls.copy().unwrap(), first);
        step(&mut controls, true, &mut Vec::new());
        assert_eq!(controls.copy().unwrap(), copy);
        // Compare has the old name too.
        controls.compare(true);
        assert_eq!(controls.name_b, "Strings");
        assert_eq!(controls.copy().unwrap(), copy);
        controls.compare(false);
        assert_eq!(controls.name_b, "First");
    }

    #[test]
    fn a_layer_leaves_the_name_of_the_sound_and_the_split() {
        let (_, mut controls) = layered();
        controls.copy_part(Part::Layer(Layer::B));
        assert_eq!(controls.take_said().unwrap(), "Copied Layer B of Strings.");
        controls.replaced();
        let second = sound("Second", &[("split.mode", 1), ("split.point", 60)]);
        controls.load(&second);
        controls.paste_part(Part::Layer(Layer::A), &mut Vec::new());
        assert_eq!(controls.name.as_deref(), Some("Second"));
        assert_eq!(value(&controls, "split.mode"), Some(1));
        assert_eq!(value(&controls, "split.point"), Some(60));
        // A tab isn't a layer.
        assert!(!controls.fits(Part::Tab(Section::Oscillators)));
    }

    #[test]
    fn a_name_just_given_isnt_lost_to_a_sound_read_before() {
        let (first, mut controls) = layered();
        controls.copy_part(Part::Layer(Layer::A));
        controls.paste_part(Part::Layer(Layer::B), &mut Vec::new());
        assert!(!controls.polled(&first));
        assert_eq!(controls.name_b, "First");
        // Once it has had time to get there, the synth is right.
        controls.touched.clear();
        controls.polled(&first);
        assert_eq!(controls.name_b, "Strings");
    }
}
