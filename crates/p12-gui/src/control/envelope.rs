//! The picture of an envelope above the source bar, whose points can be dragged
//! to set it. It shows how the settings compare, not times in seconds.

use eframe::egui::{
    Align2, Color32, CursorIcon, Mesh, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2,
};
use p12_core::param::{self, Parameter};

use super::{Controls, Sent, change, pointing_of, value_of};
use crate::style;
use crate::themes::Palette;

/// The settings pictured, by the end of their names.
const STAGES: [&str; 5] = ["delay", "attack", "decay", "sustain", "release"];
const DELAY: usize = 0;
const ATTACK: usize = 1;
const DECAY: usize = 2;
const SUSTAIN: usize = 3;
const RELEASE: usize = 4;

/// The most a stage can be.
const FULL: f32 = 127.0;
/// How much of the width the held note takes, which no setting changes.
const HELD: f32 = 0.12;
/// How near a point the pointer takes hold of it.
const REACH: f32 = 20.0;
/// How much slower a point follows with Shift held.
const FINE: f32 = 6.0;

/// A point that can be dragged.
struct Handle {
    /// Its place among the corners.
    corner: usize,
    /// The stage set by moving it sideways, and up and down.
    across: usize,
    up: Option<usize>,
}

const HANDLES: [Handle; 4] = [
    Handle {
        corner: 1,
        across: DELAY,
        up: None,
    },
    Handle {
        corner: 2,
        across: ATTACK,
        up: None,
    },
    Handle {
        corner: 3,
        across: DECAY,
        up: Some(SUSTAIN),
    },
    Handle {
        corner: 5,
        across: RELEASE,
        up: None,
    },
];

/// The widest one timed stage is drawn.
fn stage_width(graph: Rect) -> f32 {
    graph.width() * (1.0 - HELD) / 4.0
}

/// Where the envelope turns: the start, the end of the delay, the peak, where
/// the sustain begins and ends, and the end.
pub fn corners(graph: Rect, values: [f32; 5]) -> [Pos2; 6] {
    let wide = |stage: usize| values[stage] / FULL * stage_width(graph);
    let level = graph.bottom() - values[SUSTAIN] / FULL * graph.height();
    let start = graph.left_bottom();
    let delayed = start + Vec2::new(wide(DELAY), 0.0);
    let peak = Pos2::new(delayed.x + wide(ATTACK), graph.top());
    let held = Pos2::new(peak.x + wide(DECAY), level);
    let let_go = Pos2::new(held.x + graph.width() * HELD, level);
    let end = Pos2::new(let_go.x + wide(RELEASE), graph.bottom());
    [start, delayed, peak, held, let_go, end]
}

/// The outline through the corners, falling quickly at first as envelopes do.
fn outline(corners: [Pos2; 6]) -> Vec<Pos2> {
    let [start, delayed, peak, held, let_go, end] = corners;
    let fall = |from: Pos2, to: Pos2| {
        (1..=16).map(move |i| {
            let part = i as f32 / 16.0;
            Pos2::new(
                from.x + (to.x - from.x) * part,
                to.y + (from.y - to.y) * (1.0 - part) * (1.0 - part),
            )
        })
    };
    let mut line = vec![start, delayed, peak];
    line.extend(fall(peak, held));
    line.push(let_go);
    line.extend(fall(let_go, end));
    line
}

/// The handle under the pointer, if any: the nearest, and the later of two in
/// the same place.
fn handle_at(corners: &[Pos2; 6], at: Pos2) -> Option<usize> {
    (0..HANDLES.len())
        .rev()
        .map(|i| (i, corners[HANDLES[i].corner].distance(at)))
        .filter(|&(_, distance)| distance <= REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// What is being dragged, and how far its two settings have come.
#[derive(Clone, Copy)]
struct Held {
    handle: usize,
    across: f32,
    up: f32,
}

/// The picture of the envelope whose parameters' names start with `prefix`.
/// Returns where it is, so that a click on it isn't taken for one on a cable.
pub fn show(
    ui: &mut Ui,
    controls: &mut Controls,
    prefix: &str,
    colour: Color32,
    width: f32,
    p: &Palette,
    sent: &mut Vec<Sent>,
) -> Rect {
    let size = Vec2::new(width, super::CELL.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    ui.painter().rect(
        rect,
        4.0,
        p.surface_2,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let parameters: Vec<&'static Parameter> = STAGES
        .iter()
        .filter_map(|stage| param::find(&format!("{prefix}{stage}")).ok())
        .collect();
    let Ok(parameters) = <[&Parameter; 5]>::try_from(parameters) else {
        return rect;
    };
    // Room for the words above, and for the points at the edges.
    let graph = Rect::from_min_max(
        rect.min + Vec2::new(8.0, 24.0),
        rect.max - Vec2::new(8.0, 8.0),
    );
    let values = parameters.map(|parameter| value_of(controls, parameter));
    // Nothing to picture until it has been read.
    if values.iter().any(Option::is_none) {
        return rect;
    }
    let shown = parameters.map(|parameter| pointing_of(controls, parameter).unwrap_or(0.0));
    let at = corners(graph, shown);

    let id = response.id.with("held");
    if response.drag_started_by(PointerButton::Primary) {
        let press = ui.input(|i| i.pointer.press_origin());
        let found = press.and_then(|press| handle_at(&at, press));
        let value = |stage: usize| f32::from(values[stage].unwrap_or(0));
        let held = found.map(|handle| Held {
            handle,
            across: value(HANDLES[handle].across),
            up: HANDLES[handle].up.map_or(0.0, value),
        });
        ui.data_mut(|d| d.insert_temp(id, held));
    }
    let mut held = ui
        .data(|d| d.get_temp::<Option<Held>>(id))
        .flatten()
        .filter(|_| response.dragged_by(PointerButton::Primary));
    if let Some(held) = &mut held {
        let fine = if ui.input(|i| i.modifiers.shift) {
            FINE
        } else {
            1.0
        };
        let delta = response.drag_delta() / fine;
        let handle = &HANDLES[held.handle];
        held.across = (held.across + delta.x / stage_width(graph) * FULL).clamp(0.0, FULL);
        held.up = (held.up - delta.y / graph.height() * FULL).clamp(0.0, FULL);
        let across = held.across.round() as i16;
        change(controls, parameters[handle.across], Some(across), sent);
        if let Some(stage) = handle.up {
            let up_to = held.up.round() as i16;
            change(controls, parameters[stage], Some(up_to), sent);
        }
        ui.data_mut(|d| d.insert_temp(id, Some(*held)));
    }

    let over = held
        .map(|held| held.handle)
        .or_else(|| response.hover_pos().and_then(|pos| handle_at(&at, pos)));
    if let Some(handle) = over {
        ui.ctx().set_cursor_icon(match HANDLES[handle].up {
            Some(_) => CursorIcon::Move,
            None => CursorIcon::ResizeHorizontal,
        });
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let line = outline(at);
        // Faintly filled down to the floor.
        let mut fill = Mesh::default();
        let faint = colour.gamma_multiply(0.15);
        for pair in line.windows(2) {
            let first = fill.vertices.len() as u32;
            for pos in [
                pair[0],
                pair[1],
                Pos2::new(pair[1].x, graph.bottom()),
                Pos2::new(pair[0].x, graph.bottom()),
            ] {
                fill.colored_vertex(pos, faint);
            }
            fill.add_triangle(first, first + 1, first + 2);
            fill.add_triangle(first, first + 2, first + 3);
        }
        painter.add(Shape::mesh(fill));
        painter.add(Shape::line(line, Stroke::new(2.0, colour)));
        for (i, handle) in HANDLES.iter().enumerate() {
            let radius = if over == Some(i) { 6.0 } else { 4.0 };
            painter.circle_filled(at[handle.corner], radius, colour);
        }
        let now = |stage: usize| {
            let value = value_of(controls, parameters[stage]).unwrap_or(0);
            let mut name = STAGES[stage].to_string();
            name[..1].make_ascii_uppercase();
            format!("{name} {value}")
        };
        let (text, ink) = match over.map(|i| &HANDLES[i]) {
            Some(handle) => {
                let mut text = now(handle.across);
                if let Some(up) = handle.up {
                    text = format!("{text}, {}", now(up).to_lowercase());
                }
                (text, p.text)
            }
            None => ("Drag the points.".into(), p.muted),
        };
        let corner = rect.min + Vec2::new(8.0, 5.0);
        painter.text(
            corner,
            Align2::LEFT_TOP,
            text,
            style::body(style::SMALL),
            ink,
        );
    }
    rect
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRAPH: Rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(400.0, 60.0));

    #[test]
    fn the_longest_envelope_just_fits() {
        let at = corners(GRAPH, [FULL; 5]);
        assert!((at[5].x - GRAPH.right()).abs() < 0.01);
        assert_eq!(at[3].y, GRAPH.top());
        let none = corners(GRAPH, [0.0; 5]);
        assert_eq!(none[1], GRAPH.left_bottom());
        assert_eq!(none[2], GRAPH.left_top());
        assert_eq!(none[3].y, GRAPH.bottom());
    }

    #[test]
    fn the_nearest_point_is_taken_hold_of() {
        let at = corners(GRAPH, [20.0, 60.0, 40.0, 64.0, 50.0]);
        for (i, handle) in HANDLES.iter().enumerate() {
            let near = at[handle.corner] + Vec2::new(3.0, 3.0);
            assert_eq!(handle_at(&at, near), Some(i));
        }
        assert_eq!(handle_at(&at, Pos2::new(390.0, 0.0)), None);
        // With no decay and full sustain, the point after the peak is on it.
        let at = corners(GRAPH, [20.0, 60.0, 0.0, FULL, 50.0]);
        assert_eq!(handle_at(&at, at[2]), Some(2));
    }
}
