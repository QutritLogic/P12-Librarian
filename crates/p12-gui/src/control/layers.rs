//! The sound's two layers, above the tabs: which one is shown, and a symbol
//! between them for how they share the keyboard.

use eframe::egui::{
    self, Align, Color32, CornerRadius, Layout, Popup, Pos2, Rect, Response, RichText, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};
use p12_core::param::{self, Layer, Parameter};

use super::parts::{self, Part};
use super::{Controls, Sent, change, shown, value_of};
use crate::plan;
use crate::style;
use crate::themes::Palette;

/// How wide a layer's button is. At a window's first size, the tabs just fit
/// beside them.
const BUTTON: f32 = 148.0;
/// How wide the symbol between them is.
const SYMBOL: f32 = 26.0;

/// How the layers share the keyboard, as `split.mode` has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// One is played at a time.
    Normal,
    Split,
    Stack,
}

fn parameter(name: &str) -> Option<&'static Parameter> {
    param::find(name).ok()
}

/// None while the sound isn't known.
fn mode(controls: &Controls) -> Option<Mode> {
    Some(match value_of(controls, parameter("split.mode")?)? {
        1 => Mode::Split,
        2 => Mode::Stack,
        _ => Mode::Normal,
    })
}

/// What a mode does, with the key it splits at if known.
fn explained(mode: Mode, point: Option<i16>) -> String {
    match mode {
        Mode::Normal => "Normal: one layer plays at a time".into(),
        Mode::Split => match point.and_then(|point| u8::try_from(point).ok()) {
            Some(point) => format!(
                "Split: Layer B plays from {} upwards, and Layer A below it",
                plan::note_name(point)
            ),
            None => "Split: Layer A plays the lower keys and Layer B the upper ones".into(),
        },
        Mode::Stack => "Stack: both layers play together".into(),
    }
}

/// The buttons that show the layers, and the symbol between them.
pub fn show(ui: &mut Ui, controls: &mut Controls, p: &Palette, ready: bool, sent: &mut Vec<Sent>) {
    let mode = mode(controls);
    let together = matches!(mode, Some(Mode::Split | Mode::Stack)) && !controls.stale;
    for layer in [Layer::A, Layer::B] {
        let button = layer_button(ui, controls, layer, together, p);
        if button.clicked() {
            controls.layer = Some(layer);
            controls.typing = None;
        }
        button.context_menu(|ui| {
            parts::choices(ui, controls, Part::Layer(layer), ready, sent);
            ui.separator();
            modes(ui, controls, ready, sent);
        });
        if layer == Layer::A {
            let symbol = symbol(ui, mode.filter(|_| !controls.stale), p);
            let point = parameter("split.point").and_then(|point| value_of(controls, point));
            let symbol = symbol.on_hover_text(match mode {
                Some(mode) => format!("{}.\nClick to change it.", explained(mode, point)),
                None => "How the layers share the keyboard.\nClick to choose.".into(),
            });
            Popup::menu(&symbol).show(|ui| modes(ui, controls, ready, sent));
        }
    }
}

/// The modes to choose from, in a menu.
fn modes(ui: &mut Ui, controls: &mut Controls, ready: bool, sent: &mut Vec<Sent>) {
    let Some(parameter) = parameter("split.mode") else {
        return;
    };
    let now = mode(controls);
    let point = self::parameter("split.point").and_then(|point| value_of(controls, point));
    let known = controls.name.is_some() && !controls.stale;
    ui.add_enabled_ui(ready && known, |ui| {
        let all = [Mode::Normal, Mode::Split, Mode::Stack];
        for ((value, name), mode) in (0..).zip(parameter.values).zip(all) {
            let choice = ui
                .selectable_label(now == Some(mode), shown(name))
                .on_hover_text(explained(mode, point));
            if choice.clicked() {
                // A step of its own to undo.
                controls.history.close();
                change(controls, parameter, Some(value), sent);
                controls.history.close();
                ui.close();
            }
        }
    });
}

/// The button that shows a layer, with the layer's name; outlined when it plays
/// together with the other. Always as wide, so that the tabs after it stay put.
fn layer_button(
    ui: &mut Ui,
    controls: &Controls,
    layer: Layer,
    together: bool,
    p: &Palette,
) -> Response {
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
    let size = Vec2::new(BUTTON, ui.spacing().interact_size.y);
    let mut button = if name.is_empty() {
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
        if on { button.fill(p.accent) } else { button }
    };
    if on || together {
        button = button.stroke(Stroke::new(1.0, p.accent));
    }
    let response = ui
        .allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            ui.add(button.truncate().min_size(size))
        })
        .inner;
    let what = if name.is_empty() {
        format!("Show Layer {letter}")
    } else {
        format!("Show Layer {letter}: {name}")
    };
    response.on_hover_text(format!("{what}\nRight-click to copy or paste all of it"))
}

/// A sheet for one layer; one cut in two when they are split, and one on top of
/// the other when they are stacked. Then it is also tied to both buttons.
fn symbol(ui: &mut Ui, mode: Option<Mode>, p: &Palette) -> Response {
    let size = Vec2::new(SYMBOL, ui.spacing().interact_size.y);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let name = match mode {
        Some(Mode::Split) => "Layers: Split",
        Some(Mode::Stack) => "Layers: Stack",
        Some(Mode::Normal) => "Layers: Normal",
        None => "Layers",
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let painter = ui.painter();
    if response.hovered() || response.has_focus() {
        painter.rect_filled(rect, 4.0, p.surface_2);
    }
    let centre = rect.center();
    let sheet = |x: f32, y: f32, size: Vec2| {
        Rect::from_center_size(Pos2::new(centre.x + x, centre.y + y), size)
    };
    let outline = |sheet: Rect, colour: Color32| {
        let stroke = Stroke::new(1.5, colour);
        painter.rect_stroke(sheet, 2.0, stroke, StrokeKind::Inside);
    };
    let tie = |sheets: Rect| {
        // Up to the buttons, past the gaps beside the symbol.
        let gap = ui.spacing().item_spacing.x;
        let stroke = Stroke::new(1.5, p.accent);
        painter.hline(rect.left() - gap..=sheets.left(), centre.y, stroke);
        painter.hline(sheets.right()..=rect.right() + gap, centre.y, stroke);
    };
    match mode {
        Some(Mode::Split) => {
            let whole = sheet(0.0, 0.0, Vec2::new(20.0, 12.0));
            let lower = whole.with_max_x(centre.x - 1.0);
            let upper = whole.with_min_x(centre.x + 1.0);
            let left = CornerRadius {
                nw: 2,
                sw: 2,
                ..CornerRadius::ZERO
            };
            painter.rect_filled(lower, left, p.accent);
            outline(upper, p.accent);
            tie(whole);
        }
        Some(Mode::Stack) => {
            let size = Vec2::new(14.0, 9.0);
            let (under, over) = (sheet(3.0, 2.5, size), sheet(-3.0, -2.5, size));
            outline(under, p.accent);
            // Apart from the one under it.
            painter.rect_filled(over.expand(1.5), 3.0, p.bg);
            painter.rect_filled(over, 2.0, p.accent);
            tie(under.union(over));
        }
        _ => outline(sheet(0.0, 0.0, Vec2::new(14.0, 9.0)), p.muted),
    }
    response
}

#[cfg(test)]
mod tests {
    use p12_core::Program;

    use super::*;

    #[test]
    fn the_mode_is_told_from_the_sound() {
        let mut controls = Controls::default();
        assert_eq!(mode(&controls), None);
        let mut sound = Program::from_bytes(&[0; 1024]).unwrap();
        let number = parameter("split.mode").unwrap().number;
        for (value, expected) in [(0, Mode::Normal), (1, Mode::Split), (2, Mode::Stack)] {
            sound.set_value(number, value);
            controls.load(&sound);
            // It is the same for both layers.
            for layer in [Layer::A, Layer::B] {
                controls.layer = Some(layer);
                assert_eq!(mode(&controls), Some(expected));
            }
            let name = parameter("split.mode").unwrap().values[value as usize];
            assert!(explained(expected, Some(60)).starts_with(&shown(name)));
        }
        assert!(explained(Mode::Split, Some(60)).contains("from C3 upwards"));
    }
}
