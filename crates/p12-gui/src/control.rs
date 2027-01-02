//! The Controls page: every parameter of `p12_core::param` as a knob, switch or
//! list, grouped as on the synth's panel, for Layer A or B; the arpeggiator's
//! pattern; and the Global settings.

use std::collections::{BTreeSet, HashMap};
use std::f32::consts::PI;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, Id, Key, Layout, Modifiers, PointerButton, Popup, PopupCloseBehavior,
    Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2,
};
use p12_core::param::{self, Layer, Parameter};
use p12_core::{Program, arp, global, nrpn};

use crate::style;
use crate::themes::Palette;
use history::{Edit, History};
use parts::Part;

mod envelope;
mod history;
mod modulation;
mod parts;
mod pattern;
mod sources;

/// How long the synth's own report of a parameter is ignored after it was
/// changed here, so a knob being turned doesn't jump back.
const HOLD: Duration = Duration::from_millis(500);
/// Points of vertical drag for a knob's whole range, and with Shift held.
const TRAVEL: f32 = 200.0;
/// How long knobs take to move to a new sound's values.
const GLIDE: Duration = Duration::from_millis(300);
/// Seconds for the settings above the source bar to slide open or shut.
const SLIDE: f32 = 0.18;
/// The room between those settings and the bar.
const SETTINGS_GAP: f32 = 8.0;
const FINE_TRAVEL: f32 = 1200.0;
/// More values than this changed without the synth saying so, and it is taken
/// to be another sound.
const ANOTHER: usize = 8;
const KNOB: f32 = 40.0;
/// How much wider than the knob the space for its modulation ring is, and for
/// the matrix's small knobs.
const RING: f32 = 22.0;
const SMALL_RING: f32 = 16.0;
/// The modulation ring's thickness.
const BAND: f32 = 5.0;
const CELL: Vec2 = Vec2::new(82.0, 98.0);
const LIST_CELL: Vec2 = Vec2::new(170.0, 98.0);
/// Between two of them, and between two panels.
const CELL_GAP: f32 = 4.0;
const PANEL_GAP: f32 = 8.0;
/// From a panel's edge to what is in it.
const PANEL_MARGIN: f32 = 11.0;
/// The width of a title at the left of its panel: "Amplifier envelope" takes
/// two lines.
const SIDE_TITLE: f32 = 102.0;
/// The width of a layer's button: for a name of 19 or 20 characters.
const LAYER_BUTTON: f32 = 160.0;
/// What the mod matrix needs for a slot's row, with the panel's edges.
const MATRIX_WIDTH: f32 = 590.0;
/// The most either way an amount can be.
const FULL_AMOUNT: f32 = 127.0;

/// How long a source held over a tab takes to open it.
const HOVER: Duration = Duration::from_millis(400);
/// How long it rests at the top or bottom before the page scrolls, so that
/// dragging past on the way doesn't.
const LINGER: Duration = Duration::from_millis(350);

/// A tab of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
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
    /// Whether the tab has four panels alike, and then perhaps others. Those
    /// have their titles at the left, and stay in step when side by side.
    fn has_four(self) -> bool {
        matches!(
            self,
            Self::Oscillators | Self::Envelopes | Self::Lfos | Self::Delay
        )
    }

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

/// A parameter shown as a knob, rather than a switch or a list.
fn is_knob(parameter: &Parameter) -> bool {
    parameter.values.is_empty()
}

fn cell_size(parameter: &Parameter) -> Vec2 {
    if is_knob(parameter) || parameter.values == ["off", "on"] {
        CELL
    } else {
        LIST_CELL
    }
}

/// A knob, or one or two switches or lists, one above the other.
struct Column {
    parameters: Vec<&'static Parameter>,
    width: f32,
}

impl Column {
    /// A switch or list with nothing above or below it.
    fn has_room(&self) -> bool {
        matches!(self.parameters[..], [only] if !is_knob(only))
    }

    fn add(&mut self, parameter: &'static Parameter) {
        self.parameters.push(parameter);
        self.width = self.width.max(cell_size(parameter).x);
    }
}

/// The parameters of a panel in columns, in table order: a knob has one to
/// itself, and two switches or lists next to each other share one. A last one
/// without another next to it goes under one that is alone as well.
fn columns(prefixes: &[String]) -> Vec<Column> {
    let mut columns: Vec<Column> = Vec::new();
    for parameter in in_panel(prefixes) {
        match columns.last_mut() {
            Some(last) if last.has_room() && !is_knob(parameter) => last.add(parameter),
            _ => columns.push(Column {
                parameters: vec![parameter],
                width: cell_size(parameter).x,
            }),
        }
    }
    if let Some((last, before)) = columns.split_last_mut()
        && last.has_room()
        && let Some(alone) = before.iter_mut().rfind(|column| column.has_room())
    {
        alone.add(last.parameters[0]);
        columns.pop();
    }
    columns
}

/// Makes the columns of panels that are alike as wide as each other, so that
/// they are in line.
fn align(panels: &mut [Vec<Column>]) {
    let most = panels.iter().map(Vec::len).max().unwrap_or(0);
    for at in 0..most {
        let column = || panels.iter().filter_map(|columns| columns.get(at));
        let width = column().map(|column| column.width).fold(0.0, f32::max);
        for column in panels.iter_mut().filter_map(|columns| columns.get_mut(at)) {
            column.width = width;
        }
    }
}

/// How wide a panel is with its columns on one row.
fn panel_width(columns: &[Column], title_at_left: bool) -> f32 {
    let title = if title_at_left {
        SIDE_TITLE + CELL_GAP
    } else {
        0.0
    };
    let cells: f32 = columns.iter().map(|c| c.width + CELL_GAP).sum();
    2.0 * PANEL_MARGIN + title + cells - CELL_GAP
}

/// The widths of the panels in each row, for panels that need `widths`. Each
/// row is filled, and its panels share what is over. The first `four` are four,
/// two or one to a row, all as wide.
fn rows(widths: &[f32], four: usize, available: f32) -> Vec<Vec<f32>> {
    let mut rows = Vec::new();
    let (alike, others) = widths.split_at(four);
    let widest = alike.iter().copied().fold(0.0, f32::max);
    let across = [4, 2]
        .into_iter()
        .find(|&n| n as f32 * (widest + PANEL_GAP) - PANEL_GAP <= available)
        .unwrap_or(1);
    for row in alike.chunks(across) {
        let gaps = (row.len() - 1) as f32 * PANEL_GAP;
        rows.push(vec![(available - gaps) / row.len() as f32; row.len()]);
    }
    let mut row: Vec<f32> = Vec::new();
    let mut close = |row: &mut Vec<f32>| {
        let taken = row.iter().sum::<f32>() + (row.len() - 1) as f32 * PANEL_GAP;
        let over = (available - taken) / row.len() as f32;
        rows.push(row.drain(..).map(|width| width + over).collect());
    };
    for &width in others {
        let taken: f32 = row.iter().map(|w| w + PANEL_GAP).sum();
        if !row.is_empty() && taken + width > available {
            close(&mut row);
        }
        row.push(width);
    }
    if !row.is_empty() {
        close(&mut row);
    }
    rows
}

/// Draws panels side by side, this wide.
fn beside(ui: &mut Ui, widths: &[f32], mut panel: impl FnMut(&mut Ui, usize)) {
    let spacing = ui.spacing().item_spacing;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = PANEL_GAP;
        for (i, &width) in widths.iter().enumerate() {
            let layout = Layout::top_down(Align::Min);
            ui.allocate_ui_with_layout(Vec2::new(width, 0.0), layout, |ui| {
                ui.spacing_mut().item_spacing = spacing;
                panel(ui, i);
            });
        }
    });
}

/// Knobs on their way to a new sound's values.
struct Glide {
    /// Where each was, by NRPN number.
    from: HashMap<u16, f32>,
    since: Instant,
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
    /// Its Layer B's name.
    pub name_b: String,
    pub pattern: pattern::State,
    /// Whether knobs move to a new sound's values rather than jump.
    pub smooth: bool,
    /// The sound shown is the previous one, until the new one has been read.
    stale: bool,
    glide: Option<Glide>,
    /// Which modulation each knob's ring sets, by the knob's NRPN number.
    chosen: HashMap<u16, usize>,
    /// The NRPN number whose value is being typed, and what has been.
    typing: Option<(u16, String)>,
    /// The source clicked in the bar, whose amounts the rings set.
    focus: Option<i16>,
    /// The LFO or envelope clicked there, whose settings are above the bar.
    opened: Option<i16>,
    drawer: Drawer,
    /// It was just clicked, so its panel on the page is to be scrolled into view.
    reveal: bool,
    /// Whether cables are drawn from the sources to what they modulate.
    pub cables: bool,
    /// How thick they are, times the usual; less than that counts as it.
    pub cable_thickness: f32,
    /// The last source dropped with every slot in use, while that is said.
    notice: Option<sources::Refused>,
    /// The tab a dragged source is held over, and since when.
    held_over: Option<(Section, Instant)>,
    /// Since when a dragged source has been at the top or bottom of the page.
    at_edge: Option<Instant>,
    drawn: sources::Drawn,
    /// How each cable is swinging.
    swings: HashMap<sources::CableKey, sources::Swing>,
    /// The cables clicked on, which stay lit.
    pinned: Vec<sources::CableKey>,
    /// Those an undo has just brought back, to be selected.
    restored: Option<history::Deleted>,
    /// Something was undone or done again this frame.
    stepped: bool,
    /// What the keys do to them, as said above the bar.
    hint: Option<&'static str>,
    /// A knob to be scrolled into view, by its NRPN number on Layer A.
    reveal_knob: Option<u16>,
    /// Disabled modulations: the amounts to give back, by the NRPN number of
    /// the amount, which is at none meanwhile.
    disabled: HashMap<u16, i16>,
    history: History,
    /// Undo, or redo if true, was asked for above the page.
    asked_step: Option<bool>,
    /// The sound as first read, or as saved: what it is compared with.
    saved: Option<Saved>,
    /// Changed on the synth with nothing to compare with yet.
    turned: bool,
    /// The sound with its changes, while it is heard without them.
    edited: Option<Edited>,
    /// What the synth's own Compare was last heard to play. It keeps what is
    /// changed in that, apart from the sound being edited.
    compare_copy: Option<Saved>,
    /// What parameters changed on the synth were before, since the sound was
    /// last read.
    reported: HashMap<u16, i16>,
    /// The sound as last read, which a copy of it starts from.
    base: Option<Program>,
    /// Copies of sounds replaced with changes unsaved, for `take_lost`.
    lost: Vec<Program>,
    /// A part of a sound, to be pasted. It outlasts the sound.
    copied: Option<parts::Copied>,
    /// What to say about it at the bottom of the window.
    said: Option<String>,
}

/// The values and patterns of a sound.
#[derive(PartialEq)]
struct Saved {
    values: HashMap<u16, i16>,
    patterns: [Option<arp::Pattern>; 2],
}

/// What Compare puts back.
struct Edited {
    sound: Saved,
    /// The disabled modulations, as in `Controls`.
    disabled: HashMap<u16, i16>,
    /// They were taken out by the synth's own Compare, which puts them back.
    on_synth: bool,
}

impl Saved {
    /// In how much it is another sound than `other`.
    fn distance(&self, other: &Self) -> usize {
        let values = self
            .values
            .iter()
            .filter(|(n, v)| other.values.get(n) != Some(v));
        let patterns = self.patterns.iter().zip(&other.patterns);
        values.count() + patterns.filter(|(a, b)| a != b).count()
    }

    /// Those of `sound`, as `Controls::load` shows them.
    fn of(sound: &Program) -> Self {
        let values = param::parameters()
            .iter()
            .flat_map(|p| [Layer::A, Layer::B].map(|layer| p.number_in(layer)))
            .filter_map(|n| Some((n, sound.value(n)?)))
            .collect();
        Self {
            values,
            patterns: [Layer::A, Layer::B].map(|layer| Some(sound.arp_pattern(layer))),
        }
    }
}

/// The settings above the source bar, as they slide.
#[derive(Default)]
struct Drawer {
    /// Whose they are, kept while they slide shut.
    source: Option<i16>,
    /// Their height when fully open, as last drawn.
    height: f32,
    /// The tab they were last drawn over.
    section: Option<Section>,
    /// They were still sliding or changing height when last drawn.
    moving: bool,
}

impl Controls {
    /// Whether any cable is selected, which D then disables or enables.
    pub fn cables_selected(&self) -> bool {
        !self.pinned.is_empty()
    }

    fn layer(&self) -> Layer {
        self.layer.unwrap_or(Layer::A)
    }

    fn thickness(&self) -> f32 {
        self.cable_thickness.clamp(1.0, 3.0)
    }

    /// Forgets the sound, as on connecting. The Global settings stay.
    pub fn forget(&mut self) {
        self.drop_sound();
        self.history = History::default();
        self.touched.retain(|&n, _| n >= global::NRPN);
        self.asked = false;
    }

    fn drop_sound(&mut self) {
        self.set_aside();
        self.values.retain(|&n, _| n >= global::NRPN);
        self.name = None;
        self.name_b.clear();
        self.pattern.forget();
        self.stale = false;
        self.glide = None;
        self.chosen.clear();
        self.typing = None;
        self.pinned.clear();
        self.disabled.clear();
        self.history.forget_sound();
    }

    /// The sound is being replaced: keeps a copy of it for `take_lost` if
    /// that would lose changes, and stops asking about them.
    pub fn set_aside(&mut self) {
        if self.unsaved()
            && let Some(copy) = self.copy()
        {
            self.lost.push(copy);
        }
        self.base = None;
        self.saved = None;
        self.turned = false;
        self.edited = None;
        self.compare_copy = None;
        self.reported.clear();
    }

    /// The copies kept since this was last asked.
    pub fn take_lost(&mut self) -> Vec<Program> {
        std::mem::take(&mut self.lost)
    }

    /// The sound being edited as it is now, if it has been read: as read,
    /// with the changes made since, also while it is heard without them.
    pub fn copy(&self) -> Option<Program> {
        let base = self.base.as_ref()?;
        let mut copy = base.clone();
        let now;
        let edited = match &self.edited {
            Some(edited) => &edited.sound,
            None => {
                now = self.snapshot();
                &now
            }
        };
        for (&number, &value) in &edited.values {
            // Only what differs: setting a shared parameter sets both layers.
            if base.value(number) != Some(value) {
                copy.set_value(number, value);
            }
        }
        for (layer, pattern) in [Layer::A, Layer::B].into_iter().zip(&edited.patterns) {
            if let Some(pattern) = pattern
                && base.arp_pattern(layer) != *pattern
            {
                copy.set_arp_pattern(layer, pattern);
            }
        }
        Some(copy)
    }

    /// The sound isn't stored anywhere.
    pub fn mark_unsaved(&mut self) {
        self.turned = true;
    }

    fn sound_values(&self) -> HashMap<u16, i16> {
        self.values
            .iter()
            .filter(|&(&n, _)| n < global::NRPN)
            .map(|(&n, &value)| (n, value))
            .collect()
    }

    fn snapshot(&self) -> Saved {
        Saved {
            values: self.sound_values(),
            patterns: self.pattern.patterns().clone(),
        }
    }

    /// Whether replacing the sound being edited would lose changes to it,
    /// as far as they were made since it was first read. It can't be told by
    /// comparing with the stored program (see `Message::EditBufferDump`).
    pub fn unsaved(&self) -> bool {
        self.turned || self.comparing() || self.changed()
    }

    /// Whether the page shows another sound than as first read, or as saved.
    fn changed(&self) -> bool {
        self.saved.as_ref().is_some_and(|saved| {
            saved.values != self.sound_values() || saved.patterns != *self.pattern.patterns()
        })
    }

    /// Whether the sound is heard without its changes, which are kept here.
    pub fn comparing(&self) -> bool {
        self.edited.is_some()
    }

    /// Whether there are changes and it is known how the sound was before them.
    /// A value out of its parameter's range isn't, and couldn't be put back.
    pub fn can_compare(&self) -> bool {
        let values = self.values.keys().filter(|&&n| n < global::NRPN);
        let known = |saved: &Saved| {
            values.clone().count() == saved.values.len()
                && values.clone().all(|n| saved.values.contains_key(n))
        };
        self.base.is_some()
            && !self.stale
            && !self.turned
            && self.changed()
            && self.saved.as_ref().is_some_and(known)
    }

    /// Takes the changes out of the sound, as first read or as saved, or puts
    /// them back. This isn't a step to undo, and until they are back the sound
    /// isn't to be changed on the page. Returns what to send.
    pub fn compare(&mut self, on: bool) -> Vec<Sent> {
        let mut sent = Vec::new();
        if on {
            if self.comparing() || !self.can_compare() {
                return sent;
            }
            self.history.close();
            self.typing = None;
            let sound = self.snapshot();
            let disabled = std::mem::take(&mut self.disabled);
            self.edited = Some(Edited {
                sound,
                disabled,
                on_synth: false,
            });
            if let Some(saved) = self.saved.take() {
                self.go_to(&saved, &mut sent);
                self.saved = Some(saved);
            }
        } else if let Some(edited) = self.edited.take_if(|edited| !edited.on_synth) {
            self.go_to(&edited.sound, &mut sent);
            self.disabled = edited.disabled;
        }
        sent
    }

    /// Whether the synth's own Compare has taken the changes out.
    pub fn compared_on_synth(&self) -> bool {
        self.edited.as_ref().is_some_and(|edited| edited.on_synth)
    }

    /// Goes on with the sound as it is heard, though Compare seemed to be on on
    /// the synth. The one with the changes is left for `take_lost`.
    pub fn drop_edited(&mut self) {
        self.lost.extend(self.copy());
        self.edited = None;
    }

    /// Notices the synth's own Compare being turned on or off, which it doesn't
    /// report, by `sound` as just read. Returns whether that explains what has
    /// changed in it.
    ///
    /// Seen with OS 1.4.2: while it is on, the edit buffer is a copy of the
    /// saved sound, and what is changed by knob or NRPN is changed in that. The
    /// copy keeps those changes for the next time; the sound being edited
    /// doesn't get them. Loading the saved sound again is reported, as the
    /// selection of a program.
    fn follow_compare(&mut self, sound: &Program) -> bool {
        if self.stale || self.name.as_deref() != Some(&sound.name()) {
            return false;
        }
        let heard = Saved::of(sound);
        let mut shown = self.snapshot();
        if let Some(edited) = &self.edited {
            if !edited.on_synth {
                return false;
            }
            if heard.distance(&edited.sound) < heard.distance(&shown) {
                self.compare_copy = Some(shown);
                self.disabled = self.edited.take().map(|e| e.disabled).unwrap_or_default();
            }
            return true;
        }
        // What was just changed here may not have been in the sound yet.
        let held = self.pattern.held()
            || self
                .touched
                .keys()
                .any(|&n| n < global::NRPN && self.held(n));
        if held || self.turned || !self.changed() || heard == shown {
            return false;
        }
        // Knobs may have been turned on the synth since Compare was turned on.
        let but_reported = |saved: &&Saved| {
            saved.patterns == heard.patterns
                && saved.values.len() == heard.values.len()
                && saved.values.iter().all(|(n, v)| {
                    let now = heard.values.get(n);
                    now == Some(v) || (self.reported.contains_key(n) && now == shown.values.get(n))
                })
        };
        let copies = [&self.saved, &self.compare_copy];
        let Some(saved) = copies.into_iter().flatten().find(but_reported) else {
            return false;
        };
        for (n, before) in &self.reported {
            if heard.values.get(n) != saved.values.get(n) {
                shown.values.insert(*n, *before);
            }
        }
        self.history.close();
        self.typing = None;
        self.edited = Some(Edited {
            sound: shown,
            disabled: std::mem::take(&mut self.disabled),
            on_synth: true,
        });
        true
    }

    /// Changes what differs in the sound to what it is in `to`.
    fn go_to(&mut self, to: &Saved, sent: &mut Vec<Sent>) {
        let now = Instant::now();
        let mut from = HashMap::new();
        for parameter in param::parameters() {
            for layer in [Layer::A, Layer::B] {
                let number = parameter.number_in(layer);
                let Some(&value) = to.values.get(&number) else {
                    continue;
                };
                if self.values.get(&number) == Some(&value) {
                    continue;
                }
                from.extend(self.pointing(number, now).map(|at| (number, at)));
                put(self, number, (value, parameter.to_wire(value)), sent);
            }
        }
        for (layer, pattern) in [Layer::A, Layer::B].into_iter().zip(&to.patterns) {
            if let Some(pattern) = pattern {
                self.pattern.set(layer, pattern.clone(), sent);
            }
        }
        self.glide = self.smooth.then_some(Glide { from, since: now });
    }

    /// The sound is stored, as in `stored`. What has been changed here since is
    /// still unsaved.
    pub fn mark_saved(&mut self, stored: &Program) {
        self.saved = Some(Saved::of(stored));
        self.turned = false;
    }

    /// Another program took over the edit buffer. The old one stays on the
    /// page, not to be changed, until the new one has been read.
    pub fn replaced(&mut self) {
        self.touched.retain(|&n, _| n >= global::NRPN);
        self.asked = false;
        self.stale = true;
        self.typing = None;
        self.pinned.clear();
        self.disabled.clear();
        self.history.forget_sound();
        self.set_aside();
    }

    /// Another program has been asked for. The page isn't to be changed from now
    /// on, and the sound isn't read until it has been `replaced`.
    pub fn leave(&mut self) {
        self.replaced();
        self.asked = true;
    }

    /// The sound couldn't be read.
    pub fn unread(&mut self) {
        if self.stale {
            self.drop_sound();
        }
    }

    pub fn is_stale(&self) -> bool {
        self.stale
    }

    /// Where a knob points at `now`: its value, or on the way to it.
    fn pointing(&self, number: u16, now: Instant) -> Option<f32> {
        let to = f32::from(*self.values.get(&number)?);
        let glide = self.glide.as_ref();
        let Some((&from, since)) = glide.and_then(|g| Some((g.from.get(&number)?, g.since))) else {
            return Some(to);
        };
        let time = now.saturating_duration_since(since).as_secs_f32() / GLIDE.as_secs_f32();
        // Fast at first, settling at the end.
        let part = 1.0 - (1.0 - time.min(1.0)).powi(3);
        Some(from + (to - from) * part)
    }

    /// A knob no longer glides once it is turned, here or on the synth.
    fn arrive(&mut self, number: u16) {
        if let Some(glide) = &mut self.glide {
            glide.from.remove(&number);
        }
    }

    /// Whether the sound should be read from the synth now: once, until it is
    /// forgotten or `read_again` is called.
    pub fn wants_sound(&mut self) -> bool {
        !std::mem::replace(&mut self.asked, true)
    }

    pub fn read_again(&mut self) {
        self.asked = false;
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Takes back the last change, or does it again, when the page is next
    /// shown.
    pub fn ask_step(&mut self, redo: bool) {
        self.asked_step = Some(redo);
    }

    /// How many modulations are disabled, and so at no amount in the sound.
    pub fn disabled(&self) -> usize {
        let off = |(number, _): &(&u16, &i16)| self.values.get(number) == Some(&0);
        self.disabled.iter().filter(off).count()
    }

    fn held(&self, number: u16) -> bool {
        self.touched
            .get(&number)
            .is_some_and(|t| t.elapsed() < HOLD)
    }

    /// Shows the values of the sound being edited on the synth.
    pub fn load(&mut self, sound: &Program) {
        self.follow_compare(sound);
        self.show_sound(sound);
    }

    fn show_sound(&mut self, sound: &Program) {
        self.reported.clear();
        let now = Instant::now();
        let mut glide = None;
        if std::mem::take(&mut self.stale) {
            // The pattern's view is chosen anew for another sound.
            self.pattern.forget();
            self.chosen.clear();
            if self.smooth {
                let from = self
                    .values
                    .keys()
                    .filter(|&&n| n < global::NRPN)
                    .filter_map(|&n| Some((n, self.pointing(n, now)?)))
                    .collect();
                glide = Some(Glide { from, since: now });
            }
        }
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
        if glide.is_some() {
            self.glide = glide;
        }
        self.name = Some(sound.name());
        self.name_b = sound.layer_b_name();
        self.pattern.load(sound);
        if self.saved.is_none() {
            self.saved = Some(self.snapshot());
        }
        self.base = Some(sound.clone());
    }

    /// How the two layers share the keyboard, if not as usual.
    pub fn split_mode(&self) -> Option<&'static str> {
        let number = param::find("split.mode").ok()?.number;
        match self.values.get(&number)? {
            1 => Some("Split"),
            2 => Some("Stack"),
            _ => None,
        }
    }

    /// Takes in the sound as read again while the page is shown. What the
    /// synth changed without saying so is brought up to date; if that is much
    /// of it, or the name, it is another sound, such as a basic patch.
    /// Returns whether it was another sound.
    pub fn polled(&mut self, sound: &Program) -> bool {
        if self.stale || self.name.is_none() {
            return false;
        }
        let compared = self.follow_compare(sound);
        let changed: BTreeSet<u16> = param::parameters()
            .iter()
            .flat_map(|p| [Layer::A, Layer::B].map(|layer| p.number_in(layer)))
            .filter(|&n| !self.held(n) && sound.value(n) != self.values.get(&n).copied())
            .collect();
        let another =
            self.name.as_deref() != Some(&sound.name()) || (changed.len() > ANOTHER && !compared);
        if another {
            self.replaced();
            // Nothing more to ask for.
            self.asked = true;
        } else if !compared {
            self.changed_on_synth(|n| changed.contains(&n));
            if let Some(edited) = &mut self.edited {
                let new = changed.iter().filter_map(|&n| Some((n, sound.value(n)?)));
                edited.sound.values.extend(new);
            }
        }
        self.show_sound(sound);
        another
    }

    /// A modulation changed on the synth isn't the one disabled here.
    fn changed_on_synth(&mut self, changed: impl Fn(u16) -> bool) {
        use p12_core::modulation::{End, paths};

        if self.disabled.is_empty() {
            return;
        }
        for (path, layer) in paths()
            .iter()
            .flat_map(|path| [(path, Layer::A), (path, Layer::B)])
        {
            let amount = path.amount.number_in(layer);
            let moved = [path.source, path.destination]
                .iter()
                .any(|end| matches!(end, End::Chosen(p) if changed(p.number_in(layer))));
            if moved || changed(amount) {
                self.disabled.remove(&amount);
            }
        }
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
            self.turned |= self.saved.is_none();
            if self.pattern.received(place, change.value)
                && let Some(edited) = self.edited.as_mut().filter(|e| !e.on_synth)
            {
                pattern::set_step(&mut edited.sound.patterns, place, change.value);
            }
            return;
        }
        let found = param::by_number(change.number)
            .map(|(parameter, _)| parameter)
            .or_else(|| global::by_number(change.number));
        let Some(parameter) = found else { return };
        self.turned |= self.saved.is_none() && change.number < global::NRPN;
        let held = self.held(change.number);
        if let Some(value) = parameter.from_wire(change.value).filter(|_| !held) {
            let before = self.values.insert(change.number, value);
            if before != Some(value) {
                if let Some(before) = before.filter(|_| change.number < global::NRPN) {
                    self.reported.entry(change.number).or_insert(before);
                }
                self.changed_on_synth(|n| n == change.number);
            }
            // Turned while comparing here, it stays as turned.
            if let Some(edited) = self.edited.as_mut().filter(|e| !e.on_synth)
                && change.number < global::NRPN
            {
                edited.sound.values.insert(change.number, value);
            }
            self.arrive(change.number);
        }
    }
}

/// The tab a parameter's knob is on.
fn section_of(parameter: &Parameter) -> Option<Section> {
    Section::ALL.into_iter().find(|section| {
        section.panels().iter().any(|(_, prefixes)| {
            prefixes
                .iter()
                .any(|prefix| parameter.name.starts_with(prefix.as_str()))
        })
    })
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
    // The Global settings aren't part of the sound compared.
    let comparing = controls.comparing();
    let ready = ready && (!comparing || controls.section == Section::Global);
    match &controls.glide {
        Some(glide) if glide.since.elapsed() < GLIDE => ui.ctx().request_repaint(),
        _ => controls.glide = None,
    }
    ui.spacing_mut().item_spacing.y = 8.0;
    controls.drawn = sources::Drawn::default();
    let asked = controls
        .asked_step
        .take()
        .or_else(|| step_key(ui, controls));
    if let Some(redo) = asked.filter(|_| ready && !controls.stale && !comparing) {
        step(controls, redo, &mut sent);
    }
    let dragged = sources::dragged(ui.ctx());
    let mut over = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for layer in [Layer::A, Layer::B] {
            if layer_button(ui, controls, layer, p).clicked() {
                controls.layer = Some(layer);
                controls.typing = None;
            }
        }
        ui.add_space(16.0);
        for section in Section::ALL {
            let on = controls.section == section;
            let text = RichText::new(section.title()).color(if on { p.on_accent } else { p.text });
            let mut response = ui.add(style::toggle(text, on, p));
            if section != Section::Global {
                if dragged.is_none() {
                    response = response.on_hover_text("Right-click to copy or paste all of it");
                }
                let free = ready && !comparing;
                parts::menu(&response, controls, Part::Tab(section), free, &mut sent);
            }
            controls.drawn.tabs.insert(section, response.rect);
            if dragged.is_some() && response.contains_pointer() {
                over = Some(section);
            }
            if response.clicked() {
                controls.section = section;
                controls.typing = None;
            }
        }
    });
    // A source held over a tab opens it, to be dropped there.
    controls.held_over = over.map(|section| match controls.held_over {
        Some((held, since)) if held == section => (held, since),
        _ => (section, Instant::now()),
    });
    if let Some((section, since)) = controls.held_over {
        if since.elapsed() >= HOVER {
            controls.section = section;
        }
        ui.ctx().request_repaint();
    }
    // The Global settings aren't part of the sound.
    if controls.section != Section::Global {
        egui::Panel::bottom("sources")
            .frame(egui::Frame::NONE)
            .show_separator_line(false)
            .show(ui, |ui| sources::bar(ui, controls, p, ready));
        settings(ui, controls, p, ready, &mut sent);
    }
    egui::ScrollArea::vertical()
        .id_salt(("controls", controls.section.title()))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let view = ui.clip_rect();
            controls.drawn.view = Some(view);
            // A source held near the top or bottom scrolls.
            const EDGE: f32 = 30.0;
            let by = ui
                .ctx()
                .pointer_interact_pos()
                .filter(|&at| dragged.is_some() && view.contains(at))
                .and_then(|at| {
                    if at.y < view.top() + EDGE {
                        Some(8.0)
                    } else {
                        (at.y > view.bottom() - EDGE).then_some(-8.0)
                    }
                });
            controls.at_edge = by.map(|_| controls.at_edge.unwrap_or_else(Instant::now));
            if let Some(by) = by {
                if controls
                    .at_edge
                    .is_some_and(|since| since.elapsed() >= LINGER)
                {
                    ui.scroll_with_delta(Vec2::new(0.0, by));
                }
                ui.ctx().request_repaint();
            }
            // Only for the page shown at the click.
            let reveal = std::mem::take(&mut controls.reveal);
            // The titles of the panels, and where they are.
            let mut titles = Vec::new();
            let knob = controls.reveal_knob.take();
            ui.add_enabled_ui(ready, |ui| {
                match controls.section {
                    Section::Matrix => return matrix(ui, controls, p, &mut sent),
                    Section::Pattern => return pattern::show(ui, controls, p, &mut sent),
                    Section::Global => return globals(ui, controls, p, &mut sent),
                    _ => {}
                }
                let opened = controls.opened.and_then(|source| {
                    let (section, title, _) = sources::settings(source)?;
                    (section == controls.section).then(|| (title, sources::colour(source, p)))
                });
                let section = controls.section;
                let four = if section.has_four() { 4 } else { 0 };
                let panels = section.panels();
                let mut contents: Vec<_> = panels.iter().map(|(_, pre)| columns(pre)).collect();
                align(&mut contents[..four]);
                let widths: Vec<f32> = contents
                    .iter()
                    .enumerate()
                    .map(|(i, columns)| panel_width(columns, i < four))
                    .collect();
                let mut first = 0;
                for row in rows(&widths, four, ui.available_width()) {
                    beside(ui, &row, |ui, i| {
                        let i = first + i;
                        let (title, prefixes) = &panels[i];
                        let edge = opened.as_ref().filter(|(t, _)| t == title);
                        let shown = edged_panel(ui, p, edge.map(|&(_, colour)| colour), |ui| {
                            let text = style::panel_title(title, p);
                            if i >= four {
                                titles.push((i, ui.label(text).rect));
                                cells(ui, controls, &contents[i], p, &mut sent);
                                return;
                            }
                            ui.horizontal_top(|ui| {
                                ui.spacing_mut().item_spacing.x = CELL_GAP;
                                let size = Vec2::new(SIDE_TITLE, CELL.y);
                                let (space, _) = ui.allocate_exact_size(size, Sense::hover());
                                let mut label = egui::Label::new(text);
                                if title.ends_with(|c: char| c.is_ascii_digit()) {
                                    // On one line, if need be a little into the space
                                    // beside the first knob.
                                    label = label.extend();
                                }
                                let title = ui
                                    .new_child(
                                        egui::UiBuilder::new()
                                            .max_rect(space)
                                            .layout(Layout::top_down(Align::Min)),
                                    )
                                    .add(label);
                                titles.push((i, title.rect));
                                cells(ui, controls, &contents[i], p, &mut sent);
                            });
                        });
                        let has_knob =
                            knob.is_some_and(|n| in_panel(prefixes).any(|q| q.number == n));
                        if has_knob || (reveal && edge.is_some()) {
                            shown.scroll_to_me(None);
                        }
                    });
                    first += row.len();
                }
            });
            // Also while the panels are greyed: they can still be copied.
            for (i, rect) in titles {
                let part = Part::Panel(controls.section, i);
                title_menu(ui, controls, rect, part, ready, &mut sent);
            }
        });
    sources::cables(ui, controls, p, ready, &mut sent);
    sources::notice(ui, controls, p);
    sources::say_keys(ui, controls, p);
    // Everything changed while the button is down is one step.
    if !ui.input(|i| i.pointer.any_down()) {
        controls.history.close();
    }
    // Nothing made from the previous sound is sent to the new one.
    if controls.stale {
        sent.retain(|s| matches!(s, Sent::Parameter(number, _) if *number >= global::NRPN));
    }
    sent
}

/// What a click on a panel's title at `rect` does.
fn title_menu(
    ui: &Ui,
    controls: &mut Controls,
    rect: Rect,
    part: Part,
    ready: bool,
    sent: &mut Vec<Sent>,
) {
    let id = ui.scope_id().with(("title", part));
    let title = ui
        .interact(rect, id, Sense::click())
        .on_hover_text("Right-click to copy or paste");
    parts::menu(&title, controls, part, ready, sent);
}

/// The button that shows a layer, with the layer's name. Always as wide, so
/// that the tabs after it stay put.
fn layer_button(ui: &mut Ui, controls: &Controls, layer: Layer, p: &Palette) -> egui::Response {
    let on = controls.layer() == layer;
    let letter = match layer {
        Layer::A => "A",
        Layer::B => "B",
    };
    let name = match layer {
        Layer::A => controls.name.as_deref().unwrap_or_default(),
        Layer::B => &controls.name_b,
    };
    let ink = if on { p.on_accent } else { p.text };
    let size = Vec2::new(LAYER_BUTTON, ui.spacing().interact_size.y);
    let button = if name.is_empty() {
        style::toggle(RichText::new(format!("Layer {letter}")).color(ink), on, p)
    } else {
        let quiet = if on { p.on_accent } else { p.muted };
        // One text, as egui adds the gaps between several to the width.
        let mut text = egui::text::LayoutJob::default();
        let bold = egui::TextFormat::simple(style::bold(style::BODY), ink);
        text.append(letter, 0.0, bold);
        let small = egui::TextFormat::simple(style::body(style::SMALL), quiet);
        text.append(name, 8.0, small);
        let button = egui::Button::new(text);
        if on {
            button.fill(p.accent).stroke(Stroke::new(1.0, p.accent))
        } else {
            button
        }
    };
    let response = ui
        .allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.add(button.truncate().min_size(size))
        })
        .inner;
    response.on_hover_text(if name.is_empty() {
        format!("Show Layer {letter}")
    } else {
        format!("Show Layer {letter}: {name}")
    })
}

/// The settings of the LFO or envelope clicked in the bar, above it: its knobs,
/// unless the tab shown has them already, and an envelope's picture.
fn settings(ui: &mut Ui, controls: &mut Controls, p: &Palette, ready: bool, sent: &mut Vec<Sent>) {
    // None for an LFO on its own tab, which shows it already.
    let wanted = controls.opened.filter(|&source| {
        sources::settings(source).is_some_and(|(section, ..)| {
            section == Section::Envelopes || section != controls.section
        })
    });
    if wanted.is_some() {
        controls.drawer.source = wanted;
    }
    // It slides open and shut; another tab has it as it is at once.
    let same_tab = controls.drawer.section.replace(controls.section) == Some(controls.section);
    let time = if same_tab { SLIDE } else { 0.0 };
    let id = Id::unique("opened settings");
    let open = ui.ctx().animate_bool_with_time_and_easing(
        id,
        wanted.is_some(),
        time,
        egui::emath::easing::cubic_out,
    );
    let Some(source) = controls.drawer.source.filter(|_| open > 0.0) else {
        return;
    };
    let Some((section, title, prefixes)) = sources::settings(source) else {
        return;
    };
    let envelope = section == Section::Envelopes;
    let knobs = section != controls.section;
    // Its height isn't known before it has been drawn once; an LFO's and an
    // envelope's differ, and one gives way to the other smoothly.
    let measured = controls.drawer.height;
    let full = if measured > 0.0 {
        ui.ctx()
            .animate_value_with_time(id.with("height"), measured, time)
    } else {
        0.0
    };
    // Over the tab with the knobs, the page follows as this takes room from it,
    // so that their panel isn't left behind the picture.
    let moving = !same_tab || open < 1.0 || full != measured;
    if !knobs && (moving || controls.drawer.moving) {
        controls.reveal = true;
    }
    controls.drawer.moving = moving;
    let before = controls.drawn.knobs.len();
    egui::Panel::bottom("opened")
        .frame(egui::Frame::NONE)
        .show_separator_line(false)
        .resizable(false)
        .exact_size(full * open)
        .show(ui, |ui| {
            let size = Vec2::new(ui.available_width(), full * open);
            let (space, _) = ui.allocate_exact_size(size, Sense::hover());
            // Drawn whole from the top of the space, and cut off at its bottom.
            let whole = Rect::from_min_size(space.min, Vec2::new(space.width(), 2000.0));
            let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(whole));
            inside.set_clip_rect(space.intersect(ui.clip_rect()));
            let edge = sources::colour(source, p);
            edged_panel(&mut inside, p, Some(edge), |ui| {
                ui.horizontal(|ui| {
                    let rect = ui.label(style::panel_title(&title, p)).rect;
                    if let Some(at) = section.panels().iter().position(|(t, _)| *t == title) {
                        let part = Part::Panel(section, at);
                        title_menu(ui, controls, rect, part, ready, sent);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text("Close").clicked() {
                            controls.opened = None;
                        }
                    });
                });
                ui.add_enabled_ui(ready, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(CELL_GAP, 6.0);
                        if knobs {
                            for column in columns(&prefixes) {
                                column_cell(ui, controls, &column, p, sent);
                            }
                        }
                        if envelope {
                            let width = if knobs { 340.0 } else { 520.0 };
                            let colour = sources::colour(source, p);
                            let prefix = &prefixes[0];
                            let rect = envelope::show(ui, controls, prefix, colour, width, p, sent);
                            controls.drawn.graph = Some(rect);
                        }
                    });
                });
            });
            controls.drawer.height = inside.min_rect().height() + SETTINGS_GAP;
            let bottom = (space.max.y - SETTINGS_GAP).max(space.min.y);
            controls.drawn.settings = Some(space.with_max_y(bottom));
        });
    if controls.drawer.height != measured {
        controls.drawer.moving = true;
        ui.ctx().request_repaint();
    }
    // No cables to knobs not yet slid into sight.
    let mut inside = controls.drawn.knobs.split_off(before);
    if let Some(shown) = controls.drawn.settings {
        inside.retain(|jack| shown.contains(jack.centre));
    }
    for jack in &mut inside {
        jack.fixed = true;
    }
    controls.drawn.knobs.append(&mut inside);
}

/// A framed box across the page.
fn panel(ui: &mut Ui, p: &Palette, content: impl FnOnce(&mut Ui)) {
    edged_panel(ui, p, None, content);
}

/// A panel, outlined in a source's colour if it has that source's settings.
fn edged_panel(
    ui: &mut Ui,
    p: &Palette,
    edge: Option<Color32>,
    content: impl FnOnce(&mut Ui),
) -> egui::Response {
    style::panel(ui, p, edge, PANEL_MARGIN, |ui| {
        ui.set_width(ui.available_width());
        content(ui);
    })
    .response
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
            ui.label(style::panel_title(title, p))
                .on_hover_text(
                    "These are the synth's own settings: they change at once and stay changed. \
                     The greyed ones could cut the app off from the synth; change them on its panel.",
                );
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
}

/// The mod matrix as a table: source, amount and destination for each slot.
/// In two halves side by side, if they fit.
fn matrix(ui: &mut Ui, controls: &mut Controls, p: &Palette, sent: &mut Vec<Sent>) {
    let slots = Section::Matrix.panels();
    let available = ui.available_width();
    if available < 2.0 * MATRIX_WIDTH + PANEL_GAP {
        matrix_slots(ui, controls, &slots, p, sent);
        return;
    }
    let (first, second) = slots.split_at(slots.len() / 2);
    let half = (available - PANEL_GAP) / 2.0;
    beside(ui, &[half, half], |ui, i| {
        matrix_slots(ui, controls, [first, second][i], p, sent);
    });
}

/// Some of its slots: their numbers, and the start of their parameters' names.
fn matrix_slots(
    ui: &mut Ui,
    controls: &mut Controls,
    slots: &[(String, Vec<String>)],
    p: &Palette,
    sent: &mut Vec<Sent>,
) {
    panel(ui, p, |ui| {
        egui::Grid::new(("matrix", &slots[0].0))
            .num_columns(4)
            .spacing([16.0, 4.0])
            .show(ui, |ui| {
                for heading in ["Slot", "Source", "Amount", "Destination"] {
                    ui.label(RichText::new(heading).font(style::bold(style::TABLE)));
                }
                ui.end_row();
                for (slot, prefixes) in slots {
                    ui.label(style::muted(slot, p));
                    // Source, amount and destination, in the table's order.
                    for parameter in in_panel(prefixes) {
                        if parameter.values.is_empty() {
                            // As high as the knob from the start: a lower row would be
                            // centred as such and grow down, out of line with the lists.
                            let size = Vec2::new(122.0, 28.0 + SMALL_RING);
                            let layout = Layout::left_to_right(Align::Center);
                            ui.allocate_ui_with_layout(size, layout, |ui| {
                                let text = dial(ui, controls, parameter, p, 28.0, sent);
                                // Wide enough for a source's name, so the columns stay put.
                                let layout = Layout::left_to_right(Align::Center);
                                ui.allocate_ui_with_layout(Vec2::new(72.0, 18.0), layout, |ui| {
                                    ui.set_min_width(72.0);
                                    readout(ui, controls, parameter, text, p, sent);
                                });
                            });
                        } else {
                            let value = value_of(controls, parameter);
                            let new = list(ui, parameter, value, 180.0, p);
                            change(controls, parameter, new, sent);
                        }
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

fn pointing_of(controls: &Controls, parameter: &Parameter) -> Option<f32> {
    controls.pointing(parameter.number_in(controls.layer()), Instant::now())
}

fn value_text(parameter: &Parameter, value: Option<i16>) -> String {
    value.map_or_else(|| "–".into(), |v| shown(&parameter.describe(v)))
}

/// Records a new value and queues it for sending.
fn change(controls: &mut Controls, parameter: &Parameter, new: Option<i16>, sent: &mut Vec<Sent>) {
    let Some(new) = new else { return };
    let number = parameter.number_in(controls.layer());
    if (controls.stale || controls.comparing()) && number < global::NRPN {
        return;
    }
    controls.arrive(number);
    let old = controls.values.get(&number).copied();
    if old == Some(new) {
        return;
    }
    let wire = parameter.to_wire(new);
    if let Some(old) = old {
        controls.history.record(Edit::Value {
            number,
            from: (old, parameter.to_wire(old)),
            to: (new, wire),
        });
    }
    put(controls, number, (new, wire), sent);
    enable_moved(controls, number, new);
}

/// Sets a value as shown and queues it as sent.
fn put(controls: &mut Controls, number: u16, (value, wire): (i16, u16), sent: &mut Vec<Sent>) {
    controls.arrive(number);
    controls.values.insert(number, value);
    controls.touched.insert(number, Instant::now());
    sent.push(Sent::Parameter(number, wire));
}

/// Notes the amount a disabled modulation gets back, or that it isn't one.
fn set_disabled(controls: &mut Controls, number: u16, to: Option<i16>) {
    let from = match to {
        Some(amount) => controls.disabled.insert(number, amount),
        None => controls.disabled.remove(&number),
    };
    if from != to {
        controls.history.record(Edit::Disabled { number, from, to });
    }
}

/// A modulation turned up again, or given another source or destination, is no
/// longer the one that was disabled.
fn enable_moved(controls: &mut Controls, number: u16, new: i16) {
    use p12_core::modulation::{End, paths};

    if controls.disabled.is_empty() {
        return;
    }
    let layer = controls.layer();
    for path in paths() {
        let amount = path.amount.number_in(layer);
        let moved = [path.source, path.destination]
            .iter()
            .any(|end| matches!(end, End::Chosen(p) if p.number_in(layer) == number));
        if moved || (amount == number && new != 0) {
            set_disabled(controls, amount, None);
        }
    }
}

/// Ctrl+Z, or with Shift or as Ctrl+Y the other way: whether it is redo.
fn step_key(ui: &Ui, controls: &Controls) -> Option<bool> {
    // A text field or a dialog has its own use for them.
    let elsewhere = ui
        .ctx()
        .memory(|m| m.focused().is_some() || m.top_modal_layer().is_some());
    if elsewhere || controls.typing.is_some() {
        return None;
    }
    ui.input_mut(|i| {
        let command = Modifiers::COMMAND;
        // With Shift first: plain Ctrl+Z also matches it.
        if i.consume_key(command | Modifiers::SHIFT, Key::Z) || i.consume_key(command, Key::Y) {
            Some(true)
        } else {
            i.consume_key(command, Key::Z).then_some(false)
        }
    })
}

/// Takes back the last step, or does again the one last taken back.
fn step(controls: &mut Controls, redo: bool, sent: &mut Vec<Sent>) {
    let edits = if redo {
        controls.history.redo()
    } else {
        controls.history.undo()
    };
    let Some(mut edits) = edits else { return };
    controls.stepped = true;
    if !redo {
        edits.reverse();
    }
    for edit in edits {
        match edit {
            Edit::Value { number, from, to } => {
                put(controls, number, if redo { to } else { from }, sent);
            }
            Edit::Pattern { layer, from, to } => {
                let pattern = if redo { to } else { from };
                controls.pattern.set(layer, pattern, sent);
            }
            Edit::Disabled { number, from, to } => {
                match if redo { to } else { from } {
                    Some(amount) => controls.disabled.insert(number, amount),
                    None => controls.disabled.remove(&number),
                };
            }
            Edit::Cables(deleted) => controls.restored = (!redo).then_some(deleted),
        }
    }
}

/// The columns of a panel, on as many rows as they need.
fn cells(
    ui: &mut Ui,
    controls: &mut Controls,
    columns: &[Column],
    p: &Palette,
    sent: &mut Vec<Sent>,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(CELL_GAP, 6.0);
        for column in columns {
            column_cell(ui, controls, column, p, sent);
        }
    });
}

/// What is in a column.
fn column_cell(
    ui: &mut Ui,
    controls: &mut Controls,
    column: &Column,
    p: &Palette,
    sent: &mut Vec<Sent>,
) {
    if let [knob] = column.parameters[..]
        && is_knob(knob)
    {
        cell(ui, controls, knob, p, sent);
        return;
    }
    let size = Vec2::new(column.width, CELL.y);
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Center), |ui| {
        ui.set_min_size(size);
        ui.spacing_mut().item_spacing.y = 0.0;
        let half = Vec2::new(size.x, size.y / 2.0);
        for &parameter in &column.parameters {
            sized_cell(ui, controls, parameter, (half, 1.0), p, sent);
        }
    });
}

/// One parameter with its name: a switch, a list or a knob.
fn cell(
    ui: &mut Ui,
    controls: &mut Controls,
    parameter: &'static Parameter,
    p: &Palette,
    sent: &mut Vec<Sent>,
) {
    sized_cell(
        ui,
        controls,
        parameter,
        (cell_size(parameter), 8.0),
        p,
        sent,
    );
}

/// The same, this big, with this much room between the name and a switch or list.
fn sized_cell(
    ui: &mut Ui,
    controls: &mut Controls,
    parameter: &'static Parameter,
    (size, gap): (Vec2, f32),
    p: &Palette,
    sent: &mut Vec<Sent>,
) {
    let value = value_of(controls, parameter);
    let is_switch = parameter.values == ["off", "on"];
    let layout = Layout::top_down(Align::Center);
    let new = ui
        .allocate_ui_with_layout(size, layout, |ui| {
            ui.set_min_size(size);
            if parameter.number >= global::NRPN && global::cuts_connection(parameter) {
                ui.disable();
            }
            if sources::dragged(ui.ctx()).is_some()
                && p12_core::modulation::destinations(parameter).is_empty()
            {
                ui.multiply_opacity(0.3);
            }
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(style::muted(label(parameter), p).size(style::SMALL));
            if is_switch {
                ui.add_space(gap);
                let on = value == Some(1);
                let text = match value {
                    Some(1) => RichText::new("On").color(style::title_colour(p)),
                    Some(_) => RichText::new("Off").color(p.text),
                    None => RichText::new("–").color(p.muted),
                };
                // As wide on as off.
                let button = egui::Button::new(text).min_size(Vec2::new(46.0, 0.0));
                let mut clicked = false;
                style::field(ui, on, p, |ui| {
                    let response = ui.add(button);
                    clicked = response.clicked();
                    response
                });
                clicked.then_some(i16::from(!on))
            } else if parameter.values.is_empty() {
                let text = dial(ui, controls, parameter, p, KNOB, sent);
                readout(ui, controls, parameter, text.size(style::SMALL), p, sent);
                None
            } else {
                ui.add_space(gap);
                list(ui, parameter, value, size.x - 10.0, p)
            }
        })
        .inner;
    change(controls, parameter, new, sent);
}

/// A drop-down of a parameter's named values. Returns the one chosen.
fn list(
    ui: &mut Ui,
    parameter: &Parameter,
    value: Option<i16>,
    width: f32,
    p: &Palette,
) -> Option<i16> {
    let mut chosen = None;
    style::field(ui, false, p, |ui| {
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
            })
            .response
    });
    chosen
}

/// Sets a parameter to the number typed, kept within its range. Anything else
/// leaves it as it was.
fn typed(controls: &mut Controls, parameter: &Parameter, text: &str, sent: &mut Vec<Sent>) {
    let Ok(number) = text.trim().parse::<i32>() else {
        return;
    };
    let within = number.clamp(parameter.min.into(), parameter.max.into()) as i16;
    change(controls, parameter, Some(within), sent);
}

/// The text by a knob. A click on it lets a value be typed, taken on Enter or
/// on leaving the field; Esc gives up.
fn readout(
    ui: &mut Ui,
    controls: &mut Controls,
    parameter: &Parameter,
    text: RichText,
    p: &Palette,
    sent: &mut Vec<Sent>,
) {
    let number = parameter.number_in(controls.layer());
    let Some((_, mut entry)) = controls.typing.clone().filter(|(n, _)| *n == number) else {
        let label = egui::Label::new(text).truncate().sense(Sense::click());
        let response = ui.add(label).on_hover_text("Click to type a value.");
        if response.clicked() {
            controls.typing = Some((number, String::new()));
        }
        return;
    };
    let now = value_text(parameter, value_of(controls, parameter));
    // As high as the text it stands in for, so that nothing moves.
    let field = egui::TextEdit::singleline(&mut entry)
        .font(style::body(style::SMALL))
        .hint_text(now)
        .char_limit(5)
        .desired_width(36.0)
        // The frame's line would otherwise add a point above and below.
        .margin(egui::Margin::symmetric(4, -1));
    let response = ui
        .scope(|ui| {
            // Text fields are otherwise as high as a button.
            ui.spacing_mut().interact_size.y = 0.0;
            ui.add(field)
        })
        .inner;
    style::focus_ring(ui, &response, p);
    if response.lost_focus() {
        if !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            typed(controls, parameter, &entry, sent);
        }
        controls.typing = None;
    } else {
        response.request_focus();
        controls.typing = Some((number, entry));
    }
}

/// A parameter's knob with its modulation ring and menu. Records what is
/// turned, and returns the text to show by it: the value, or the modulation
/// while the ring is pointed at.
fn dial(
    ui: &mut Ui,
    controls: &mut Controls,
    parameter: &'static Parameter,
    p: &Palette,
    size: f32,
    sent: &mut Vec<Sent>,
) -> RichText {
    let value = value_of(controls, parameter);
    let at = pointing_of(controls, parameter);
    let list = modulation::on(controls, parameter);
    let now = modulation::active(controls, parameter, &list).map(|i| &list[i]);
    let amount = now.map(|m| {
        let amount = p12_core::modulation::paths()[m.path].amount;
        (m, amount)
    });
    let ring = amount.map(|(m, amount)| Ring {
        value: m.amount.unwrap_or(0),
        at: pointing_of(controls, amount).unwrap_or(0.0),
        range: (amount.min, amount.max),
        colour: sources::colour(m.source, p),
        off: m.off,
        // Set back when another source is being looked at.
        faded: controls.focus.is_some_and(|source| source != m.source),
        others: list
            .iter()
            .filter(|other| other.path != m.path)
            .map(|other| sources::colour(other.source, p))
            .collect(),
    });
    let can = !p12_core::modulation::destinations(parameter).is_empty();
    let turned = knob(ui, parameter, value, at, (can, ring), p, size);

    if can {
        let response = &turned.response;
        let rect = response.rect;
        controls.drawn.knobs.push(sources::Jack {
            parameter,
            at: Pos2::new(rect.center().x, rect.center().y + size / 2.0),
            centre: rect.center(),
            radius: size / 2.0 + 9.0,
            fixed: false,
        });
        if response.contains_pointer() {
            controls.drawn.hovered_knob = Some(parameter.number);
        }
        // While a source is dragged, the knobs that can take it light up.
        if let Some(source) = sources::dragged(ui.ctx())
            && ui.is_enabled()
        {
            let colour = sources::colour(source, p);
            let radius = size / 2.0 + 9.0;
            if response.contains_pointer() {
                let fill = colour.gamma_multiply(0.25);
                ui.painter().circle_filled(rect.center(), radius, fill);
            }
            ui.painter()
                .circle_stroke(rect.center(), radius, Stroke::new(1.5, colour));
            if let Some(source) = response.dnd_release_payload::<sources::Dragged>() {
                sources::dropped(controls, parameter, rect.center(), source.0, sent);
            }
        }
    }

    change(controls, parameter, turned.value, sent);
    if let (Some((modulation, amount)), Some(new)) = (amount, turned.amount) {
        // So that it stays on the knob at no amount.
        let key = parameter.number_in(controls.layer());
        controls.chosen.insert(key, modulation.path);
        change(controls, amount, Some(new), sent);
    }

    let mut tip = format!(
        "{}: {}. Drag up or down; Shift for fine steps.",
        parameter.name,
        parameter.range()
    );
    for modulation in &list {
        tip.push('\n');
        tip.push_str(&modulation::line(modulation, parameter));
    }
    if now.is_some() {
        tip.push_str("\nDrag the ring, or Ctrl-drag the knob, to set the amount.");
    }
    if can {
        tip.push_str("\nRight-click to modulate.");
        Popup::context_menu(&turned.response)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let title = label(parameter);
                modulation::menu(ui, controls, parameter, &title, p, sent);
            });
    }
    turned.response.on_hover_text(tip);

    match now.filter(|_| turned.on_ring) {
        Some(m) => {
            let amount = turned.amount.or(m.amount);
            let amount = match m.off.filter(|_| turned.amount.is_none()) {
                Some(_) => "off".into(),
                None => modulation::signed(amount),
            };
            let text = format!("{} {amount}", modulation::short_name(m.source));
            RichText::new(text).color(sources::colour(m.source, p))
        }
        None => {
            let shown = turned.value.or(at.map(|v| v.round() as i16));
            RichText::new(value_text(parameter, shown))
        }
    }
}

/// The modulation a knob's ring shows and sets.
struct Ring {
    value: i16,
    /// Where it is drawn, which differs while it moves to a new sound's.
    at: f32,
    range: (i16, i16),
    /// The source's.
    colour: Color32,
    /// The amount it gets back, if disabled.
    off: Option<i16>,
    faded: bool,
    /// The colours of the others that modulate the knob.
    others: Vec<Color32>,
}

struct Turned {
    value: Option<i16>,
    amount: Option<i16>,
    /// The ring is pointed at or being turned.
    on_ring: bool,
    response: egui::Response,
}

/// Follows a vertical drag over a range, keeping the position between frames.
fn dragged(ui: &Ui, id: Id, delta: f32, (min, max): (f32, f32)) -> i16 {
    let travel = if ui.input(|i| i.modifiers.shift) {
        FINE_TRAVEL
    } else {
        TRAVEL
    };
    let turned = -delta * (max - min) / travel;
    let at = ui.data_mut(|d| {
        let at = d.get_temp_mut_or(id, 0.0f32);
        *at = (*at + turned).clamp(min, max);
        *at
    });
    at.round() as i16
}

/// A knob, turned by dragging up and down (Shift for fine steps). Those that go
/// both ways return to 0 on a double click. It is drawn pointing `at`, which
/// differs from `value` while it moves there. A knob that `can` be modulated
/// has a track around it, and its ring, turned like the knob, shows an amount
/// from the top: clockwise more, anticlockwise less than none.
fn knob(
    ui: &mut Ui,
    parameter: &Parameter,
    value: Option<i16>,
    at: Option<f32>,
    (can, ring): (bool, Option<Ring>),
    p: &Palette,
    size: f32,
) -> Turned {
    let small = size < KNOB;
    let space = Vec2::splat(size + if small { SMALL_RING } else { RING });
    let (rect, response) = ui.allocate_exact_size(space, Sense::click_and_drag());
    let centre = rect.center();
    let (min, max) = (f32::from(parameter.min), f32::from(parameter.max));
    let both_ways = parameter.min < 0;
    let start = Id::unique(("knob", response.id));
    let ringed = start.with("ring");
    let outside = |at: Pos2| ring.is_some() && at.distance(centre) > size / 2.0 - 2.0;
    // With Ctrl (Cmd on a Mac) the whole knob stands for its ring.
    let ctrl = ui.input(|i| i.modifiers.command);
    let mut new = None;
    let mut amount = None;

    // The buttons other than the primary one open the menu.
    if response.drag_started_by(PointerButton::Primary) {
        let press = ui.input(|i| i.pointer.press_origin());
        let on_ring = ring.is_some() && (ctrl || press.is_some_and(outside));
        // Ctrl asks for the amount, so without one the value is left alone.
        let idle = ctrl && can && ring.is_none();
        let from = match &ring {
            Some(ring) if on_ring => ring.value,
            // A value not read yet is taken as zero.
            _ => value.unwrap_or(0),
        };
        ui.data_mut(|d| {
            d.insert_temp(start, f32::from(from));
            d.insert_temp(ringed, on_ring);
            d.insert_temp(start.with("idle"), idle);
        });
    }
    let turning = response.dragged_by(PointerButton::Primary);
    let on_ring = if turning {
        ui.data(|d| d.get_temp::<bool>(ringed).unwrap_or(false))
    } else {
        response
            .hover_pos()
            .is_some_and(|at| outside(at) || (ctrl && ring.is_some()))
    };
    let idle = ui.data(|d| d.get_temp::<bool>(start.with("idle")).unwrap_or(false));
    if turning && !idle {
        let delta = response.drag_delta().y;
        match &ring {
            Some(ring) if on_ring => {
                let range = (f32::from(ring.range.0), f32::from(ring.range.1));
                let rounded = dragged(ui, start, delta, range);
                amount = (rounded != ring.value).then_some(rounded);
            }
            _ => {
                let rounded = dragged(ui, start, delta, (min, max));
                new = (value != Some(rounded)).then_some(rounded);
            }
        }
    }
    if response.double_clicked() {
        match response.interact_pointer_pos() {
            Some(at) if outside(at) => amount = Some(0),
            _ if both_ways => new = Some(0),
            _ => {}
        }
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let radius = size / 2.0 - 3.0;
        let around = size / 2.0 + if small { 4.0 } else { 5.0 };
        // Three quarters of a turn, open at the bottom.
        let angle = |v: f32| PI * 0.75 + PI * 1.5 * (v - min) / (max - min);
        let point = |a: f32, r: f32| Pos2::new(centre.x + r * a.cos(), centre.y + r * a.sin());
        let arc = |from: f32, to: f32, radius: f32, stroke: Stroke| {
            let steps = ((to - from).abs() / 0.12).ceil().max(1.0) as usize;
            let points = (0..=steps)
                .map(|i| point(from + (to - from) * i as f32 / steps as f32, radius))
                .collect();
            Shape::line(points, stroke)
        };
        let hovered = response.hovered() || turning;
        let rim = if hovered && !on_ring {
            p.accent
        } else {
            p.border
        };
        style::cap(ui, centre, radius - 4.5, p);
        painter.add(arc(angle(min), angle(max), radius, Stroke::new(2.0, rim)));
        if let Some(v) = new.map(f32::from).or(at) {
            let from = if both_ways { angle(0.0) } else { angle(min) };
            let to = angle(v);
            painter.add(arc(from, to, radius, Stroke::new(2.5, p.accent)));
            painter.line_segment(
                [point(to, (radius - 5.5) * 0.25), point(to, radius - 5.5)],
                Stroke::new(2.0, p.text),
            );
        }
        if can {
            // A thin track says it can be modulated; a wide one that it is.
            let (width, track) = match (&ring, on_ring) {
                (Some(_), true) => (BAND, p.hover),
                (Some(_), false) => (BAND, p.surface_2),
                (None, _) => (1.0, p.border),
            };
            painter.add(arc(PI * 0.75, PI * 2.25, around, Stroke::new(width, track)));
        }
        if let Some(ring) = &ring {
            let colour = ring
                .colour
                .gamma_multiply(if ring.faded { 0.3 } else { 1.0 });
            let top = PI * 1.5;
            let to = top + PI * 0.75 * amount.map_or(ring.at, f32::from) / FULL_AMOUNT;
            painter.add(arc(top, to, around, Stroke::new(BAND, colour)));
            // Dots up to where a disabled one comes back to.
            if let Some(off) = ring.off.filter(|_| amount.is_none()) {
                let turn = PI * 0.75 * f32::from(off) / FULL_AMOUNT;
                let dots = (turn.abs() * around / 5.0).round().max(1.0) as usize;
                for i in 1..=dots {
                    let at = top + turn * i as f32 / dots as f32;
                    painter.circle_filled(point(at, around), 1.5, colour);
                }
            }
            let grip = if on_ring { 4.5 } else { 3.5 };
            painter.circle_filled(point(to, around), grip, colour);
            // A dot in the gap below for each of the others.
            let shown = ring.others.len().min(5);
            for (i, &colour) in ring.others.iter().take(shown).enumerate() {
                let across = (i as f32 - (shown - 1) as f32 / 2.0) * 6.0;
                let below = Pos2::new(centre.x + across, centre.y + around - 2.0);
                painter.circle_filled(below, 2.0, colour);
            }
        }
    }
    Turned {
        value: new,
        amount,
        on_ring,
        response,
    }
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
                columns(&prefixes)
                    .into_iter()
                    .flat_map(|column| column.parameters)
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
    fn switches_and_lists_share_columns() {
        let names = |prefix: &str| -> Vec<Vec<&str>> {
            columns(&[prefix.to_string()])
                .iter()
                .map(|c| c.parameters.iter().map(|p| p.name.as_str()).collect())
                .collect()
        };
        let oscillator = names("osc1.");
        assert_eq!(oscillator.len(), 11);
        assert_eq!(oscillator[3], ["osc1.shape", "osc1.wave-reset"]);
        assert_eq!(names("lpf.").last().unwrap(), &["lpf.poles"]);
        assert!(names("lfo1.").iter().all(|column| column.len() <= 2));
    }

    #[test]
    fn rows_are_filled_with_the_panels_that_fit() {
        assert_eq!(rows(&[100.0, 200.0], 0, 308.0), [vec![100.0, 200.0]]);
        assert_eq!(rows(&[100.0, 200.0], 0, 328.0), [vec![110.0, 210.0]]);
        assert_eq!(rows(&[100.0, 200.0], 0, 300.0), [vec![300.0], vec![300.0]]);
        // Four alike are never three and one.
        let alike = [90.0, 100.0, 100.0, 100.0, 50.0];
        let across =
            |available| -> Vec<usize> { rows(&alike, 4, available).iter().map(Vec::len).collect() };
        assert_eq!(across(424.0), [4, 1]);
        assert_eq!(across(423.0), [2, 2, 1]);
        assert_eq!(across(207.0), [1, 1, 1, 1, 1]);
    }

    /// In a window of 1280 × 820 points, and side by side in a large one.
    #[test]
    fn the_knobs_are_in_view_without_scrolling() {
        let palette = Palette::built_in("system", true).expect("built-in theme");
        for (size, across) in [((1248.0, 650.0), 1), ((2000.0, 950.0), 2)] {
            let ctx = egui::Context::default();
            ctx.set_fonts(style::fonts(crate::settings::Font::Fira, None, false));
            style::apply(&ctx, &palette);
            let mut controls = Controls::default();
            controls.load(&Program::from_bytes(&[0; 1024]).unwrap());
            let tabs = [
                (Section::Oscillators, "osc", 1),
                (Section::Lfos, "lfo", across),
                (Section::Delay, "delay", across),
                (Section::Envelopes, "", 0),
                (Section::Filter, "", 0),
            ];
            for (section, prefix, across) in tabs {
                controls.section = section;
                for _ in 0..3 {
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size.into())),
                        ..Default::default()
                    };
                    let mut output = ctx.run_ui(input, |ui| {
                        show(ui, &mut controls, &palette, true);
                    });
                    output.textures_delta.clear();
                }
                let view = controls.drawn.view.unwrap();
                let centre = |name: &str| {
                    let mut knobs = controls.drawn.knobs.iter();
                    knobs.find(|j| j.parameter.name == name).unwrap().centre
                };
                for jack in &controls.drawn.knobs {
                    let name = &jack.parameter.name;
                    let shared = ["osc.", "sub.", "glide.", "pitchbend."];
                    if size.0 > 1300.0 || !shared.iter().any(|s| name.starts_with(s)) {
                        let knob = Rect::from_center_size(jack.centre, Vec2::splat(KNOB + RING));
                        assert!(view.contains_rect(knob), "{name} at {size:?}");
                    }
                }
                if across > 0 {
                    let knob = if section == Section::Oscillators {
                        "fm"
                    } else {
                        "amount"
                    };
                    let [one, two] = [1, 2].map(|n| centre(&format!("{prefix}{n}.{knob}")));
                    assert_eq!(one.y == two.y, across == 2, "{section:?} at {size:?}");
                }
            }
        }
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

    /// A sound whose low-pass cutoff is `cutoff`.
    fn sound(cutoff: i16) -> Program {
        let mut sound = Program::from_bytes(&[0; 1024]).unwrap();
        sound.set_value(90, cutoff);
        sound
    }

    #[test]
    fn changes_are_unsaved_until_saved_or_replaced() {
        let cutoff = param::find("lpf.frequency").unwrap();
        let turn = |value| nrpn::Change {
            channel: 1,
            number: cutoff.number,
            value,
        };
        let mut controls = Controls::default();
        let mut sent = Vec::new();
        controls.load(&sound(20));
        assert!(!controls.unsaved());

        change(&mut controls, cutoff, Some(90), &mut sent);
        assert!(controls.unsaved());
        // Turned back, there is nothing to lose.
        change(&mut controls, cutoff, Some(20), &mut sent);
        assert!(!controls.unsaved());

        change(&mut controls, cutoff, Some(90), &mut sent);
        // Reading the same sound again doesn't make it saved.
        controls.load(&sound(90));
        assert!(controls.unsaved());
        // Turned while it was being saved, so not in what was stored.
        controls.mark_saved(&sound(50));
        assert!(controls.unsaved());
        let now = controls.copy().unwrap();
        controls.mark_saved(&now);
        assert!(!controls.unsaved());

        controls.replaced();
        assert!(!controls.unsaved());
        // Turned on the synth before the new sound has been read.
        controls.received(turn(50));
        controls.load(&sound(50));
        assert!(controls.unsaved());
    }

    #[test]
    fn the_page_waits_for_the_program_asked_for() {
        let mut controls = Controls::default();
        controls.load(&sound(20));
        controls.leave();
        assert!(controls.is_stale() && !controls.wants_sound());
        // Not the old sound, read while the program is on its way.
        assert!(!controls.polled(&sound(21)));
        assert!(controls.is_stale());
        controls.replaced();
        assert!(controls.wants_sound());
        controls.load(&sound(30));
        assert!(!controls.is_stale() && !controls.unsaved());
        // It wasn't selected after all.
        controls.leave();
        controls.read_again();
        assert!(controls.wants_sound());
    }

    #[test]
    fn a_sound_replaced_unsaved_leaves_a_copy() {
        let cutoff = param::find("lpf.frequency").unwrap();
        let mut controls = Controls::default();
        let mut sent = Vec::new();
        controls.load(&sound(20));
        controls.replaced();
        assert!(controls.take_lost().is_empty());

        controls.load(&sound(30));
        change(&mut controls, cutoff, Some(90), &mut sent);
        controls.replaced();
        // Once, however often it is told.
        controls.replaced();
        assert_eq!(controls.take_lost(), [sound(90)]);

        controls.load(&sound(40));
        change(&mut controls, cutoff, Some(50), &mut sent);
        controls.forget();
        assert_eq!(controls.take_lost(), [sound(50)]);
    }

    #[test]
    fn compares_with_the_sound_before_its_changes() {
        let cutoff = param::find("lpf.frequency").unwrap();
        let resonance = param::find("lpf.resonance").unwrap();
        let mut controls = Controls::default();
        let mut sent = Vec::new();
        controls.load(&sound(20));
        assert!(!controls.can_compare());
        change(&mut controls, cutoff, Some(90), &mut sent);
        controls.disabled.insert(7, 5);
        let edited = controls.copy().unwrap();

        // Only what differs is sent, and the changes are still unsaved.
        let sent = controls.compare(true);
        assert!(matches!(sent[..], [Sent::Parameter(n, 20)] if n == cutoff.number));
        assert!(controls.comparing() && controls.unsaved() && controls.disabled.is_empty());
        assert_eq!(value_of(&controls, cutoff), Some(20));
        assert!(controls.compare(true).is_empty());
        // Not to be changed here, but what is turned on the synth stays.
        change(&mut controls, cutoff, Some(50), &mut Vec::new());
        assert_eq!(value_of(&controls, cutoff), Some(20));
        controls.received(nrpn::Change {
            channel: 1,
            number: resonance.number,
            value: 33,
        });
        // Reading the sound as heard doesn't lose them.
        let mut heard = sound(20);
        heard.set_value(resonance.number, 33);
        assert!(!controls.polled(&heard));

        let sent = controls.compare(false);
        assert!(matches!(sent[..], [Sent::Parameter(n, 90)] if n == cutoff.number));
        let mut both = edited.clone();
        both.set_value(resonance.number, 33);
        assert_eq!(controls.copy().unwrap(), both);
        assert_eq!(controls.disabled.get(&7), Some(&5));
        // Still one step to undo.
        step(&mut controls, false, &mut Vec::new());
        assert_eq!(value_of(&controls, cutoff), Some(20));
        assert!(!controls.can_undo());
    }

    #[test]
    fn a_sound_replaced_while_comparing_leaves_its_changes() {
        let cutoff = param::find("lpf.frequency").unwrap();
        let mut controls = Controls::default();
        controls.load(&sound(20));
        change(&mut controls, cutoff, Some(90), &mut Vec::new());
        controls.compare(true);
        controls.load(&sound(20));
        controls.replaced();
        assert!(!controls.comparing());
        assert_eq!(controls.take_lost(), [sound(90)]);
        // Nothing of it goes to the next sound.
        controls.load(&sound(30));
        assert!(controls.compare(false).is_empty() && !controls.unsaved());
    }

    /// Controls with `count` parameters changed from `sound(20)`, as if a while
    /// ago, and the sound as it is then.
    fn edited(count: usize) -> (Controls, Program) {
        let mut controls = Controls::default();
        controls.load(&sound(20));
        let knobs = param::parameters().iter().filter(|p| p.max == 127);
        for knob in knobs.take(count) {
            change(&mut controls, knob, Some(33), &mut Vec::new());
        }
        controls.touched.clear();
        let now = controls.copy().unwrap();
        (controls, now)
    }

    #[test]
    fn notices_compare_on_the_synth() {
        // Few changes, and more than another sound is told by.
        for count in [2, 3 * ANOTHER] {
            let (mut controls, edited) = edited(count);
            controls.disabled.insert(7, 5);
            for _ in 0..2 {
                assert!(!controls.polled(&sound(20)));
                assert!(controls.compared_on_synth() && controls.unsaved());
                assert_eq!(controls.copy().unwrap(), edited);
                // The synth has to put them back.
                assert!(controls.compare(false).is_empty() && controls.comparing());
                assert!(!controls.polled(&sound(20)) && controls.comparing());

                assert!(!controls.polled(&edited));
                assert!(!controls.comparing() && controls.unsaved() && controls.can_compare());
                assert_eq!(controls.copy().unwrap(), edited);
                assert_eq!(controls.disabled.get(&7), Some(&5));
            }
            assert!(controls.can_undo() && controls.take_lost().is_empty());
        }
    }

    #[test]
    fn knobs_turned_during_compare_on_the_synth_are_not_in_the_edited_sound() {
        let cutoff = param::find("lpf.frequency").unwrap();
        let turn = |value| nrpn::Change {
            channel: 1,
            number: cutoff.number,
            value,
        };
        let (mut controls, edited) = edited(20);
        // Turned before the app has noticed, and after.
        controls.received(turn(70));
        assert!(!controls.polled(&sound(70)));
        assert!(controls.compared_on_synth());
        assert_eq!(controls.copy().unwrap(), edited);
        controls.received(turn(80));
        assert!(!controls.polled(&sound(80)) && controls.compared_on_synth());
        assert_eq!(controls.copy().unwrap(), edited);
        assert!(!controls.polled(&edited) && !controls.comparing());
        // The synth has kept them in what it compares with.
        assert!(!controls.polled(&sound(80)) && controls.compared_on_synth());
        assert!(!controls.polled(&edited));

        // Turned in the sound being edited, right before Compare.
        controls.received(turn(90));
        assert!(!controls.polled(&sound(80)) && controls.compared_on_synth());
        let mut both = edited.clone();
        both.set_value(cutoff.number, 90);
        assert_eq!(controls.copy().unwrap(), both);
    }

    #[test]
    fn a_sound_read_late_is_not_compare_on_the_synth() {
        let cutoff = param::find("lpf.frequency").unwrap();
        let mut controls = Controls::default();
        controls.load(&sound(20));
        change(&mut controls, cutoff, Some(90), &mut Vec::new());
        // Read before the change arrived.
        controls.polled(&sound(20));
        assert!(!controls.comparing());
        assert_eq!(value_of(&controls, cutoff), Some(90));
    }

    #[test]
    fn a_sound_replaced_during_compare_on_the_synth_leaves_its_changes() {
        let (mut controls, edited) = edited(20);
        controls.polled(&sound(20));
        controls.replaced();
        assert_eq!(controls.take_lost(), [edited]);
        // Or given up for the one that is heard.
        let (mut controls, edited) = self::edited(20);
        controls.polled(&sound(20));
        controls.drop_edited();
        assert!(!controls.comparing() && !controls.unsaved());
        assert_eq!(controls.take_lost(), [edited]);
    }

    #[test]
    fn a_sound_whose_saved_version_is_not_known_is_not_compared() {
        let cutoff = param::find("lpf.frequency").unwrap();
        let mut controls = Controls::default();
        controls.load(&sound(20));
        controls.mark_unsaved();
        change(&mut controls, cutoff, Some(90), &mut Vec::new());
        assert!(controls.unsaved() && !controls.can_compare());
        assert!(controls.compare(true).is_empty() && !controls.comparing());
        controls.mark_saved(&sound(40));
        assert!(controls.can_compare());
    }

    #[test]
    fn a_changed_value_that_was_out_of_range_is_not_compared() {
        let shape = param::find("osc1.shape").unwrap();
        let cutoff = param::find("lpf.frequency").unwrap();
        let mut bytes = [0; 1024];
        let offset = (0..512)
            .find(|&i| {
                let mut one = [0; 1024];
                one[i] = 1;
                Program::from_bytes(&one).unwrap().value(shape.number) == Some(1)
            })
            .unwrap();
        bytes[offset] = 99;
        let odd = Program::from_bytes(&bytes).unwrap();
        assert_eq!(odd.value(shape.number), None);
        let mut controls = Controls::default();
        controls.load(&odd);
        change(&mut controls, cutoff, Some(90), &mut Vec::new());
        // Left as it is, it is in no one's way.
        assert!(controls.can_compare());
        put(&mut controls, shape.number, (2, 2), &mut Vec::new());
        assert!(controls.unsaved() && !controls.can_compare());
    }

    #[test]
    fn compares_patterns() {
        let mut controls = Controls::default();
        let before = sound(20);
        controls.load(&before);
        let was = before.arp_pattern(Layer::A);
        // One with another number of steps, which is sent whole.
        let mut new = was.clone();
        if new.steps.len() > 1 {
            new.steps.pop();
        } else {
            new.steps.push(arp::Step::new(60, 100));
        }
        controls.pattern.set(Layer::A, new.clone(), &mut Vec::new());
        let sent = controls.compare(true);
        assert!(matches!(&sent[..], [Sent::Pattern(Layer::A, p)] if *p == was));
        let sent = controls.compare(false);
        assert!(matches!(&sent[..], [Sent::Pattern(Layer::A, p)] if *p == new));
    }

    #[test]
    fn knobs_move_to_a_new_sounds_values() {
        let cutoff = param::find("lpf.frequency").unwrap();
        let mut controls = Controls {
            smooth: true,
            ..Controls::default()
        };
        controls.load(&sound(20));
        controls.replaced();
        // Still the old sound, which can't be changed.
        assert_eq!(value_of(&controls, cutoff), Some(20));
        let mut sent = Vec::new();
        change(&mut controls, cutoff, Some(90), &mut sent);
        assert!(sent.is_empty());

        controls.load(&sound(120));
        let since = controls.glide.as_ref().unwrap().since;
        let at = |after| controls.pointing(cutoff.number, since + after).unwrap();
        assert_eq!(value_of(&controls, cutoff), Some(120));
        assert_eq!(at(Duration::ZERO), 20.0);
        assert!(at(GLIDE / 2) > 20.0 && at(GLIDE / 2) < 120.0);
        assert_eq!(at(GLIDE), 120.0);

        // Turning a knob ends its glide.
        change(&mut controls, cutoff, Some(60), &mut sent);
        assert_eq!(controls.pointing(cutoff.number, since), Some(60.0));
    }

    #[test]
    fn knobs_jump_when_not_smooth_and_blank_if_unreadable() {
        let cutoff = param::find("lpf.frequency").unwrap();
        let mut controls = Controls::default();
        controls.load(&sound(20));
        controls.replaced();
        controls.load(&sound(120));
        assert_eq!(
            controls.pointing(cutoff.number, Instant::now()),
            Some(120.0)
        );
        controls.replaced();
        controls.unread();
        assert_eq!(value_of(&controls, cutoff), None);
    }

    #[test]
    fn typing_a_value_takes_no_more_room() {
        let palette = Palette::built_in("system", true).expect("built-in theme");
        let ctx = egui::Context::default();
        ctx.set_fonts(style::fonts(crate::settings::Font::Fira, None, false));
        style::apply(&ctx, &palette);
        let parameter = param::find("lpf.frequency").unwrap();
        let height = |typing: bool| {
            let mut controls = Controls {
                typing: typing.then(|| (parameter.number, String::new())),
                ..Controls::default()
            };
            let mut height = 0.0;
            for _ in 0..2 {
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let top = ui.cursor().top();
                    let text = RichText::new("80").size(style::SMALL);
                    let sent = &mut Vec::new();
                    readout(ui, &mut controls, parameter, text, &palette, sent);
                    height = ui.cursor().top() - top;
                });
                output.textures_delta.clear();
            }
            height
        };
        assert_eq!(height(true), height(false));
    }

    #[test]
    fn a_dropped_source_is_assigned_and_counted() {
        let knob = param::find("osc1.shape-mod").unwrap();
        let mut controls = Controls::default();
        controls.load(&Program::from_bytes(&[0; 1024]).unwrap());
        for path in p12_core::modulation::paths() {
            controls.values.insert(path.amount.number, 0);
        }
        let lfo = p12_core::modulation::source("LFO 1");
        let mut sent = Vec::new();
        sources::dropped(&mut controls, knob, egui::Pos2::ZERO, lfo, &mut sent);
        let found = modulation::assignments(&controls);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].source, found[0].path), (lfo, 0));
        assert!(controls.notice.is_none());
        assert_eq!(section_of(knob), Some(Section::Oscillators));
    }

    #[test]
    fn a_typed_value_is_kept_in_range() {
        let amount = param::find("mod1.amount").unwrap();
        let mut controls = Controls::default();
        let mut sent = Vec::new();
        for (text, value) in [(" +40 ", 40), ("-999", -127), ("many", -127), ("", -127)] {
            typed(&mut controls, amount, text, &mut sent);
            assert_eq!(value_of(&controls, amount), Some(value), "{text:?}");
        }
        assert_eq!(sent.len(), 2);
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
        let split = param::find("split.mode").unwrap().number;
        assert_eq!(controls.split_mode(), None);
        controls.values.insert(split, 2);
        assert_eq!(controls.split_mode(), Some("Stack"));
        controls.forget();
        assert_eq!(value_of(&controls, cutoff), None);
        assert_eq!((&controls.name, controls.split_mode()), (&None, None));
        assert!(controls.wants_sound());
    }

    #[test]
    fn a_slot_changed_on_the_synth_is_no_longer_disabled() {
        let amount = param::find("mod1.amount").unwrap().number;
        let destination = param::find("mod1.destination").unwrap().number;
        let cutoff = param::find("lpf.frequency").unwrap().number;
        let mut controls = Controls::default();
        controls.load(&Program::from_bytes(&[0; 1024]).unwrap());
        controls.disabled.insert(amount, 40);
        let change = |number, value| nrpn::Change {
            channel: 1,
            number,
            value,
        };
        // Another knob, or the same destination again: still disabled.
        controls.received(change(cutoff, 50));
        controls.received(change(destination, 0));
        assert_eq!(controls.disabled.get(&amount), Some(&40));
        controls.received(change(destination, 1));
        assert!(controls.disabled.is_empty());
    }

    #[test]
    fn catches_up_with_what_the_synth_did_not_say() {
        let cutoff = param::find("lpf.frequency").unwrap();
        let amount = param::find("mod1.amount").unwrap().number;
        let destination = param::find("mod1.destination").unwrap().number;
        let mut sound = Program::from_bytes(&[0; 1024]).unwrap();
        sound.set_value(cutoff.number, 107);
        let mut controls = Controls::default();
        controls.load(&sound);
        controls.disabled.insert(amount, 40);
        // One value changed in a menu: brought up to date, the rest kept.
        sound.set_value(cutoff.number, 80);
        controls.polled(&sound);
        assert_eq!(value_of(&controls, cutoff), Some(80));
        assert_eq!(controls.disabled.get(&amount), Some(&40));
        // Its slot changed: it is no longer the modulation disabled here.
        sound.set_value(destination, 1);
        controls.polled(&sound);
        assert!(controls.disabled.is_empty());
        // A basic patch: another name, and nothing left from before.
        let mut sent = Vec::new();
        change(&mut controls, cutoff, Some(90), &mut sent);
        controls.history.close();
        sound.set_value(cutoff.number, 164);
        sound.set_name("Basic Program").unwrap();
        controls.polled(&sound);
        assert_eq!(value_of(&controls, cutoff), Some(164));
        assert_eq!(controls.name.as_deref(), Some("Basic Program"));
        assert!(!controls.can_undo() && !controls.is_stale());
        assert!(!controls.wants_sound());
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
