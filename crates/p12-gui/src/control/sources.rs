//! The bar of modulation sources along the bottom of the Controls page, from
//! which one is dragged onto a knob, and the cables from there to what each
//! modulates.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CursorIcon, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
    ecolor::Hsva, epaint::CubicBezierShape,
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
/// How long the notice that no slot is free stays.
const NOTICE: Duration = Duration::from_secs(4);

/// What is carried while a source is dragged.
#[derive(Clone, Copy)]
pub struct Dragged(pub i16);

/// A knob that can have cables, as drawn this frame.
pub struct Jack {
    pub parameter: &'static Parameter,
    /// Where its cables end.
    pub at: Pos2,
}

/// Where things were drawn this frame, for the cables.
#[derive(Default)]
pub struct Drawn {
    pub knobs: Vec<Jack>,
    chips: HashMap<i16, Pos2>,
    pub tabs: HashMap<Section, Pos2>,
    /// The part of the page the knobs scroll in.
    pub view: Option<Rect>,
    hovered_source: Option<i16>,
    pub hovered_knob: Option<u16>,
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
                let tip = "Show what each source modulates as cables";
                if ui
                    .add(style::toggle(text, controls.cables, p))
                    .on_hover_text(tip)
                    .clicked()
                {
                    controls.cables = !controls.cables;
                }
                let full = controls.notice.filter(|since| since.elapsed() < NOTICE);
                let (text, colour) = match full {
                    Some(since) => {
                        ui.ctx().request_repaint_after(NOTICE - since.elapsed());
                        let text = format!("All {} slots are in use.", paths::SLOTS);
                        (text, p.danger)
                    }
                    None => ("Drag onto a knob.".into(), p.muted),
                };
                ui.label(RichText::new(text).size(style::SMALL).color(colour));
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
    }
    response.on_hover_text("Drag onto a knob, or click to set its amounts.");
}

struct Cable {
    from: Pos2,
    to: Pos2,
    source: i16,
    /// The knob it ends at; none for a tab.
    knob: Option<u16>,
    /// Through a destination shared with other knobs.
    shared: bool,
    /// The knob is scrolled out of view.
    away: bool,
}

/// The cables to the knobs on this tab, and to the tabs with the others.
fn assigned(controls: &Controls) -> Vec<Cable> {
    let drawn = &controls.drawn;
    let mut cables = Vec::new();
    for jack in &drawn.knobs {
        let own = paths::destinations(jack.parameter).first().copied();
        for modulation in modulation::on(controls, jack.parameter) {
            let Some(&from) = drawn.chips.get(&modulation.source) else {
                continue;
            };
            let mut to = jack.at;
            if let Some(view) = drawn.view {
                to.y = to.y.clamp(view.top(), view.bottom());
            }
            cables.push(Cable {
                from,
                to,
                source: modulation.source,
                knob: Some(jack.parameter.number),
                shared: own != Some(modulation.destination),
                away: to != jack.at,
            });
        }
    }
    let mut tabs = HashSet::new();
    for assignment in modulation::assignments(controls) {
        let amount = paths::paths()[assignment.path].amount.number;
        for parameter in param::parameters() {
            if parameter.number == amount
                || !paths::destinations(parameter).contains(&assignment.destination)
            {
                continue;
            }
            let Some(section) = section_of(parameter).filter(|&s| s != controls.section) else {
                continue;
            };
            let ends = (
                drawn.chips.get(&assignment.source),
                drawn.tabs.get(&section),
            );
            if let (Some(&from), Some(&to)) = ends
                && tabs.insert((assignment.source, section))
            {
                cables.push(Cable {
                    from,
                    to,
                    source: assignment.source,
                    knob: None,
                    shared: false,
                    away: false,
                });
            }
        }
    }
    cables
}

/// A hanging cable with a plug at each end.
fn draw(painter: &egui::Painter, from: Pos2, to: Pos2, width: f32, colour: Color32) {
    let along = to - from;
    let sag = Vec2::new(0.0, 30.0 + along.length() * 0.18);
    let points = [
        from,
        from + along * 0.25 + sag,
        from + along * 0.75 + sag,
        to,
    ];
    painter.add(CubicBezierShape::from_points_stroke(
        points,
        false,
        Color32::TRANSPARENT,
        Stroke::new(width, colour),
    ));
    painter.circle_filled(from, width + 1.0, colour);
    painter.circle_filled(to, width + 1.0, colour);
}

/// Draws the cables over the page, and the one being dragged. Pointing at a
/// source or a knob, or clicking a source, makes its cables stand out.
pub fn cables(ui: &Ui, controls: &Controls, p: &Palette) {
    let drawn = &controls.drawn;
    if controls.cables {
        let cables = assigned(controls);
        let source = drawn.hovered_source.or(controls.focus);
        let lit = |c: &Cable| {
            source == Some(c.source) || (c.knob.is_some() && c.knob == drawn.hovered_knob)
        };
        let any = cables.iter().any(lit);
        for cable in &cables {
            let (mut width, mut opacity) = match (any, lit(cable)) {
                (true, true) => (3.5, 1.0),
                (true, false) => (2.5, 0.12),
                (false, _) => (3.0, 0.6),
            };
            if cable.shared {
                width *= 0.5;
            }
            if cable.away {
                opacity *= 0.5;
            }
            let colour = colour(cable.source, p).gamma_multiply(opacity);
            draw(ui.painter(), cable.from, cable.to, width, colour);
        }
    }
    if let Some(source) = dragged(ui.ctx())
        && let (Some(&from), Some(to)) = (drawn.chips.get(&source), ui.ctx().pointer_interact_pos())
    {
        draw(ui.painter(), from, to, 3.5, colour(source, p));
    }
}

/// Assigns a source dropped on a knob, or says that no slot is free.
pub fn dropped(
    controls: &mut Controls,
    parameter: &Parameter,
    source: i16,
    sent: &mut Vec<super::Sent>,
) {
    let Some(&destination) = paths::destinations(parameter).first() else {
        return;
    };
    if !modulation::add(controls, parameter, (source, destination), sent) {
        controls.notice = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
