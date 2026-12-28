//! The Controls page: every parameter of `p12_core::param` as a knob, switch or
//! list, grouped as on the synth's panel, for Layer A or B; the arpeggiator's
//! pattern; and the Global settings.

use std::collections::HashMap;
use std::f32::consts::PI;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Id, Layout, Pos2, RichText, Sense, Shape, Stroke, Ui, Vec2, epaint::CircleShape,
};
use p12_core::param::{self, Layer, Parameter};
use p12_core::{Program, arp, global, nrpn};

use crate::style;
use crate::themes::Palette;

mod pattern;

/// How long the synth's own report of a parameter is ignored after it was
/// changed here, so a knob being turned doesn't jump back.
const HOLD: Duration = Duration::from_millis(500);
/// Points of vertical drag for a knob's whole range, and with Shift held.
const TRAVEL: f32 = 200.0;
const FINE_TRAVEL: f32 = 1200.0;
const KNOB: f32 = 40.0;
const CELL: Vec2 = Vec2::new(82.0, 78.0);
const LIST_CELL: Vec2 = Vec2::new(170.0, 78.0);

/// A tab of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Oscillators,
    Filter,
    Envelopes,
    Lfos,
    Delay,
    Matrix,
    Voice,
    Pattern,
    Global,
}

impl Section {
    const ALL: [Self; 9] = [
        Self::Oscillators,
        Self::Filter,
        Self::Envelopes,
        Self::Lfos,
        Self::Delay,
        Self::Matrix,
        Self::Voice,
        Self::Pattern,
        Self::Global,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Oscillators => "Oscillators",
            Self::Filter => "Filter & amp",
            Self::Envelopes => "Envelopes",
            Self::Lfos => "LFOs",
            Self::Delay => "Delay",
            Self::Matrix => "Mod matrix",
            Self::Voice => "Unison & arp",
            Self::Pattern => "Arp pattern",
            Self::Global => "Global",
        }
    }

    /// The panels of the tab: a title, and the parameters by the start of
    /// their names.
    fn panels(self) -> Vec<(String, Vec<String>)> {
        let numbered = |title: &str, prefix: &str| {
            (1..=4)
                .map(|n| (format!("{title} {n}"), vec![format!("{prefix}{n}.")]))
                .collect::<Vec<_>>()
        };
        let panels = |list: &[(&str, &[&str])]| {
            list.iter()
                .map(|(title, prefixes)| {
                    let prefixes = prefixes.iter().map(ToString::to_string).collect();
                    (title.to_string(), prefixes)
                })
                .collect::<Vec<_>>()
        };
        match self {
            Self::Oscillators => {
                let mut list = numbered("Oscillator", "osc");
                list.extend(panels(&[(
                    "All oscillators, sub oscillator, glide and pitch bend",
                    &["osc.", "sub.", "glide.", "pitchbend."],
                )]));
                list
            }
            Self::Filter => panels(&[
                ("Character", &["character."]),
                ("Low-pass filter", &["lpf."]),
                ("High-pass filter", &["hpf."]),
                ("Feedback", &["feedback."]),
                ("Voice", &["voice.", "distortion"]),
            ]),
            Self::Envelopes => panels(&[
                ("Amplifier envelope", &["vca."]),
                ("Low-pass envelope", &["lpf-env."]),
                ("Envelope 3", &["env3."]),
                ("Envelope 4", &["env4."]),
            ]),
            Self::Lfos => numbered("LFO", "lfo"),
            Self::Delay => numbered("Delay", "delay"),
            Self::Matrix => (1..=16)
                .map(|n| (n.to_string(), vec![format!("mod{n}.")]))
                .collect(),
            Self::Voice => panels(&[
                ("Unison", &["unison."]),
                ("Split and stack", &["split."]),
                ("Arpeggiator", &["arp."]),
            ]),
            // Not sound parameters; see `pattern` and `globals`.
            Self::Pattern | Self::Global => Vec::new(),
        }
    }
}

/// The parameters whose names start with one of `prefixes`, in table order.
fn in_panel(prefixes: &[String]) -> impl Iterator<Item = &'static Parameter> {
    param::parameters()
        .iter()
        .filter(|p| prefixes.iter().any(|prefix| p.name.starts_with(prefix)))
}

/// What the page shows and remembers.
#[derive(Default)]
pub struct Controls {
    pub layer: Option<Layer>,
    pub section: Section,
    /// Values by NRPN number. A parameter not here hasn't been read.
    values: HashMap<u16, i16>,
    /// When each was last changed here.
    touched: HashMap<u16, Instant>,
    /// The sound has been asked for.
    asked: bool,
    /// The sound's name, once read.
    pub name: Option<String>,
    pub pattern: pattern::State,
}

impl Controls {
    fn layer(&self) -> Layer {
        self.layer.unwrap_or(Layer::A)
    }

    /// Forgets the sound's values, when another program takes over the edit
    /// buffer. The Global settings stay.
    pub fn forget(&mut self) {
        self.values.retain(|&n, _| n >= global::NRPN);
        self.touched.retain(|&n, _| n >= global::NRPN);
        self.asked = false;
        self.name = None;
        self.pattern.forget();
    }

    /// Whether the sound should be read from the synth now: once, until it is
    /// forgotten or `read_again` is called.
    pub fn wants_sound(&mut self) -> bool {
        !std::mem::replace(&mut self.asked, true)
    }

    pub fn read_again(&mut self) {
        self.asked = false;
    }

    fn held(&self, number: u16) -> bool {
        self.touched
            .get(&number)
            .is_some_and(|t| t.elapsed() < HOLD)
    }

    /// Shows the values of the sound being edited on the synth.
    pub fn load(&mut self, sound: &Program) {
        for parameter in param::parameters() {
            for layer in [Layer::A, Layer::B] {
                let number = parameter.number_in(layer);
                if self.held(number) {
                    continue;
                }
                match sound.value(number) {
                    Some(value) => self.values.insert(number, value),
                    None => self.values.remove(&number),
                };
            }
        }
        self.name = Some(sound.name());
        self.pattern.load(sound);
    }

    /// Shows the synth's Global settings.
    pub fn load_globals(&mut self, dump: &[u8]) {
        for setting in global::settings() {
            if self.held(setting.number) {
                continue;
            }
            let value = dump
                .get(global::index(setting))
                .and_then(|&b| setting.from_wire(b.into()));
            match value {
                Some(value) => self.values.insert(setting.number, value),
                None => self.values.remove(&setting.number),
            };
        }
    }

    /// Takes in a change made on the synth.
    pub fn received(&mut self, change: nrpn::Change) {
        if let Some(place) = arp::place(change.number) {
            self.pattern.received(place, change.value);
            return;
        }
        let found = param::by_number(change.number)
            .map(|(parameter, _)| parameter)
            .or_else(|| global::by_number(change.number));
        let Some(parameter) = found else { return };
        let held = self.held(change.number);
        if let Some(value) = parameter.from_wire(change.value).filter(|_| !held) {
            self.values.insert(change.number, value);
        }
    }
}

/// A change made on the page, to be sent.
#[derive(Debug, PartialEq)]
pub enum Sent {
    /// An NRPN number and value.
    Parameter(u16, u16),
    /// A pattern with another number of steps.
    Pattern(Layer, arp::Pattern),
}

/// A parameter's name within its panel, e.g. "Shape mod".
fn label(parameter: &Parameter) -> String {
    let last = parameter.name.rsplit('.').next().unwrap_or(&parameter.name);
    let last = last.strip_prefix("global.").unwrap_or(last);
    match last {
        "fm" | "am" | "lpf" | "hpf" | "bpm" => last.to_uppercase(),
        "fm-mode" => "FM mode".into(),
        "pedal1" => "Pedal 1".into(),
        "pedal2" => "Pedal 2".into(),
        _ => shown(last)
            .replace("Midi", "MIDI")
            .replace("Sysex", "SysEx"),
    }
}

/// A value's name as shown: "red-noise" is "Red noise". Names that already have
/// capitals are kept as they are.
fn shown(name: &str) -> String {
    // Numbers keep their minus sign.
    if name.chars().any(char::is_uppercase) || name.parse::<i16>().is_ok() {
        return name.to_string();
    }
    let spaced = name.replace('-', " ");
    let mut chars = spaced.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The page. Returns what was changed on it this frame.
pub fn show(ui: &mut Ui, controls: &mut Controls, p: &Palette, ready: bool) -> Vec<Sent> {
    let mut sent = Vec::new();
    ui.spacing_mut().item_spacing.y = 8.0;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (layer, name) in [(Layer::A, "Layer A"), (Layer::B, "Layer B")] {
            let on = controls.layer() == layer;
            let text = RichText::new(name).color(if on { p.on_accent } else { p.text });
            if ui.add(style::toggle(text, on, p)).clicked() {
                controls.layer = Some(layer);
            }
        }
        ui.add_space(16.0);
        for section in Section::ALL {
            let on = controls.section == section;
            let text = RichText::new(section.title()).color(if on { p.on_accent } else { p.text });
            if ui.add(style::toggle(text, on, p)).clicked() {
                controls.section = section;
            }
        }
    });
    egui::ScrollArea::vertical()
        .id_salt(("controls", controls.section.title()))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_enabled_ui(ready, |ui| {
                match controls.section {
                    Section::Matrix => return matrix(ui, controls, p, &mut sent),
                    Section::Pattern => return pattern::show(ui, controls, p, &mut sent),
                    Section::Global => return globals(ui, controls, p, &mut sent),
                    _ => {}
                }
                for (title, prefixes) in controls.section.panels() {
                    panel(ui, p, |ui| {
                        ui.label(RichText::new(title).font(style::bold(style::BODY)));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::new(4.0, 6.0);
                            for parameter in in_panel(&prefixes) {
                                cell(ui, controls, parameter, p, &mut sent);
                            }
                        });
                    });
                }
            });
        });
    sent
}

/// A framed box across the page.
fn panel(ui: &mut Ui, p: &Palette, content: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(6)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui);
        });
}

/// The Global settings' panels: a title and the dump positions in it.
const GLOBAL_PANELS: [(&str, &[usize]); 3] = [
    ("Tuning, sound and screen", &[0, 1, 25, 12, 13, 22]),
    ("MIDI", &[2, 21, 24, 3, 4, 23, 5, 11, 6, 7, 8, 9, 10]),
    ("Keyboard and pedals", &[20, 18, 19, 14, 15, 16, 17]),
];

fn globals(ui: &mut Ui, controls: &mut Controls, p: &Palette, sent: &mut Vec<Sent>) {
    for (title, positions) in GLOBAL_PANELS {
        panel(ui, p, |ui| {
            ui.label(RichText::new(title).font(style::bold(style::BODY)));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 6.0);
                for &position in positions {
                    let number = global::NRPN + position as u16;
                    let Some(setting) = global::by_number(number) else {
                        continue;
                    };
                    cell(ui, controls, setting, p, sent);
                }
            });
        });
    }
    ui.label(style::muted(
        "The greyed settings could cut the app off from the synth; change them on its panel.",
        p,
    ));
}

/// The mod matrix as a table: source, amount and destination for each slot.
fn matrix(ui: &mut Ui, controls: &mut Controls, p: &Palette, sent: &mut Vec<Sent>) {
    panel(ui, p, |ui| {
        egui::Grid::new("matrix")
            .num_columns(4)
            .spacing([16.0, 4.0])
            .show(ui, |ui| {
                for heading in ["Slot", "Source", "Amount", "Destination"] {
                    ui.label(RichText::new(heading).font(style::bold(style::TABLE)));
                }
                ui.end_row();
                for (slot, prefixes) in Section::Matrix.panels() {
                    ui.label(style::muted(slot, p));
                    // Source, amount and destination, in the table's order.
                    for parameter in in_panel(&prefixes) {
                        let value = value_of(controls, parameter);
                        let new = if parameter.values.is_empty() {
                            ui.horizontal(|ui| {
                                let new = knob(ui, parameter, value, p, 28.0);
                                ui.add_sized(
                                    [36.0, 18.0],
                                    egui::Label::new(value_text(parameter, value)),
                                );
                                new
                            })
                            .inner
                        } else {
                            list(ui, parameter, value, 180.0)
                        };
                        change(controls, parameter, new, sent);
                    }
                    ui.end_row();
                }
            });
    });
}

fn value_of(controls: &Controls, parameter: &Parameter) -> Option<i16> {
    controls
        .values
        .get(&parameter.number_in(controls.layer()))
        .copied()
}

fn value_text(parameter: &Parameter, value: Option<i16>) -> String {
    value.map_or_else(|| "–".into(), |v| shown(&parameter.describe(v)))
}

/// Records a new value and queues it for sending.
fn change(controls: &mut Controls, parameter: &Parameter, new: Option<i16>, sent: &mut Vec<Sent>) {
    let Some(new) = new else { return };
    let number = parameter.number_in(controls.layer());
    if controls.values.insert(number, new) == Some(new) {
        return;
    }
    controls.touched.insert(number, Instant::now());
    sent.push(Sent::Parameter(number, parameter.to_wire(new)));
}

/// One parameter with its name: a switch, a list or a knob.
fn cell(
    ui: &mut Ui,
    controls: &mut Controls,
    parameter: &'static Parameter,
    p: &Palette,
    sent: &mut Vec<Sent>,
) {
    let value = value_of(controls, parameter);
    let is_switch = parameter.values == ["off", "on"];
    let size = if is_switch || parameter.values.is_empty() {
        CELL
    } else {
        LIST_CELL
    };
    let layout = Layout::top_down(Align::Center);
    let new = ui
        .allocate_ui_with_layout(size, layout, |ui| {
            ui.set_min_size(size);
            if parameter.number >= global::NRPN && global::cuts_connection(parameter) {
                ui.disable();
            }
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(label(parameter)).size(style::SMALL));
            if is_switch {
                ui.add_space(8.0);
                let on = value == Some(1);
                let text = match value {
                    Some(1) => RichText::new("On").color(p.on_accent),
                    Some(_) => RichText::new("Off").color(p.text),
                    None => RichText::new("–").color(p.muted),
                };
                let clicked = ui.add(style::toggle(text, on, p)).clicked();
                clicked.then_some(i16::from(!on))
            } else if parameter.values.is_empty() {
                let new = knob(ui, parameter, value, p, KNOB);
                let text = value_text(parameter, new.or(value));
                ui.label(RichText::new(text).size(style::SMALL));
                new
            } else {
                ui.add_space(8.0);
                list(ui, parameter, value, size.x - 10.0)
            }
        })
        .inner;
    change(controls, parameter, new, sent);
}

/// A drop-down of a parameter's named values. Returns the one chosen.
fn list(ui: &mut Ui, parameter: &Parameter, value: Option<i16>, width: f32) -> Option<i16> {
    let mut chosen = None;
    egui::ComboBox::from_id_salt(&parameter.name)
        .width(width)
        .truncate()
        .selected_text(value_text(parameter, value))
        .show_ui(ui, |ui| {
            for (v, name) in (parameter.min..).zip(parameter.values) {
                if ui.selectable_label(value == Some(v), shown(name)).clicked() {
                    chosen = Some(v);
                }
            }
        });
    chosen
}

/// A knob, turned by dragging up and down (Shift for fine steps). Those that go
/// both ways return to 0 on a double click. Returns a new value.
fn knob(
    ui: &mut Ui,
    parameter: &Parameter,
    value: Option<i16>,
    p: &Palette,
    size: f32,
) -> Option<i16> {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
    let (min, max) = (f32::from(parameter.min), f32::from(parameter.max));
    let both_ways = parameter.min < 0;
    let start = Id::unique(("knob", response.id));
    let mut new = None;
    if response.drag_started() {
        // A value not read yet is taken as zero.
        let from = f32::from(value.unwrap_or(0));
        ui.data_mut(|d| d.insert_temp(start, from));
    }
    if response.dragged() {
        let travel = if ui.input(|i| i.modifiers.shift) {
            FINE_TRAVEL
        } else {
            TRAVEL
        };
        let turned = -response.drag_delta().y * (max - min) / travel;
        let at = ui.data_mut(|d| {
            let at = d.get_temp_mut_or(start, 0.0f32);
            *at = (*at + turned).clamp(min, max);
            *at
        });
        let rounded = at.round() as i16;
        if value != Some(rounded) {
            new = Some(rounded);
        }
    }
    if both_ways && response.double_clicked() {
        new = Some(0);
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let centre = rect.center();
        let radius = size / 2.0 - 3.0;
        // Three quarters of a turn, open at the bottom.
        let angle = |v: f32| PI * 0.75 + PI * 1.5 * (v - min) / (max - min);
        let point = |a: f32, r: f32| Pos2::new(centre.x + r * a.cos(), centre.y + r * a.sin());
        let arc = |from: f32, to: f32, stroke: Stroke| {
            let steps = ((to - from).abs() / 0.12).ceil().max(1.0) as usize;
            let points = (0..=steps)
                .map(|i| point(from + (to - from) * i as f32 / steps as f32, radius))
                .collect();
            Shape::line(points, stroke)
        };
        let rim = if response.hovered() || response.dragged() {
            p.accent
        } else {
            p.border
        };
        painter.add(CircleShape::filled(centre, radius - 4.0, p.surface_2));
        painter.add(arc(angle(min), angle(max), Stroke::new(3.0, rim)));
        if let Some(v) = new.or(value) {
            let from = if both_ways { angle(0.0) } else { angle(min) };
            let to = angle(f32::from(v));
            painter.add(arc(from, to, Stroke::new(3.0, p.accent)));
            painter.line_segment(
                [point(to, 2.0), point(to, radius - 4.0)],
                Stroke::new(2.0, p.text),
            );
        }
    }
    response.on_hover_text(format!(
        "{}: {}. Drag up or down; Shift for fine steps.",
        parameter.name,
        parameter.range()
    ));
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_parameter_is_on_the_page_once() {
        let mut seen: Vec<&str> = Section::ALL
            .iter()
            .flat_map(|s| s.panels())
            .flat_map(|(_, prefixes)| {
                in_panel(&prefixes)
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
            })
            .collect();
        seen.sort_unstable();
        let mut all: Vec<&str> = param::parameters()
            .iter()
            .map(|p| p.name.as_str())
            .collect();
        all.sort_unstable();
        assert_eq!(seen, all);
    }

    #[test]
    fn every_tab_draws() {
        let palette = Palette::built_in("system", true).expect("built-in theme");
        let ctx = egui::Context::default();
        ctx.set_fonts(style::fonts(crate::settings::Font::Fira, None, false));
        let mut sound = Program::from_bytes(&[0; 1024]).unwrap();
        let steps = vec![arp::Step::new(60, 100), arp::Step::new(72, 30)];
        sound.set_arp_pattern(Layer::A, &arp::Pattern { steps });
        let mut controls = Controls::default();
        controls.load(&sound);
        for section in Section::ALL {
            controls.section = section;
            for _ in 0..2 {
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    assert!(show(ui, &mut controls, &palette, true).is_empty());
                });
                // Nothing draws them here.
                output.textures_delta.clear();
            }
        }
    }

    #[test]
    fn follows_the_synth_but_not_while_turning() {
        let cutoff = param::find("lpf.frequency").unwrap();
        let mut controls = Controls::default();
        let report = |value| nrpn::Change {
            channel: 1,
            number: cutoff.number,
            value,
        };
        controls.received(report(80));
        assert_eq!(value_of(&controls, cutoff), Some(80));
        let mut sent = Vec::new();
        change(&mut controls, cutoff, Some(90), &mut sent);
        assert_eq!(sent, [Sent::Parameter(90, 90)]);
        // The synth's late report of an earlier position is left alone.
        controls.received(report(85));
        assert_eq!(value_of(&controls, cutoff), Some(90));
        // Layer B has its own values.
        controls.layer = Some(Layer::B);
        assert_eq!(value_of(&controls, cutoff), None);
        controls.forget();
        controls.layer = None;
        assert_eq!(value_of(&controls, cutoff), None);
    }

    #[test]
    fn shows_the_sound_read_from_the_synth() {
        let cutoff = param::find("lpf.frequency").unwrap();
        let mut sound = Program::from_bytes(&[0; 1024]).unwrap();
        sound.set_value(cutoff.number, 107);
        let mut controls = Controls::default();
        assert!(controls.wants_sound());
        assert!(!controls.wants_sound());
        controls.load(&sound);
        assert_eq!(value_of(&controls, cutoff), Some(107));
        // A knob just turned here keeps its value.
        let mut sent = Vec::new();
        change(&mut controls, cutoff, Some(90), &mut sent);
        controls.load(&sound);
        assert_eq!(value_of(&controls, cutoff), Some(90));
        controls.forget();
        assert_eq!(value_of(&controls, cutoff), None);
        assert!(controls.wants_sound());
    }

    #[test]
    fn every_global_setting_is_on_the_page_once() {
        let mut shown: Vec<usize> = GLOBAL_PANELS.iter().flat_map(|(_, p)| p.to_vec()).collect();
        shown.sort_unstable();
        let all: Vec<usize> = global::settings().iter().map(global::index).collect();
        assert_eq!(shown, all);
    }

    #[test]
    fn global_settings_outlive_the_sound() {
        let channel = global::by_number(1026).unwrap();
        let mut dump = [0; 26];
        dump[2] = 5;
        let mut controls = Controls::default();
        controls.load_globals(&dump);
        controls.forget();
        assert_eq!(value_of(&controls, channel), Some(5));
        controls.received(nrpn::Change {
            channel: 1,
            number: 1026,
            value: 3,
        });
        assert_eq!(value_of(&controls, channel), Some(3));
    }

    #[test]
    fn labels_read_well() {
        assert_eq!(label(global::by_number(1026).unwrap()), "MIDI channel");
        assert_eq!(label(param::find("osc1.shape-mod").unwrap()), "Shape mod");
        assert_eq!(label(param::find("osc1.fm").unwrap()), "FM");
        assert_eq!(shown("red-noise"), "Red noise");
        assert_eq!(shown("-20"), "-20");
        assert_eq!(shown("LPF Cutoff"), "LPF Cutoff");
    }
}
