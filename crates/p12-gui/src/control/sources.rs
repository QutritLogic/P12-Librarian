//! The bar of modulation sources along the bottom of the Controls page, from
//! which one is dragged onto a knob, and the cables from there to what each
//! modulates.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Key, Modifiers, Pos2, Rect, RichText, Sense, Shape, Stroke,
    StrokeKind, Ui, Vec2, ecolor::Hsva, epaint::CubicBezierShape,
};
use p12_core::modulation as paths;
use p12_core::param::{self, Parameter};

use super::{Controls, Section, modulation, section_of};
use crate::style;
use crate::themes::Palette;

/// The sources in the bar, in groups, by their names in the synth's list.
const GROUPS: [&[&str]; 5] = [
    &["Osc 1", "Osc 2", "Osc 3", "Osc 4"],
    &["LFO 1", "LFO 2", "LFO 3", "LFO 4"],
    &["Lowpass Env", "VCA Env", "Env 3", "Env 4"],
    &[
        "Mod Wheel",
        "Aftertouch",
        "Velocity",
        "Pitchbend",
        "Breath",
        "Foot Pedal",
        "Expression",
        "Slider 1 Position",
        "Slider 2 Position",
        "Slider 1 Pressure",
        "Slider 2 Pressure",
    ],
    &["Note Number", "Random", "DC", "Audio Out"],
];
/// How much of a cable is left where it passes behind the settings above the bar.
const BEHIND: f32 = 0.15;
/// How long the notice that no slot is free stays by a knob.
const NOTICE: Duration = Duration::from_secs(4);

/// What is carried while a source is dragged.
#[derive(Clone, Copy)]
pub struct Dragged(pub i16);

/// A knob that can have cables, as drawn this frame.
pub struct Jack {
    pub parameter: &'static Parameter,
    /// Where its cables end.
    pub at: Pos2,
    pub centre: Pos2,
    /// Of the circle around it that marks it.
    pub radius: f32,
    /// Among the settings above the bar, which don't scroll.
    pub fixed: bool,
}

/// Where things were drawn this frame, for the cables.
#[derive(Default)]
pub struct Drawn {
    pub knobs: Vec<Jack>,
    chips: HashMap<i16, Pos2>,
    pub tabs: HashMap<Section, Rect>,
    /// The part of the page the knobs scroll in.
    pub view: Option<Rect>,
    /// An envelope's picture among them.
    pub graph: Option<Rect>,
    /// The settings above the bar, if shown.
    pub settings: Option<Rect>,
    hovered_source: Option<i16>,
    pub hovered_knob: Option<u16>,
    /// The bar's buttons, where a click is theirs and not a cable's.
    chip_rects: Vec<Rect>,
}

impl Drawn {
    /// Whether a click here is on a knob, a picture or the bar's buttons.
    fn takes(&self, at: Pos2) -> bool {
        self.chip_rects.iter().any(|r| r.contains(at))
            || self.graph.is_some_and(|graph| graph.contains(at))
            || self
                .knobs
                .iter()
                .any(|j| self.left(j).is_none() && (at - j.centre).length() <= j.radius)
    }

    /// The settings a cable passes behind on its way: not those with the knob it
    /// goes to, and none while it is dragged.
    fn behind(&self, cable: &Cable) -> Option<Rect> {
        self.settings
            .filter(|panel| cable.key.1 != End::Pointer && !panel.contains(cable.to))
    }

    /// The part of the page a knob scrolled out of sight has left, if it has.
    fn left(&self, jack: &Jack) -> Option<Rect> {
        self.view
            .filter(|view| !jack.fixed && !view.contains(jack.centre))
    }
}

/// The source being dragged, if one is.
pub fn dragged(ctx: &egui::Context) -> Option<i16> {
    egui::DragAndDrop::payload::<Dragged>(ctx).map(|d| d.0)
}

/// A source's colour, the same wherever it is shown.
pub fn colour(source: i16, p: &Palette) -> Color32 {
    // As many hues as sources, dealt out along the bar so that neighbours, and
    // the four of a kind, are far apart.
    let sources = GROUPS.iter().copied().flatten();
    let count = sources.clone().count();
    let at = sources
        .map(|name| paths::source(name))
        .position(|s| s == source)
        .unwrap_or(0);
    let hue = ((at * 8) % count) as f32 / count as f32;
    let value = if p.dark { 0.8 } else { 0.38 };
    Hsva::new(hue, 0.75, value, 1.0).into()
}

fn name(source: i16) -> String {
    match modulation::short_name(source).as_str() {
        "AT" => "Aftertouch".into(),
        short => short.into(),
    }
}

/// The bar: every source to drag or click, and the switch for the cables.
pub fn bar(ui: &mut Ui, controls: &mut Controls, p: &Palette, ready: bool) {
    let mut count: HashMap<i16, usize> = HashMap::new();
    for assignment in modulation::assignments(controls) {
        *count.entry(assignment.source).or_default() += 1;
    }
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(6)
        .inner_margin(8)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
                for group in GROUPS {
                    for source in group.iter().map(|name| paths::source(name)) {
                        let uses = count.get(&source).copied().unwrap_or(0);
                        chip(ui, controls, source, uses, p, ready);
                    }
                    ui.add_space(12.0);
                }
                let text = RichText::new("Cables")
                    .size(style::SMALL)
                    .color(if controls.cables { p.on_accent } else { p.text });
                let tip =
                    "Show every cable, faintly. What you point at or click always shows its own.";
                let switch = ui
                    .add(style::toggle(text, controls.cables, p))
                    .on_hover_text(tip);
                // A click here isn't one away from a cable.
                controls.drawn.chip_rects.push(switch.rect);
                if switch.clicked() {
                    controls.cables = !controls.cables;
                }
                if let Some(used) = modulation::used(controls) {
                    let text = format!("Slots {used}/{}", paths::SLOTS);
                    let colour = if used < paths::SLOTS {
                        p.text
                    } else {
                        p.danger
                    };
                    let label = ui.label(RichText::new(text).size(style::SMALL).color(colour));
                    let tip = "Mod matrix slots in use on the layer shown. An LFO’s or envelope’s own destination doesn’t take one.";
                    label.on_hover_text(tip);
                    ui.add_space(8.0);
                }
                let hint = match controls.pinned {
                    Some((_, End::Knob(_))) if controls.pinned_off => Some("D enables, Del removes."),
                    Some((_, End::Knob(_))) => Some("D disables, Del removes."),
                    _ => None,
                };
                if let Some(hint) = hint {
                    // Moved to the next row whole, rather than broken across two.
                    let hint = RichText::new(hint).size(style::SMALL).color(p.muted);
                    ui.add(egui::Label::new(hint).extend());
                }
            });
        });
}

/// One source: its colour, name, and how many things it modulates, written in
/// the colour's dot so that the bar stays still.
fn chip(ui: &mut Ui, controls: &mut Controls, source: i16, uses: usize, p: &Palette, ready: bool) {
    let focused = controls.focus == Some(source);
    let ink = if focused { p.on_accent } else { p.text };
    let galley = ui
        .painter()
        .layout_no_wrap(name(source), style::body(style::SMALL), ink);
    let size = galley.size() + Vec2::new(30.0, 8.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let colour = colour(source, p);
    if ui.is_rect_visible(rect) {
        let fill = match (focused, response.hovered()) {
            (true, _) => p.accent,
            (false, true) => p.hover,
            (false, false) => p.surface_2,
        };
        let edge = if uses > 0 { colour } else { p.border };
        ui.painter()
            .rect(rect, 4.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
        let dot = Pos2::new(rect.left() + 12.0, rect.center().y);
        if uses > 0 {
            ui.painter().circle_filled(dot, 8.0, colour);
            let font = style::bold(10.0);
            ui.painter()
                .text(dot, Align2::CENTER_CENTER, uses, font, p.surface);
        } else {
            ui.painter().circle_filled(dot, 4.0, colour);
        }
        let at = Pos2::new(rect.left() + 23.0, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(at, galley, ink);
    }
    controls.drawn.chips.insert(source, rect.center_top());
    controls.drawn.chip_rects.push(rect);
    if response.hovered() {
        controls.drawn.hovered_source = Some(source);
    }
    if ready {
        response.dnd_set_drag_payload(Dragged(source));
        if response.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
    }
    if response.clicked() {
        controls.focus = (!focused).then_some(source);
        controls.opened = controls.focus.filter(|&s| settings(s).is_some());
        controls.reveal = controls.opened.is_some();
    }
    response.on_hover_text("Drag onto a knob to modulate it; click to see what it modulates");
}

/// An LFO's or envelope's own panel: the tab it is on, its title and the start
/// of its parameters' names.
pub fn settings(source: i16) -> Option<(Section, String, Vec<String>)> {
    // In the order the tabs have them.
    let tabs = [
        (Section::Lfos, ["LFO 1", "LFO 2", "LFO 3", "LFO 4"]),
        (
            Section::Envelopes,
            ["VCA Env", "Lowpass Env", "Env 3", "Env 4"],
        ),
    ];
    tabs.into_iter().find_map(|(section, names)| {
        let at = names
            .iter()
            .position(|name| paths::source(name) == source)?;
        let (title, prefixes) = section.panels().into_iter().nth(at)?;
        Some((section, title, prefixes))
    })
}

/// Where a cable ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum End {
    /// A knob, by its NRPN number on Layer A.
    Knob(u16),
    /// The tab with a knob that isn't on the page.
    Tab(Section),
    /// The mouse, while a source is dragged.
    Pointer,
}

/// A cable's source and end, which it is known by from frame to frame.
pub type CableKey = (i16, End);

/// How a hanging cable is moving: where its middle is pulled to, and how fast
/// that is going.
#[derive(Clone, Copy)]
pub struct Swing {
    belly: Pos2,
    speed: Vec2,
}

struct Cable {
    key: CableKey,
    from: Pos2,
    to: Pos2,
    /// The modulation it stands for; none while dragged or to a tab.
    path: Option<usize>,
    /// Through a destination shared with other knobs.
    shared: bool,
    /// The knob is scrolled out of view.
    away: bool,
    /// Disabled, and so drawn dotted.
    off: bool,
}

/// The cables to the knobs on this tab, and to the tabs with the others.
fn assigned(controls: &Controls) -> Vec<Cable> {
    let drawn = &controls.drawn;
    let mut cables: Vec<Cable> = Vec::new();
    let mut found = HashSet::new();
    for jack in &drawn.knobs {
        let own = paths::destinations(jack.parameter).first().copied();
        let mut on = modulation::on(controls, jack.parameter);
        // One cable for a source and knob: that of a working one, if any.
        on.sort_by_key(|m| m.off.is_some());
        for modulation in on {
            let Some(&from) = drawn.chips.get(&modulation.source) else {
                continue;
            };
            let key = (modulation.source, End::Knob(jack.parameter.number));
            if !found.insert(key) {
                continue;
            }
            // A knob scrolled out of view has its cable end at the edge.
            let away = drawn.left(jack);
            let to = away.map_or(jack.at, |view| {
                Pos2::new(jack.at.x, jack.at.y.clamp(view.top(), view.bottom()))
            });
            cables.push(Cable {
                key,
                from,
                to,
                path: Some(modulation.path),
                shared: own != Some(modulation.destination),
                away: away.is_some(),
                off: modulation.off.is_some(),
            });
        }
    }
    for assignment in modulation::assignments(controls) {
        let amount = paths::paths()[assignment.path].amount.number;
        for parameter in param::parameters() {
            if parameter.number == amount
                || !paths::destinations(parameter).contains(&assignment.destination)
                // Its cable goes to the knob itself.
                || drawn.knobs.iter().any(|j| j.parameter.number == parameter.number)
            {
                continue;
            }
            let Some(section) = section_of(parameter).filter(|&s| s != controls.section) else {
                continue;
            };
            let from = drawn.chips.get(&assignment.source);
            let (Some(&from), Some(tab)) = (from, drawn.tabs.get(&section)) else {
                continue;
            };
            let key = (assignment.source, End::Tab(section));
            let off = modulation::disabled(controls, assignment.path).is_some();
            // Dotted only if everything it stands for is disabled.
            if let Some(cable) = cables.iter_mut().find(|cable| cable.key == key) {
                cable.off &= off;
            }
            if found.insert(key) {
                cables.push(Cable {
                    key,
                    from,
                    to: tab.center_bottom(),
                    path: None,
                    shared: false,
                    away: false,
                    off,
                });
            }
        }
    }
    cables
}

/// Where a cable's middle hangs when it is still.
fn rest(from: Pos2, to: Pos2) -> Pos2 {
    let sag = 20.0 + (to - from).length() * 0.1;
    from + (to - from) * 0.5 + Vec2::new(0.0, sag)
}

/// Moves a cable's middle towards `rest` for `time` seconds, as on a spring
/// that lets it swing a few times. True while it is still moving.
fn swing(state: &mut Swing, rest: Pos2, time: f32) -> bool {
    const STIFFNESS: f32 = 130.0;
    const DAMPING: f32 = 7.0;
    /// Short steps keep the spring steady when frames are slow.
    const STEP: f32 = 1.0 / 240.0;
    let mut left = time.min(0.05);
    while left > 0.0 {
        let step = left.min(STEP);
        let pull = (rest - state.belly) * STIFFNESS - state.speed * DAMPING;
        state.speed += pull * step;
        state.belly += state.speed * step;
        left -= step;
    }
    let moving = (rest - state.belly).length() > 0.5 || state.speed.length() > 4.0;
    if !moving {
        state.belly = rest;
        state.speed = Vec2::ZERO;
    }
    moving
}

/// The curve of a cable whose middle is at `belly`.
fn curve(from: Pos2, to: Pos2, belly: Pos2) -> [Pos2; 4] {
    let along = to - from;
    let pulled = belly - (from + along * 0.5);
    [
        from,
        from + along * 0.25 + pulled,
        from + along * 0.75 + pulled,
        to,
    ]
}

/// How far a point is from a cable.
fn distance(curve: [Pos2; 4], at: Pos2) -> f32 {
    let shape =
        CubicBezierShape::from_points_stroke(curve, false, Color32::TRANSPARENT, Stroke::NONE);
    let points: Vec<Pos2> = (0..=32).map(|i| shape.sample(i as f32 / 32.0)).collect();
    points
        .windows(2)
        .map(|line| {
            let along = line[1] - line[0];
            let part = (at - line[0]).dot(along) / along.length_sq().max(f32::EPSILON);
            (at - (line[0] + along * part.clamp(0.0, 1.0))).length()
        })
        .fold(f32::INFINITY, f32::min)
}

/// A cable with a plug at each end.
fn draw(painter: &egui::Painter, curve: [Pos2; 4], width: f32, colour: Color32, dotted: bool) {
    let shape = CubicBezierShape::from_points_stroke(
        curve,
        false,
        Color32::TRANSPARENT,
        Stroke::new(width, colour),
    );
    if dotted {
        let points: Vec<Pos2> = (0..=64).map(|i| shape.sample(i as f32 / 64.0)).collect();
        // Thick dots are spread out, to stay apart.
        let gap = (width * 2.6).max(9.0);
        painter.extend(Shape::dotted_line(&points, colour, gap, width * 0.65));
    } else {
        painter.add(shape);
    }
    painter.circle_filled(curve[0], width + 1.0, colour);
    painter.circle_filled(curve[3], width + 1.0, colour);
}

/// A click on a cable keeps it lit, and has its knob's ring set it; a click
/// elsewhere lets go.
fn clicked(ui: &Ui, controls: &mut Controls, curves: &[(Cable, [Pos2; 4])]) {
    let Some(at) = ui.input(|i| {
        i.pointer
            .primary_clicked()
            .then(|| i.pointer.interact_pos())
            .flatten()
    }) else {
        return;
    };
    // Not a click on a menu over the page, nor on a knob or a source.
    if ui.ctx().layer_id_at(at) != Some(ui.layer_id()) || controls.drawn.takes(at) {
        return;
    }
    let near = curves
        .iter()
        // A click on the settings isn't one on a cable behind them.
        .filter(|(cable, _)| {
            !controls
                .drawn
                .behind(cable)
                .is_some_and(|panel| panel.contains(at))
        })
        .map(|(cable, curve)| (distance(*curve, at), cable))
        // Anywhere on a thick cable, and a little beside it.
        .filter(|(distance, _)| *distance < 6.0_f32.max(2.5 * controls.thickness()))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, cable)) = near else {
        controls.pinned = None;
        return;
    };
    controls.pinned = Some(cable.key);
    controls.focus = None;
    if let (End::Knob(number), Some(path)) = (cable.key.1, cable.path) {
        let number = controls
            .drawn
            .knobs
            .iter()
            .find(|jack| jack.parameter.number == number)
            .map(|jack| jack.parameter.number_in(controls.layer()));
        if let Some(number) = number {
            controls.chosen.insert(number, path);
        }
    }
}

/// Delete or Backspace ends the modulation of the cable that was clicked, and
/// D disables or enables it.
fn cable_keys(
    ui: &Ui,
    controls: &mut Controls,
    curves: &[(Cable, [Pos2; 4])],
    sent: &mut Vec<super::Sent>,
) {
    let Some(pinned) = controls.pinned else {
        return;
    };
    let Some((cable, _)) = curves.iter().find(|(cable, _)| cable.key == pinned) else {
        // It has gone, or its knob is no longer on the page.
        controls.pinned = None;
        return;
    };
    // Not the key of a value being typed, nor one meant for a dialog.
    let elsewhere = ui
        .ctx()
        .memory(|m| m.focused().is_some() || m.top_modal_layer().is_some());
    let Some(path) = cable.path.filter(|_| !elsewhere) else {
        return;
    };
    let (delete, disable) = ui.input_mut(|i| {
        let mut pressed = |key| i.consume_key(Modifiers::NONE, key);
        (
            pressed(Key::Delete) || pressed(Key::Backspace),
            pressed(Key::D),
        )
    });
    if delete {
        modulation::remove(controls, path, sent);
        controls.pinned = None;
    } else if disable {
        modulation::toggle(controls, path, sent);
    }
    if delete || disable {
        ui.ctx().request_repaint();
    }
}

/// Draws the cables over the page. What is pointed at, or else what was
/// clicked, has its cables drawn in full and its knobs ringed; the rest are
/// drawn faintly, if cables are switched on.
pub fn cables(
    ui: &Ui,
    controls: &mut Controls,
    p: &Palette,
    ready: bool,
    sent: &mut Vec<super::Sent>,
) {
    // The matrix tab lists what the cables show, and the arpeggiator's pattern has
    // nothing they go to: both are easier read without them.
    let bare = matches!(controls.section, Section::Matrix | Section::Pattern);
    if bare {
        controls.pinned = None;
    }
    let mut cables = if bare { Vec::new() } else { assigned(controls) };
    let dragging = dragged(ui.ctx());
    if let Some(source) = dragging
        && let (Some(&from), Some(to)) = (
            controls.drawn.chips.get(&source),
            ui.ctx().pointer_interact_pos(),
        )
    {
        cables.push(Cable {
            key: (source, End::Pointer),
            from,
            to,
            path: None,
            shared: false,
            away: false,
            off: false,
        });
    }

    let time = ui.input(|i| i.stable_dt);
    let mut moving = false;
    let mut swings = HashMap::with_capacity(cables.len());
    let curves: Vec<(Cable, [Pos2; 4])> = cables
        .into_iter()
        .map(|cable| {
            let rest = rest(cable.from, cable.to);
            // A new one starts out straight and drops into place.
            let mut state = controls.swings.get(&cable.key).copied().unwrap_or(Swing {
                belly: cable.from + (cable.to - cable.from) * 0.5,
                speed: Vec2::ZERO,
            });
            moving |= swing(&mut state, rest, time);
            swings.insert(cable.key, state);
            let curve = curve(cable.from, cable.to, state.belly);
            (cable, curve)
        })
        .collect();
    controls.swings = swings;
    if moving {
        ui.ctx().request_repaint();
    }
    clicked(ui, controls, &curves);
    controls.pinned_off = curves
        .iter()
        .any(|(cable, _)| cable.off && controls.pinned == Some(cable.key));
    if ready && dragging.is_none() {
        cable_keys(ui, controls, &curves, sent);
    }

    let drawn = &controls.drawn;
    let pointed = |key: &CableKey| {
        drawn.hovered_source == Some(key.0)
            || drawn
                .hovered_knob
                .is_some_and(|knob| key.1 == End::Knob(knob))
    };
    let pointing = curves.iter().any(|(c, _)| pointed(&c.key));
    // A clicked one stays lit, so that it is seen what Delete would remove.
    let lit = |key: &CableKey| {
        controls.pinned == Some(*key)
            || if pointing {
                pointed(key)
            } else {
                controls.focus == Some(key.0)
            }
    };
    let any = dragging.is_some() || curves.iter().any(|(c, _)| lit(&c.key));
    let thickness = controls.thickness();
    // The lit ones last, so that they lie on top.
    let mut order: Vec<_> = curves.iter().collect();
    order.sort_by_key(|(c, _)| c.key.1 == End::Pointer || lit(&c.key));
    for (cable, curve) in order {
        let full = cable.key.1 == End::Pointer || (dragging.is_none() && lit(&cable.key));
        if !full && !controls.cables {
            continue;
        }
        let mut width = if full { 3.5 } else { 2.0 };
        let mut opacity = match (full, any) {
            (true, _) => 1.0,
            (false, true) => 0.08,
            (false, false) => 0.25,
        };
        width *= thickness;
        if cable.shared {
            width *= 0.5;
        }
        if cable.away {
            opacity *= 0.5;
        }
        let colour = colour(cable.key.0, p).gamma_multiply(opacity);
        if let Some(panel) = drawn.behind(cable) {
            let parts = [
                (Rect::everything_above(panel.top()), colour),
                (panel, colour.gamma_multiply(BEHIND)),
                (Rect::everything_below(panel.bottom()), colour),
            ];
            for (part, colour) in parts {
                let painter = ui.painter().with_clip_rect(part);
                draw(&painter, *curve, width, colour, cable.off);
            }
        } else {
            draw(ui.painter(), *curve, width, colour, cable.off);
        }
        if full {
            // Ring what it goes to.
            let stroke = Stroke::new(1.5, colour);
            match cable.key.1 {
                End::Knob(number) => {
                    for jack in drawn.knobs.iter().filter(|j| j.parameter.number == number) {
                        if drawn.left(jack).is_none() {
                            ui.painter().circle_stroke(jack.centre, jack.radius, stroke);
                        }
                    }
                }
                End::Tab(section) => {
                    if let Some(tab) = drawn.tabs.get(&section) {
                        ui.painter()
                            .rect_stroke(*tab, 4.0, stroke, StrokeKind::Outside);
                    }
                }
                End::Pointer => {}
            }
        }
    }
}

/// A source dropped with every matrix slot in use.
#[derive(Clone, Copy)]
pub struct Refused {
    when: Instant,
    /// The NRPN number of the knob it was dropped on, and where that was.
    knob: u16,
    at: Pos2,
}

/// Says beside the knob that no slot was free for what was dropped on it, for a
/// while or until one is.
pub fn notice(ui: &Ui, controls: &mut Controls, p: &Palette) {
    let full = modulation::used(controls) == Some(paths::SLOTS);
    controls.notice = controls
        .notice
        .filter(|refused| full && refused.when.elapsed() < NOTICE);
    let Some(refused) = controls.notice else {
        return;
    };
    ui.ctx()
        .request_repaint_after(NOTICE.saturating_sub(refused.when.elapsed()));
    // A parameter can have two knobs on the page; it was the nearer one.
    let drawn = &controls.drawn;
    let jack = drawn
        .knobs
        .iter()
        .filter(|j| j.parameter.number == refused.knob && drawn.left(j).is_none())
        .min_by(|a, b| {
            let from = |j: &Jack| (j.centre - refused.at).length_sq();
            from(a).total_cmp(&from(b))
        });
    let Some(jack) = jack else {
        return;
    };
    egui::Area::new(egui::Id::unique("no free slot"))
        .order(egui::Order::Tooltip)
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(jack.centre - Vec2::new(0.0, jack.radius + 2.0))
        .interactable(false)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let text = format!("All {} slots are in use.", paths::SLOTS);
                let text = RichText::new(text).size(style::SMALL).color(p.danger);
                ui.add(egui::Label::new(text).extend());
            });
        });
}

/// Assigns a source dropped on a knob at `at`, or notes that no slot is free.
pub fn dropped(
    controls: &mut Controls,
    parameter: &Parameter,
    at: Pos2,
    source: i16,
    sent: &mut Vec<super::Sent>,
) {
    let Some(&destination) = paths::destinations(parameter).first() else {
        return;
    };
    if !modulation::add(controls, parameter, (source, destination), sent) {
        controls.notice = Some(Refused {
            when: Instant::now(),
            knob: parameter.number,
            at,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cable_drops_into_place_and_stops() {
        let (from, to) = (Pos2::new(0.0, 500.0), Pos2::new(300.0, 100.0));
        let rest = rest(from, to);
        let mut state = Swing {
            belly: from + (to - from) * 0.5,
            speed: Vec2::ZERO,
        };
        let mut lowest = state.belly.y;
        let mut frames = 0;
        while swing(&mut state, rest, 1.0 / 60.0) {
            lowest = lowest.max(state.belly.y);
            frames += 1;
            assert!(frames < 300, "still swinging after five seconds");
        }
        // It goes past where it ends up before settling there.
        assert!(lowest > rest.y + 5.0);
        assert_eq!(state.belly, rest);
        assert!(distance(curve(from, to, rest), from) < 0.1);
    }

    /// One frame of the whole page with these events.
    fn frame(
        ctx: &egui::Context,
        controls: &mut Controls,
        events: Vec<egui::Event>,
    ) -> Vec<super::super::Sent> {
        frame_of_height(ctx, controls, events, 800.0)
    }

    /// The same in a window of another height.
    fn frame_of_height(
        ctx: &egui::Context,
        controls: &mut Controls,
        events: Vec<egui::Event>,
        height: f32,
    ) -> Vec<super::super::Sent> {
        let palette = Palette::built_in("system", true).expect("built-in theme");
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, height))),
            events,
            ..Default::default()
        };
        let mut sent = Vec::new();
        let mut output = ctx.run_ui(input, |ui| {
            sent = super::super::show(ui, controls, &palette, true);
        });
        output.textures_delta.clear();
        sent
    }

    fn typed(key: Key, modifiers: Modifiers) -> Vec<egui::Event> {
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]
    }

    #[test]
    fn cables_keep_out_of_the_way_of_settings_and_editors() {
        let knob = param::find("osc1.shape-mod").unwrap();
        let mut controls = Controls::default();
        controls.load(&p12_core::Program::from_bytes(&[0; 1024]).unwrap());
        for path in paths::paths() {
            controls.values.insert(path.amount.number, 0);
        }
        let lfo = paths::source("LFO 1");
        dropped(&mut controls, knob, Pos2::ZERO, lfo, &mut Vec::new());
        controls.cables = true;
        let knob_tab = section_of(knob).unwrap();
        controls.section = knob_tab;
        controls.opened = Some(lfo);

        let ctx = egui::Context::default();
        ctx.set_fonts(crate::style::fonts(
            crate::settings::Font::Fira,
            None,
            false,
        ));
        let palette = Palette::built_in("system", true).expect("built-in theme");
        crate::style::apply(&ctx, &palette);
        for _ in 0..100 {
            frame(&ctx, &mut controls, Vec::new());
        }

        // A click where the cable passes behind the LFO's settings leaves it be.
        let key = (lfo, End::Knob(knob.number));
        let panel = controls.drawn.settings.expect("the LFO's settings");
        let jack = controls
            .drawn
            .knobs
            .iter()
            .find(|j| j.parameter.number == knob.number)
            .expect("the knob is drawn");
        let shape = CubicBezierShape::from_points_stroke(
            curve(
                controls.drawn.chips[&lfo],
                jack.at,
                controls.swings[&key].belly,
            ),
            false,
            Color32::TRANSPARENT,
            Stroke::NONE,
        );
        let at = (0..=100)
            .map(|i| shape.sample(i as f32 / 100.0))
            .find(|&at| panel.shrink(2.0).contains(at) && !controls.drawn.takes(at))
            .expect("the cable crosses the settings");
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, &mut controls, vec![egui::Event::PointerMoved(at)]);
        frame(&ctx, &mut controls, vec![button(true)]);
        frame(&ctx, &mut controls, vec![button(false)]);
        assert_eq!(controls.pinned, None);

        for section in [Section::Matrix, Section::Pattern] {
            controls.section = knob_tab;
            frame(&ctx, &mut controls, Vec::new());
            assert!(!controls.swings.is_empty());
            controls.pinned = Some(key);
            controls.section = section;
            frame(&ctx, &mut controls, Vec::new());
            assert!(controls.swings.is_empty());
            assert_eq!(controls.pinned, None);
        }
    }

    #[test]
    fn the_settings_slide_open_and_shut() {
        let mut controls = Controls::default();
        controls.load(&p12_core::Program::from_bytes(&[0; 1024]).unwrap());

        let ctx = egui::Context::default();
        ctx.set_fonts(crate::style::fonts(
            crate::settings::Font::Fira,
            None,
            false,
        ));
        let palette = Palette::built_in("system", true).expect("built-in theme");
        crate::style::apply(&ctx, &palette);
        for _ in 0..3 {
            frame(&ctx, &mut controls, Vec::new());
        }
        // Frame by frame, how much of the settings shows.
        let heights = |controls: &mut Controls| -> Vec<f32> {
            (0..30)
                .map(|_| {
                    controls.drawn.settings = None;
                    frame(&ctx, controls, Vec::new());
                    controls.drawn.settings.map_or(0.0, |r| r.height())
                })
                .collect()
        };

        controls.opened = Some(paths::source("LFO 1"));
        let opening = heights(&mut controls);
        let full = opening[opening.len() - 1];
        assert!(full > 100.0, "{opening:?}");
        assert!(opening.is_sorted(), "{opening:?}");
        let part_way = |h: &&f32| **h > 1.0 && **h < full - 1.0;
        assert!(opening.iter().filter(part_way).count() > 3, "{opening:?}");

        controls.opened = None;
        let closing = heights(&mut controls);
        assert!(closing.is_sorted_by(|a, b| a >= b), "{closing:?}");
        assert!(closing.iter().filter(part_way).count() > 3, "{closing:?}");
        assert_eq!(closing.last(), Some(&0.0));
    }

    #[test]
    fn a_clicked_lfo_is_scrolled_into_view_on_its_tab() {
        let mut controls = Controls::default();
        controls.load(&p12_core::Program::from_bytes(&[0; 1024]).unwrap());
        controls.section = Section::Lfos;

        let ctx = egui::Context::default();
        ctx.set_fonts(crate::style::fonts(
            crate::settings::Font::Fira,
            None,
            false,
        ));
        let palette = Palette::built_in("system", true).expect("built-in theme");
        crate::style::apply(&ctx, &palette);
        // Too low for all four LFOs.
        let frame = |ctx: &egui::Context, controls: &mut Controls, events| {
            frame_of_height(ctx, controls, events, 600.0)
        };
        for _ in 0..3 {
            frame(&ctx, &mut controls, Vec::new());
        }

        let knob = param::find("lfo4.frequency").unwrap().number;
        let shown = |controls: &Controls| {
            let view = controls.drawn.view.expect("the page");
            let mut knobs = controls.drawn.knobs.iter();
            let jack = knobs.find(|j| j.parameter.number == knob);
            view.contains(jack.expect("LFO 4’s knob").centre)
        };
        assert!(!shown(&controls), "it starts below the page");

        let lfo = paths::source("LFO 4");
        let at = controls.drawn.chips[&lfo] + Vec2::new(0.0, 8.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, &mut controls, vec![egui::Event::PointerMoved(at)]);
        frame(&ctx, &mut controls, vec![button(true)]);
        frame(&ctx, &mut controls, vec![button(false)]);
        assert_eq!(controls.opened, Some(lfo));
        // The page scrolls smoothly.
        for _ in 0..120 {
            frame(&ctx, &mut controls, Vec::new());
        }
        assert!(shown(&controls));
    }

    /// The settings above the bar cover the foot of the page; the panel with the
    /// knobs stays above them, however the envelope's tab and settings were opened.
    #[test]
    fn an_opened_envelope_stays_in_view_above_its_picture() {
        for from_another_tab in [false, true] {
            let mut controls = Controls::default();
            controls.load(&p12_core::Program::from_bytes(&[0; 1024]).unwrap());
            controls.section = if from_another_tab {
                Section::Oscillators
            } else {
                Section::Envelopes
            };
            let ctx = egui::Context::default();
            ctx.set_fonts(crate::style::fonts(
                crate::settings::Font::Fira,
                None,
                false,
            ));
            let palette = Palette::built_in("system", true).expect("built-in theme");
            crate::style::apply(&ctx, &palette);
            for _ in 0..3 {
                frame(&ctx, &mut controls, Vec::new());
            }

            let envelope = paths::source("Env 4");
            let at = controls.drawn.chips[&envelope] + Vec2::new(0.0, 8.0);
            let button = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            frame(&ctx, &mut controls, vec![egui::Event::PointerMoved(at)]);
            frame(&ctx, &mut controls, vec![button(true)]);
            frame(&ctx, &mut controls, vec![button(false)]);
            assert_eq!(controls.opened, Some(envelope));
            for _ in 0..120 {
                frame(&ctx, &mut controls, Vec::new());
            }
            if from_another_tab {
                controls.section = Section::Envelopes;
                for _ in 0..120 {
                    frame(&ctx, &mut controls, Vec::new());
                }
            }

            let knob = param::find("env4.attack").unwrap().number;
            let view = controls.drawn.view.expect("the page");
            let mut knobs = controls.drawn.knobs.iter();
            let jack = knobs.find(|j| j.parameter.number == knob);
            let centre = jack.expect("Envelope 4’s knob").centre;
            assert!(
                view.shrink(20.0).contains(centre),
                "from another tab: {from_another_tab}, {centre:?} outside {view:?}"
            );

            // Once it is open, the page can be scrolled away from it.
            let wheel = egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: Vec2::new(0.0, 300.0),
                phase: egui::TouchPhase::Move,
                modifiers: Modifiers::NONE,
                source: egui::MouseWheelSource::Unknown,
            };
            let over = view.center();
            frame(
                &ctx,
                &mut controls,
                vec![egui::Event::PointerMoved(over), wheel],
            );
            for _ in 0..120 {
                frame(&ctx, &mut controls, Vec::new());
            }
            let mut knobs = controls.drawn.knobs.iter();
            let jack = knobs.find(|j| j.parameter.number == knob);
            assert!(jack.expect("Envelope 4’s knob").centre.y > centre.y + 50.0);
        }
    }

    #[test]
    fn the_clicked_cable_can_be_disabled_and_deleted_and_both_taken_back() {
        let knob = param::find("osc1.shape-mod").unwrap();
        let mut controls = Controls::default();
        controls.load(&p12_core::Program::from_bytes(&[0; 1024]).unwrap());
        for path in paths::paths() {
            controls.values.insert(path.amount.number, 0);
        }
        let lfo = paths::source("LFO 1");
        dropped(&mut controls, knob, Pos2::ZERO, lfo, &mut Vec::new());
        let amount = paths::paths()[0].amount;
        controls.values.insert(amount.number, 40);
        // What led up to here isn't part of the test.
        controls.history = Default::default();
        controls.cables = true;
        controls.section = section_of(knob).unwrap();

        let ctx = egui::Context::default();
        ctx.set_fonts(crate::style::fonts(
            crate::settings::Font::Fira,
            None,
            false,
        ));
        let palette = Palette::built_in("system", true).expect("built-in theme");
        crate::style::apply(&ctx, &palette);
        // Until the cable hangs still.
        for _ in 0..100 {
            frame(&ctx, &mut controls, Vec::new());
        }
        let key = (lfo, End::Knob(knob.number));
        let from = controls.drawn.chips[&lfo];
        let jack = controls
            .drawn
            .knobs
            .iter()
            .find(|j| j.parameter.number == knob.number);
        let belly = controls.swings[&key].belly;
        let shape = CubicBezierShape::from_points_stroke(
            curve(from, jack.expect("the knob is drawn").at, belly),
            false,
            Color32::TRANSPARENT,
            Stroke::NONE,
        );
        let at = shape.sample(0.5);

        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, &mut controls, vec![egui::Event::PointerMoved(at)]);
        frame(&ctx, &mut controls, vec![button(true)]);
        frame(&ctx, &mut controls, vec![button(false)]);
        assert_eq!(controls.pinned, Some(key));

        let value = |controls: &Controls| controls.values[&amount.number];
        let none = Modifiers::NONE;
        let ctrl = Modifiers::COMMAND;

        let sent = frame(&ctx, &mut controls, typed(Key::D, none));
        assert_eq!((value(&controls), controls.disabled()), (0, 1));
        assert_eq!(modulation::assignments(&controls).len(), 1);
        assert_eq!(sent.len(), 1);
        frame(&ctx, &mut controls, typed(Key::D, none));
        assert_eq!((value(&controls), controls.disabled()), (40, 0));
        frame(&ctx, &mut controls, typed(Key::Z, ctrl));
        assert_eq!((value(&controls), controls.disabled()), (0, 1));

        let sent = frame(&ctx, &mut controls, typed(Key::Delete, none));
        assert!(modulation::assignments(&controls).is_empty());
        assert_eq!((controls.pinned, controls.disabled()), (None, 0));
        assert!(!sent.is_empty(), "nothing went to the synth");

        // Back disabled, as it was when deleted; then enabled, then gone again.
        let sent = frame(&ctx, &mut controls, typed(Key::Z, ctrl));
        assert_eq!(modulation::assignments(&controls).len(), 1);
        assert_eq!(controls.disabled(), 1);
        assert!(!sent.is_empty(), "nothing went to the synth");
        frame(&ctx, &mut controls, typed(Key::Z, ctrl));
        assert_eq!((value(&controls), controls.disabled()), (40, 0));
        frame(&ctx, &mut controls, typed(Key::Z, ctrl | Modifiers::SHIFT));
        frame(&ctx, &mut controls, typed(Key::Z, ctrl | Modifiers::SHIFT));
        assert!(modulation::assignments(&controls).is_empty());
    }

    #[test]
    fn clicking_an_lfo_in_the_bar_shows_its_settings_where_they_are_not() {
        let rate = param::find("lfo2.frequency").unwrap();
        let mut controls = Controls::default();
        controls.load(&p12_core::Program::from_bytes(&[0; 1024]).unwrap());
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::style::fonts(
            crate::settings::Font::Fira,
            None,
            false,
        ));
        for _ in 0..3 {
            frame(&ctx, &mut controls, Vec::new());
        }
        let at = controls.drawn.chips[&paths::source("LFO 2")] + Vec2::new(0.0, 8.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, &mut controls, vec![egui::Event::PointerMoved(at)]);
        frame(&ctx, &mut controls, vec![button(true)]);
        frame(&ctx, &mut controls, vec![button(false)]);
        // Until they have slid open.
        for _ in 0..30 {
            frame(&ctx, &mut controls, Vec::new());
        }

        let rates = |controls: &Controls| {
            let knobs = controls.drawn.knobs.iter();
            knobs.filter(|j| j.parameter.number == rate.number).count()
        };
        assert_eq!(controls.section, Section::Oscillators);
        assert_eq!(rates(&controls), 1);
        let jack = controls
            .drawn
            .knobs
            .iter()
            .find(|j| j.parameter.number == rate.number);
        assert!(controls.drawn.left(jack.unwrap()).is_none());
        // Not twice on the tab that has them.
        controls.section = Section::Lfos;
        frame(&ctx, &mut controls, Vec::new());
        assert_eq!(rates(&controls), 1);
        assert!(controls.drawn.knobs.iter().all(|j| !j.fixed));
    }

    #[test]
    fn dragging_a_point_of_the_picture_sets_the_envelope() {
        let release = param::find("env3.release").unwrap();
        let mut controls = Controls::default();
        controls.load(&p12_core::Program::from_bytes(&[0; 1024]).unwrap());
        for stage in ["delay", "attack", "decay", "sustain", "release"] {
            let number = param::find(&format!("env3.{stage}")).unwrap().number;
            controls.values.insert(number, 40);
        }
        controls.opened = Some(paths::source("Env 3"));
        // On the tab with the knobs, only the picture is added.
        controls.section = Section::Envelopes;
        let ctx = egui::Context::default();
        ctx.set_fonts(crate::style::fonts(
            crate::settings::Font::Fira,
            None,
            false,
        ));
        for _ in 0..3 {
            frame(&ctx, &mut controls, Vec::new());
        }
        let knobs = controls.drawn.knobs.iter();
        let releases = knobs.filter(|j| j.parameter.number == release.number);
        assert_eq!(releases.count(), 1);

        let rect = controls.drawn.graph.expect("the picture is drawn");
        let graph = Rect::from_min_max(
            rect.min + Vec2::new(8.0, 24.0),
            rect.max - Vec2::new(8.0, 8.0),
        );
        let end = super::super::envelope::corners(graph, [40.0; 5])[5];
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(&ctx, &mut controls, vec![egui::Event::PointerMoved(end)]);
        frame(&ctx, &mut controls, vec![button(end, true)]);
        let mut sent = Vec::new();
        for step in 1..=4 {
            let to = end + Vec2::new(10.0 * step as f32, 0.0);
            sent.extend(frame(
                &ctx,
                &mut controls,
                vec![egui::Event::PointerMoved(to)],
            ));
        }
        let to = end + Vec2::new(40.0, 0.0);
        frame(&ctx, &mut controls, vec![button(to, false)]);
        assert!(controls.values[&release.number] > 60);
        assert!(!sent.is_empty(), "nothing went to the synth");

        // The whole drag is one step.
        frame(&ctx, &mut controls, typed(Key::Z, Modifiers::COMMAND));
        assert_eq!(controls.values[&release.number], 40);
    }

    #[test]
    fn the_lfos_and_envelopes_have_settings() {
        let found: Vec<String> = GROUPS
            .iter()
            .flat_map(|g| g.iter())
            .filter_map(|name| settings(paths::source(name)))
            .map(|(section, _, prefixes)| {
                assert_eq!(
                    section_of(param::find(&format!("{}amount", prefixes[0])).unwrap()),
                    Some(section)
                );
                prefixes[0].clone()
            })
            .collect();
        let expected = [
            "lfo1.", "lfo2.", "lfo3.", "lfo4.", "lpf-env.", "vca.", "env3.", "env4.",
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn every_source_has_its_own_colour() {
        let palette = Palette::built_in("system", true).expect("built-in theme");
        let last = param::find("mod1.source").unwrap().max;
        let colours: HashSet<Color32> = (1..=last).map(|s| colour(s, &palette)).collect();
        assert_eq!(colours.len(), usize::try_from(last).unwrap());
    }

    #[test]
    fn every_source_is_in_the_bar_once() {
        let mut sources: Vec<i16> = GROUPS
            .iter()
            .flat_map(|g| g.iter().map(|name| paths::source(name)))
            .collect();
        sources.sort_unstable();
        let last = param::find("mod1.source").unwrap().max;
        assert_eq!(sources, (1..=last).collect::<Vec<_>>());
    }
}
