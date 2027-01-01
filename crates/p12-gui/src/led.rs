//! "P12" on a small LED display, lit while the synth is connected. It comes on
//! with a flicker and fades when the connection goes.

use eframe::egui::{
    Color32, CornerRadius, Id, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2,
    epaint::RectShape,
};

/// The display's size, to stand in a row with buttons.
pub const SIZE: Vec2 = Vec2::new(40.0, 21.0);

// A display looks the same whatever the theme, so these aren't from the palette.
const WINDOW: Color32 = Color32::from_rgb(0x15, 0x0b, 0x0c);
const LIT: Color32 = Color32::from_rgb(0xff, 0x3b, 0x30);
/// The letters when they aren't lit.
const UNLIT: Color32 = Color32::from_rgb(0x6b, 0x62, 0x63);
/// The segments that the letters don't use.
const UNUSED: Color32 = Color32::from_rgb(0x2a, 0x20, 0x21);

/// A digit's size, the thickness of its segments, and how far apart digits are.
const DIGIT: Vec2 = Vec2::new(8.4, 15.0);
const THICK: f32 = 2.1;
const PITCH: f32 = 11.2;
/// How far a digit leans to the right, per point of height.
const LEAN: f32 = 0.12;
/// The segments, from the top clockwise and the middle one last, in P, 1 and 2.
const LETTERS: [[bool; 7]; 3] = [
    [true, true, false, false, true, true, true],
    [false, true, true, false, false, false, false],
    [true, true, false, true, true, false, true],
];

/// How brightly it is lit, at times in seconds after connecting.
const FLICKER: [(f32, f32); 10] = [
    (0.0, 0.0),
    (0.04, 1.0),
    (0.09, 0.15),
    (0.18, 0.1),
    (0.21, 0.7),
    (0.27, 0.25),
    (0.36, 0.2),
    (0.40, 1.0),
    (0.48, 0.65),
    (0.62, 1.0),
];
/// How much later each digit comes on than the one before it.
const STAGGER: f32 = 0.05;
/// How long it takes to fade.
const FADE: f32 = 0.3;
/// After this it no longer changes.
const SETTLED: f32 = 0.8;

/// When the display was last switched on or off.
#[derive(Clone, Copy)]
struct Switched {
    on: bool,
    at: f64,
}

/// How brightly a digit is lit, from 0 to 1, a time after switching.
fn level(on: bool, since: f32, digit: usize) -> f32 {
    if !on {
        let left = (1.0 - since / FADE).clamp(0.0, 1.0);
        return left * left;
    }
    let time = since - STAGGER * digit as f32;
    let Some(next) = FLICKER.iter().position(|&(at, _)| at > time) else {
        return 1.0;
    };
    let Some(before) = next.checked_sub(1) else {
        return 0.0;
    };
    let ((t0, a), (t1, b)) = (FLICKER[before], FLICKER[next]);
    a + (b - a) * (time - t0) / (t1 - t0)
}

/// Draws the display in the middle of `rect`, and keeps it moving while it
/// comes on or fades.
pub fn show(ui: &Ui, rect: Rect, on: bool) {
    let id = Id::unique("P12 display");
    let now = ui.input(|i| i.time);
    let switched = ui.data_mut(|d| {
        // As it is from the start, without a flicker.
        let settled = Switched {
            on,
            at: f64::NEG_INFINITY,
        };
        let state = d.get_temp_mut_or(id, settled);
        if state.on != on {
            *state = Switched { on, at: now };
        }
        *state
    });
    let since = (now - switched.at) as f32;
    if since < SETTLED {
        ui.ctx().request_repaint();
    }
    draw(
        ui.painter(),
        Rect::from_center_size(rect.center(), SIZE),
        |digit| level(on, since, digit),
    );
}

fn draw(painter: &Painter, rect: Rect, level: impl Fn(usize) -> f32) {
    let radius = CornerRadius::same(4);
    painter.rect_filled(rect, radius, WINDOW);
    let edge = Stroke::new(1.0, Color32::from_white_alpha(33));
    painter.rect_stroke(rect, radius, edge, StrokeKind::Inside);

    let across = PITCH * 2.0 + DIGIT.x;
    let first = rect.center() - Vec2::new(across, DIGIT.y) / 2.0;
    let mut glow = Vec::new();
    let mut segments = Vec::new();
    for (digit, used) in LETTERS.iter().enumerate() {
        let level = level(digit);
        let corner = first + Vec2::new(PITCH * digit as f32, 0.0);
        for (i, points) in outlines(corner).into_iter().enumerate() {
            let colour = if used[i] {
                UNLIT.lerp_to_gamma(LIT, level)
            } else {
                // Lit a little by those around it.
                UNUSED.lerp_to_gamma(LIT, 0.1 * level)
            };
            if used[i] && level > 0.0 {
                let around = Rect::from_points(&points);
                for (beyond, blur, strength) in [(3.5, 7.0, 0.22), (1.2, 2.6, 0.35)] {
                    let haze = RectShape::filled(
                        around.expand(beyond),
                        CornerRadius::same(3),
                        LIT.gamma_multiply(strength * level),
                    );
                    glow.push(Shape::from(haze.with_blur_width(blur)));
                }
            }
            segments.push(Shape::convex_polygon(points, colour, Stroke::NONE));
        }
    }
    painter.extend(glow);
    painter.extend(segments);
}

/// The outlines of a digit's seven segments, in the order of `LETTERS`.
fn outlines(corner: Pos2) -> [Vec<Pos2>; 7] {
    const GAP: f32 = 0.35;
    let half = THICK / 2.0;
    let (left, right) = (half, DIGIT.x - half);
    let (top, middle, bottom) = (half, DIGIT.y / 2.0, DIGIT.y - half);
    let lean = |x: f32, y: f32| corner + Vec2::new(x - (y - middle) * LEAN, y);
    let level = |y: f32| {
        let (a, b) = (left + GAP, right - GAP);
        vec![
            lean(a, y),
            lean(a + half, y - half),
            lean(b - half, y - half),
            lean(b, y),
            lean(b - half, y + half),
            lean(a + half, y + half),
        ]
    };
    let upright = |x: f32, from: f32, to: f32| {
        let (a, b) = (from + GAP, to - GAP);
        vec![
            lean(x, a),
            lean(x + half, a + half),
            lean(x + half, b - half),
            lean(x, b),
            lean(x - half, b - half),
            lean(x - half, a + half),
        ]
    };
    [
        level(top),
        upright(right, top, middle),
        upright(right, middle, bottom),
        level(bottom),
        upright(left, middle, bottom),
        upright(left, top, middle),
        level(middle),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_flickers_on_and_fades_and_then_stays() {
        for digit in 0..LETTERS.len() {
            assert_eq!(level(true, 0.0, digit), 0.0);
            assert_eq!(level(false, 0.0, digit), 1.0);
            for later in [SETTLED, 60.0, f32::INFINITY] {
                assert_eq!(level(true, later, digit), 1.0);
                assert_eq!(level(false, later, digit), 0.0);
            }
            let steps = (0..800).map(|ms| level(true, ms as f32 / 1000.0, digit));
            let levels: Vec<f32> = steps.collect();
            assert!(levels.iter().all(|l| (0.0..=1.0).contains(l)));
            // It dims again on the way.
            assert!(levels.windows(2).any(|w| w[1] < w[0]));
        }
    }

    #[test]
    fn the_digits_fit_in_the_display() {
        let across = PITCH * 2.0 + DIGIT.x + DIGIT.y * LEAN;
        assert!(across < SIZE.x - 4.0 && DIGIT.y < SIZE.y - 4.0);
    }
}
