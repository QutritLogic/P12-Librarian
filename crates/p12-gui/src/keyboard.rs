//! The keyboard panel above the status bar: keys to play with the mouse or the
//! computer's keyboard, and the choice of a MIDI keyboard to pass through to
//! the synth.

use std::collections::HashMap;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, Event, Id, Key, Layout, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::app::{App, Page};
use crate::play::CENTRE;
use crate::style;
use crate::themes::Palette;

/// The panel's height.
const HEIGHT: f32 = 200.0;
/// And with the keys folded away.
const FOLDED: f32 = 42.0;
/// The width of the pitch bend and mod wheel sliders, and the room between them.
const WHEEL: f32 = 30.0;
/// The keys' own colours, the same in every theme.
const IVORY: Color32 = Color32::from_rgb(0xE9, 0xE7, 0xE5);
const IVORY_SHADE: Color32 = Color32::from_rgb(0xC9, 0xC6, 0xC2);
const EBONY: Color32 = Color32::from_rgb(0x07, 0x07, 0x08);
const EBONY_FACE: Color32 = Color32::from_rgb(0x39, 0x37, 0x36);
/// The light on a black key's lower end.
const GLINT: Color32 = Color32::from_rgb(0x74, 0x71, 0x6E);
/// What the keys sit in, and the strip along its front.
const BED: Color32 = Color32::from_rgb(0x0A, 0x0A, 0x0B);
const RAIL: Color32 = Color32::from_rgb(0x24, 0x24, 0x26);
/// Seconds for it to slide open or shut, as the settings on the Controls page.
const SLIDE: f32 = 0.18;
/// The width a white key has when the window is wide enough.
const KEY_WIDTH: f32 = 30.0;
/// The octaves the panel's lowest C goes between; the synth's middle C is C3.
pub const OCTAVES: std::ops::RangeInclusive<i8> = -2..=6;
/// The computer's keys that play, as on a piano from C: the row from A for the
/// white keys, the row above for the black.
const PLAYING: [(Key, &str); 16] = [
    (Key::A, "A"),
    (Key::W, "W"),
    (Key::S, "S"),
    (Key::E, "E"),
    (Key::D, "D"),
    (Key::F, "F"),
    (Key::T, "T"),
    (Key::G, "G"),
    (Key::Y, "Y"),
    (Key::H, "H"),
    (Key::U, "U"),
    (Key::J, "J"),
    (Key::K, "K"),
    (Key::O, "O"),
    (Key::L, "L"),
    (Key::P, "P"),
];

/// What the panel holds down.
#[derive(Default)]
pub struct State {
    /// The computer's keys held, and the note each plays: the octave may change
    /// before it is let go.
    computer: HashMap<Key, u8>,
    mouse: Option<u8>,
    /// The pitch bend slider is being held away from the middle.
    bending: bool,
}

impl State {
    fn holds(&self, note: u8) -> bool {
        self.mouse == Some(note) || self.computer.values().any(|&n| n == note)
    }
}

/// The lowest note shown, a C.
fn lowest(octave: i8) -> u8 {
    u8::try_from((i16::from(octave) + 2) * 12).unwrap_or(0)
}

/// A MIDI port's name without the numbers ALSA adds, which change from one
/// plugging in to the next.
pub fn port_stem(name: &str) -> &str {
    match name.rsplit_once(' ') {
        Some((stem, numbers))
            if numbers.split_once(':').is_some_and(|(client, port)| {
                client.parse::<u32>().is_ok() && port.parse::<u32>().is_ok()
            }) =>
        {
            stem
        }
        _ => name,
    }
}

/// A port's name without the device's said again before it, as ALSA gives it.
fn shown(name: &str) -> &str {
    match name.split_once(':') {
        Some((device, port)) if port.starts_with(device) => port,
        _ => name,
    }
}

/// Whether an input can be passed through to the synth: not the synth itself,
/// which would play what it is sent, nor the app.
fn passable(name: &str) -> bool {
    let name = name.to_lowercase();
    !name.contains("prophet 12") && !name.contains("p12-studio")
}

fn press(app: &App, note: u8) {
    let velocity = app.settings.keyboard_velocity;
    app.backend.play(&[0x90, note, velocity]);
}

/// Lets `note` go, unless something else here still holds it.
fn lift(app: &App, note: u8) {
    if !app.keyboard.holds(note) {
        app.backend.play(&[0x80, note, 0]);
    }
}

/// Lets go of everything held here.
fn lift_all(app: &mut App) {
    let held = std::mem::take(&mut app.keyboard);
    for note in held.computer.into_values().chain(held.mouse) {
        app.backend.play(&[0x80, note, 0]);
    }
    if held.bending {
        bend(app, CENTRE);
    }
}

fn bend(app: &App, to: u16) {
    app.backend
        .play(&[0xE0, (to & 0x7F) as u8, (to >> 7 & 0x7F) as u8]);
}

/// Whether the keys are there to be played.
fn keys_out(app: &App) -> bool {
    app.settings.keyboard_shown && !app.settings.keyboard_folded
}

/// Lets go of what is held here once the window has lost the focus. For
/// `App::logic`: on another workspace the window isn't drawn, so
/// `computer_keys` doesn't run until it is back.
pub fn lift_unfocused(ctx: &egui::Context, app: &mut App) {
    // `raw`: the rest of the input is that of the last frame drawn.
    if !ctx.input(|i| i.raw.focused) {
        lift_all(app);
    }
}

/// Whether a key is left to the cables rather than played: D, by its letter as
/// for other shortcuts, disables those selected.
fn for_cables(key: Key, selected: bool) -> bool {
    selected && key == Key::D
}

/// Plays from the computer's keyboard while the keys are out, taking those
/// keys from the shortcuts. Ctrl, Alt and Command shortcuts work as always, and
/// D works on the cables while any are selected.
pub fn computer_keys(ctx: &egui::Context, app: &mut App) {
    // Their release isn't told to a window that has lost the focus.
    if !keys_out(app) || !ctx.input(|i| i.focused) {
        lift_all(app);
        return;
    }
    // Not while typing somewhere, nor over a dialog or menu.
    let free = app.takes_keys() && ctx.memory(|m| m.focused().is_none());
    let cables = app.page == Page::Controls && app.controls.cables_selected();
    let events = ctx.input(|i| i.events.clone());
    let mut taken = Vec::new();
    for (at, event) in events.iter().enumerate() {
        let &Event::Key {
            key,
            physical_key,
            pressed,
            repeat,
            modifiers,
        } = event
        else {
            continue;
        };
        let left = for_cables(key, cables);
        // By where the key is, whatever the layout puts on it.
        let key = physical_key.unwrap_or(key);
        if !pressed {
            if let Some(note) = app.keyboard.computer.remove(&key) {
                lift(app, note);
                taken.push(at);
            }
            continue;
        }
        if !free || left || modifiers.command || modifiers.ctrl || modifiers.alt {
            continue;
        }
        let octave = app.settings.keyboard_octave;
        let velocity = app.settings.keyboard_velocity;
        match key {
            Key::Z if !repeat => app.update_settings(|s| s.keyboard_octave = octave - 1),
            Key::X if !repeat => app.update_settings(|s| s.keyboard_octave = octave + 1),
            Key::C => app.update_settings(|s| s.keyboard_velocity = velocity.saturating_sub(10)),
            Key::V => app.update_settings(|s| s.keyboard_velocity = velocity.saturating_add(10)),
            Key::Z | Key::X => {}
            _ => {
                let Some(step) = PLAYING.iter().position(|&(k, _)| k == key) else {
                    continue;
                };
                let note = lowest(octave).saturating_add(step as u8).min(127);
                if !repeat && !app.keyboard.computer.contains_key(&key) {
                    app.keyboard.computer.insert(key, note);
                    press(app, note);
                }
            }
        }
        taken.push(at);
    }
    if !taken.is_empty() {
        ctx.input_mut(|i| {
            let mut at = 0;
            i.events.retain(|_| {
                at += 1;
                !taken.contains(&(at - 1))
            });
        });
    }
}

/// The panel, sliding up from above the status bar when asked for. Its keys fold
/// away downwards.
pub fn panel(ui: &mut Ui, app: &mut App) {
    let slide = |id: &str, on: bool| {
        ui.ctx().animate_bool_with_time_and_easing(
            Id::unique(id),
            on,
            SLIDE,
            egui::emath::easing::cubic_out,
        )
    };
    let open = slide("keyboard slide", app.settings.keyboard_shown);
    let out = slide("keyboard fold", !app.settings.keyboard_folded);
    let height = FOLDED + (HEIGHT - FOLDED) * out;
    if open <= 0.0 {
        return;
    }
    let p = app.palette;
    egui::Panel::bottom("keyboard")
        .frame(egui::Frame::NONE.fill(p.surface))
        .resizable(false)
        .exact_size(height * open)
        .show(ui, |ui| {
            let size = Vec2::new(ui.available_width(), height * open);
            let (space, _) = ui.allocate_exact_size(size, Sense::hover());
            // Drawn whole from the top of the space, and cut off at its bottom.
            let whole = Rect::from_min_size(space.min, Vec2::new(space.width(), HEIGHT));
            let inside = whole.shrink2(Vec2::new(16.0, 8.0));
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(inside));
            ui.set_clip_rect(space.intersect(ui.clip_rect()));
            controls(&mut ui, app, &p);
            if out > 0.0 {
                ui.add_space(8.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    wheels(ui, app, &p);
                    keys(ui, app, &p);
                });
            }
        });
}

/// The row above the keys.
fn controls(ui: &mut Ui, app: &mut App, p: &Palette) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(RichText::new("Keyboard").font(style::bold(style::BODY)))
            .on_hover_text(
                "Click or drag across the keys, or play with the computer's A to P, the black \
                 keys in the row above. Z and X change the octave, C and V the velocity. The \
                 letters show while the pointer is over the keys.",
            );
        input_choice(ui, app, p);
        ui.add_space(8.0);

        // These say how the keys here play, so they fold away with them.
        let folded = app.settings.keyboard_folded;
        if !folded {
            octave_and_velocity(ui, app);
            ui.add_space(8.0);
        }
        let on = app.backend.holding();
        let tip = "Notes let go keep sounding until Hold is turned off.\n\
                   This is the app's own, not the synth's Hold button";
        let button = style::toggle(RichText::new("Hold"), on, p);
        if ui
            .add_enabled(app.connected, button)
            .on_hover_text(tip)
            .clicked()
        {
            app.backend.set_hold(!on);
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let tip = if folded {
                "Bring the keys back"
            } else {
                "Fold the keys away; Hold and Input carry on (Ctrl+K closes)"
            };
            if fold_button(ui, folded).on_hover_text(tip).clicked() {
                app.update_settings(|s| s.keyboard_folded = !folded);
            }
            let (hint, colour) = match &app.keyboard_error {
                Some(error) => (error.as_str(), p.danger),
                None if !app.connected => ("Connect to the synth to play.", p.muted),
                None => ("", p.muted),
            };
            let hint = RichText::new(hint).size(style::SMALL).color(colour);
            ui.add(egui::Label::new(hint).truncate());
        });
    });
}

/// The octave the keys start at and how hard they are played.
fn octave_and_velocity(ui: &mut Ui, app: &mut App) {
    let mut octave = app.settings.keyboard_octave;
    ui.label("Octave");
    let lower = ui.small_button("−").on_hover_text("An octave down (Z)");
    ui.label(format!("C{octave}"));
    let higher = ui.small_button("+").on_hover_text("An octave up (X)");
    octave += i8::from(higher.clicked()) - i8::from(lower.clicked());
    if octave != app.settings.keyboard_octave {
        app.update_settings(|s| s.keyboard_octave = octave);
    }
    ui.add_space(8.0);

    ui.label("Velocity");
    let mut velocity = app.settings.keyboard_velocity;
    let value = egui::DragValue::new(&mut velocity).range(1..=127);
    ui.add(value)
        .on_hover_text("How hard these keys are played (C and V)");
    if velocity != app.settings.keyboard_velocity {
        app.update_settings(|s| s.keyboard_velocity = velocity);
    }
}

/// A button with two chevrons, pointing down to fold the keys away and up to
/// bring them back.
fn fold_button(ui: &mut Ui, folded: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(28.0, 20.0), Sense::click());
    let look = ui.style().interact(&response);
    ui.painter().rect(
        rect,
        look.corner_radius,
        look.weak_bg_fill,
        look.bg_stroke,
        StrokeKind::Inside,
    );
    let down = if folded { -2.5 } else { 2.5 };
    for middle in [-3.0, 3.0] {
        let at = rect.center() + Vec2::new(0.0, middle);
        let chevron = vec![
            at + Vec2::new(-5.0, -down),
            at + Vec2::new(0.0, down),
            at + Vec2::new(5.0, -down),
        ];
        ui.painter()
            .line(chevron, Stroke::new(1.5, look.fg_stroke.color));
    }
    response
}

const CLOCK_TIP: &str = "The synth's arpeggiator, and its delays and LFOs with Sync on, follow the \
    tempo of the keyboard or sequencer. In the synth's Global settings, Clock mode has to be Slave \
    or Slave thru, and Clock cable the connection this app uses.";

/// The keyboard passed through to the synth: a MIDI plug, coloured by how it
/// stands, which opens the list of them.
fn input_choice(ui: &mut Ui, app: &mut App, p: &Palette) {
    let names: Vec<String> = app
        .input_names()
        .filter(|name| passable(name))
        .map(|name| port_stem(name).to_string())
        .collect();
    let mut chosen = app.settings.keyboard_input.clone();
    let mut clock = app.settings.keyboard_clock;
    let (colour, state, problem) = match &chosen {
        None => (p.muted, "No MIDI keyboard chosen.".to_string(), false),
        Some(name) if !names.contains(name) => {
            let state = format!("{} isn't plugged in.", shown(name));
            (p.danger, state, true)
        }
        Some(name) => match &app.keyboard_error {
            Some(error) => (p.danger, error.clone(), true),
            None => {
                let clock = if app.settings.keyboard_clock {
                    ", with its clock"
                } else {
                    ""
                };
                let state = format!("{} plays through to the synth{clock}.", shown(name));
                (p.ok, state, false)
            }
        },
    };
    let tip = format!(
        "{state}\nClick to choose a MIDI keyboard or controller plugged into the computer. It stays \
         on while this panel is closed."
    );
    let response = plug_button(ui, colour).on_hover_text(tip);
    egui::Popup::menu(&response).show(|ui| {
        ui.set_min_width(240.0);
        ui.label(style::muted("MIDI keyboard", p).size(style::SMALL));
        if problem {
            ui.label(RichText::new(&state).color(p.danger));
        }
        ui.selectable_value(&mut chosen, None, "None");
        for name in &names {
            ui.selectable_value(&mut chosen, Some(name.clone()), shown(name));
        }
        ui.separator();
        ui.add_enabled_ui(chosen.is_some(), |ui| {
            ui.checkbox(&mut clock, "Pass on its clock")
                .on_hover_text(CLOCK_TIP);
        });
    });
    if chosen != app.settings.keyboard_input || clock != app.settings.keyboard_clock {
        app.update_settings(|s| {
            s.keyboard_input = chosen;
            s.keyboard_clock = clock;
        });
    }
}

/// A button showing the end of a MIDI cable: a ring with its five pins.
fn plug_button(ui: &mut Ui, colour: Color32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(28.0, 22.0), Sense::click());
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "MIDI keyboard input"));
    if response.hovered() || response.has_focus() {
        let look = ui.style().interact(&response);
        ui.painter()
            .rect_filled(rect, look.corner_radius, look.weak_bg_fill);
    }
    let middle = rect.center();
    ui.painter()
        .circle_stroke(middle, 8.0, Stroke::new(1.5, colour));
    for degrees in [0.0_f32, 45.0, 90.0, 135.0, 180.0] {
        let at = middle + Vec2::angled(degrees.to_radians()) * 4.5;
        ui.painter().circle_filled(at, 1.2, colour);
    }
    response
}

/// A key as drawn: its note and place.
struct Drawn {
    note: u8,
    black: bool,
    rect: Rect,
}

fn is_black(note: u8) -> bool {
    matches!(note % 12, 1 | 3 | 6 | 8 | 10)
}

/// The keys from `from` that fit in `area`, the black ones last as they lie on
/// the white.
fn layout(from: u8, area: Rect) -> Vec<Drawn> {
    let count = (area.width() / KEY_WIDTH).floor().max(8.0);
    let width = area.width() / count;
    let (mut white, mut black) = (Vec::new(), Vec::new());
    let mut x = area.left();
    for note in from..=127 {
        if is_black(note) {
            let size = Vec2::new(width * 0.57, area.height() * 0.62);
            let min = Pos2::new(x - size.x / 2.0, area.top());
            black.push(Drawn {
                note,
                black: true,
                rect: Rect::from_min_size(min, size),
            });
        } else {
            if white.len() as f32 >= count {
                break;
            }
            let min = Pos2::new(x, area.top());
            white.push(Drawn {
                note,
                black: false,
                rect: Rect::from_min_size(min, Vec2::new(width, area.height())),
            });
            x += width;
        }
    }
    // Not a black key hanging off the end.
    black.retain(|key| key.rect.right() <= x.min(area.right()));
    white.append(&mut black);
    white
}

/// The note at a point: a black key where it lies over a white one.
fn note_at(keys: &[Drawn], at: Pos2) -> Option<u8> {
    let found = keys.iter().rev().find(|key| key.rect.contains(at));
    found.map(|key| key.note)
}

/// An upright slider: a groove and a handle across it. Returns where the mouse
/// holds it, 0 at the bottom to 1 at the top.
fn slider(
    ui: &mut Ui,
    label: &str,
    at: f32,
    enabled: bool,
    p: &Palette,
) -> (egui::Response, Option<f32>) {
    let size = Vec2::new(WHEEL, ui.available_height().max(48.0));
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let groove = Rect::from_min_max(
        Pos2::new(rect.center().x - 4.0, rect.top() + 4.0),
        Pos2::new(rect.center().x + 4.0, rect.bottom() - 16.0),
    );
    let fade = |colour: Color32| {
        if enabled {
            colour
        } else {
            colour.gamma_multiply(0.45)
        }
    };
    ui.painter().rect_filled(groove, 4.0, fade(p.bg));
    // The handle stays within the groove's ends.
    let travel = groove.shrink2(Vec2::new(0.0, 5.0));
    let y = travel.bottom() - at * travel.height();
    let handle = Rect::from_center_size(Pos2::new(rect.center().x, y), Vec2::new(20.0, 10.0));
    let held = response.is_pointer_button_down_on();
    let fill = if held { p.accent } else { p.muted };
    ui.painter().rect_filled(handle, 3.0, fade(fill));
    ui.painter().hline(
        handle.x_range().shrink(3.0),
        handle.center().y,
        Stroke::new(1.0, fade(p.surface)),
    );
    ui.painter().text(
        Pos2::new(rect.center().x, rect.bottom()),
        Align2::CENTER_BOTTOM,
        label,
        style::body(style::SMALL),
        p.muted,
    );
    // As with the keys, a tap may be over before it is seen as held.
    let to = (held || response.clicked())
        .then(|| response.interact_pointer_pos())
        .flatten()
        .map(|pointer| ((travel.bottom() - pointer.y) / travel.height()).clamp(0.0, 1.0));
    (response, to)
}

/// The pitch bend, which springs back to the middle, and the mod wheel, which
/// stays. Both also follow the synth's own and the keyboard passed through.
fn wheels(ui: &mut Ui, app: &mut App, p: &Palette) {
    let (bent, wheel) = app.backend.wheels();
    let live = app.connected && keys_out(app);
    let (response, to) = slider(ui, "PW", f32::from(bent) / 16383.0, live, p);
    response.on_hover_text("Pitch bend; it springs back when let go");
    match to {
        Some(to) => {
            app.keyboard.bending = true;
            // Halfway up is exactly the middle.
            let value = if (to - 0.5).abs() < 0.03 {
                CENTRE
            } else {
                (to * 16383.0).round() as u16
            };
            if value != bent {
                bend(app, value);
            }
        }
        None if app.keyboard.bending => {
            app.keyboard.bending = false;
            bend(app, CENTRE);
        }
        None => {}
    }
    let (response, to) = slider(ui, "MW", f32::from(wheel) / 127.0, live, p);
    response.on_hover_text("Mod wheel, a modulation source on the synth");
    if let Some(to) = to {
        let value = (to * 127.0).round() as u8;
        if value != wheel {
            app.backend.play(&[0xB0, 1, value]);
        }
    }
}

fn keys(ui: &mut Ui, app: &mut App, p: &Palette) {
    let size = Vec2::new(ui.available_width(), ui.available_height().max(48.0));
    let sense = if app.connected && keys_out(app) {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (space, response) = ui.allocate_exact_size(size, sense);
    // The keys sit in a dark frame, deeper at the front.
    let area = Rect::from_min_max(
        space.min + Vec2::splat(3.0),
        space.max - Vec2::new(3.0, 9.0),
    );
    let from = lowest(app.settings.keyboard_octave);
    let drawn = layout(from, area);

    // Dragging across the keys plays each in turn.
    // A tap can be down and up again within one frame: it plays until the next.
    let tapped = response.clicked() && app.keyboard.mouse.is_none();
    let under = (response.is_pointer_button_down_on() || tapped)
        .then(|| response.interact_pointer_pos())
        .flatten()
        .and_then(|at| note_at(&drawn, at));
    if tapped {
        ui.ctx().request_repaint();
    }
    if under != app.keyboard.mouse {
        let before = std::mem::replace(&mut app.keyboard.mouse, under);
        if let Some(note) = before {
            lift(app, note);
        }
        if let Some(note) = under {
            press(app, note);
        }
    }

    let held = app.backend.held_notes();
    let fade = |colour: Color32| {
        if app.connected {
            colour
        } else {
            colour.gamma_multiply(0.45)
        }
    };
    let corners = |radius: u8| CornerRadius {
        sw: radius,
        se: radius,
        ..CornerRadius::ZERO
    };
    let painter = ui.painter();
    let (black, white): (Vec<_>, Vec<_>) = drawn.iter().partition(|key| key.black);
    let ends = white.first().zip(white.last());
    let (left, right) = ends.map_or((area.left(), area.right()), |(first, last)| {
        (first.rect.left(), last.rect.right())
    });
    let bed = Rect::from_x_y_ranges(left - 3.0..=right + 3.0, space.y_range());
    painter.rect_filled(bed, 4.0, fade(BED));
    let rail = Rect::from_min_max(
        Pos2::new(left, area.bottom() + 3.0),
        Pos2::new(right, space.bottom() - 1.0),
    );
    painter.rect_filled(rail, 1.0, fade(RAIL));
    for key in &white {
        let sounding = held.contains(&key.note);
        let body = key.rect.shrink2(Vec2::new(0.6, 0.0));
        let fill = if sounding { p.accent } else { IVORY };
        painter.rect_filled(body, corners(3), fade(fill));
        // The rounded front edge, which goes from sight as the key goes down.
        if !sounding {
            painter.hline(
                body.x_range().shrink(2.0),
                body.bottom() - 1.0,
                Stroke::new(2.0, fade(IVORY_SHADE)),
            );
        }
    }
    // The black keys' shadows on the white, shorter for a key held down.
    for key in &black {
        let down = held.contains(&key.note);
        let shadow = egui::Shadow {
            offset: [0, if down { 2 } else { 5 }],
            blur: 10,
            spread: 0,
            color: Color32::from_black_alpha(if app.connected { 80 } else { 35 }),
        };
        painter.add(shadow.as_shape(key.rect, corners(4)));
    }
    for key in &black {
        let sounding = held.contains(&key.note);
        painter.rect_filled(key.rect, corners(4), fade(EBONY));
        let lip = if sounding { 5.0 } else { 9.0 };
        let face = Rect::from_min_max(
            key.rect.min + Vec2::new(2.5, 0.0),
            key.rect.max - Vec2::new(2.5, lip),
        );
        let fill = if sounding { p.accent } else { EBONY_FACE };
        painter.rect_filled(face, corners(3), fade(fill));
        painter.hline(
            face.x_range().shrink(2.0),
            face.bottom() - 2.0,
            Stroke::new(1.0, fade(if sounding { p.on_accent } else { GLINT })),
        );
    }

    // Which key is which shows only while the pointer is over them.
    if !response.contains_pointer() && !response.is_pointer_button_down_on() {
        return;
    }
    for key in &drawn {
        let ink = match (held.contains(&key.note), key.black) {
            (true, _) => p.on_accent,
            (false, true) => IVORY_SHADE,
            (false, false) => Color32::from_rgb(0x5A, 0x58, 0x55),
        };
        let bottom = Pos2::new(key.rect.center().x, key.rect.bottom() - 12.0);
        let letter = PLAYING.get(usize::from(key.note - from));
        let label = match letter {
            Some(&(_, letter)) if key.note % 12 == 0 => {
                format!("{letter}\nC{}", i16::from(key.note / 12) - 2)
            }
            Some(&(_, letter)) => letter.to_string(),
            None if key.note % 12 == 0 => format!("C{}", i16::from(key.note / 12) - 2),
            None => continue,
        };
        painter.text(
            bottom,
            Align2::CENTER_BOTTOM,
            label,
            style::body(10.0),
            fade(ink),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_synths_middle_c_is_c3() {
        assert_eq!(lowest(3), 60);
        assert_eq!(lowest(*OCTAVES.start()), 0);
        // The highest octave's computer keys are all real notes.
        assert!(usize::from(lowest(*OCTAVES.end())) + PLAYING.len() <= 128);
    }

    #[test]
    fn d_plays_unless_a_cable_is_selected() {
        assert!(!for_cables(Key::D, false));
        assert!(for_cables(Key::D, true));
        // The others play on.
        let others = PLAYING.iter().filter(|(key, _)| *key != Key::D);
        assert!(others.into_iter().all(|&(key, _)| !for_cables(key, true)));
    }

    #[test]
    fn a_port_keeps_its_name_between_pluggings() {
        let name = "Arturia KeyStep 37:Arturia KeyStep 37 MIDI 1 28:0";
        assert_eq!(
            port_stem(name),
            "Arturia KeyStep 37:Arturia KeyStep 37 MIDI 1"
        );
        assert_eq!(shown("KeyStep 37:KeyStep 37 MIDI 1"), "KeyStep 37 MIDI 1");
        for name in ["KeyStep 37", "A 2:x"] {
            assert_eq!(shown(name), name);
        }
        for name in ["KeyStep 37", "Port 1", "A 2:x"] {
            assert_eq!(port_stem(name), name);
        }
        assert!(passable(name));
        assert!(!passable(
            "Prophet 12 Keyboard:Prophet 12 Keyboard MIDI 1 36:0"
        ));
    }

    #[test]
    fn black_keys_lie_over_white() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 60.0));
        let keys = layout(60, area);
        // Ten white keys, C to the next E.
        assert_eq!(keys.iter().filter(|k| !k.black).count(), 10);
        let c_sharp = Pos2::new(30.0, 10.0);
        assert_eq!(note_at(&keys, c_sharp), Some(61));
        // Below it, the white keys on either side.
        assert_eq!(note_at(&keys, Pos2::new(29.0, 50.0)), Some(60));
        assert_eq!(note_at(&keys, Pos2::new(31.0, 50.0)), Some(62));
        assert!(keys.iter().all(|k| area.expand(0.1).contains_rect(k.rect)));
        // Near the top of the range only real notes are shown.
        let top = layout(120, area);
        assert_eq!(top.iter().map(|k| k.note).max(), Some(127));
        assert_eq!(
            top.iter().map(|k| k.rect.left()).reduce(f32::min),
            Some(0.0)
        );
    }
}
