//! The look: fonts, the theme's colours on egui's widgets, and the few
//! widgets drawn the same way in many places (primary and toggle buttons,
//! tag pills, muted text). Sizes are in pixels.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Response,
    RichText, Stroke, TextStyle, Ui, Vec2,
};

use crate::settings::Font;
use crate::themes::Palette;

/// The body text size; most text in the app.
pub const BODY: f32 = 14.0;
/// Patch tables and dialog lists.
pub const TABLE: f32 = 13.0;
/// Notes under dialogs, the status bar.
pub const SMALL: f32 = 12.0;
/// Tags and counts.
pub const TINY: f32 = 11.0;

/// The family for semibold text in the chosen font.
pub fn bold_family() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// The family that shows `font` whichever font the app uses.
pub fn sample_family(font: Font) -> FontFamily {
    let name = match font {
        Font::Fira => "sample-fira",
        Font::JetbrainsMono => "sample-jetbrains",
        Font::Hack => "sample-hack",
        Font::System => "sample-system",
    };
    FontFamily::Name(name.into())
}

/// The family that shows the Omarchy desktop's font, for its sample in the Appearance preferences.
pub fn desktop_sample_family() -> FontFamily {
    FontFamily::Name("sample-desktop".into())
}

/// The Omarchy desktop's monospace font, as `omarchy-font-set` sets it through fontconfig.
pub struct DesktopFont {
    /// Its family name, such as "JetBrainsMono Nerd Font".
    pub name: String,
    regular: Vec<u8>,
    /// Its bold cut, if it has one.
    bold: Option<Vec<u8>>,
}

/// Reads the desktop's monospace font (`fc-match monospace`). Bitmap fonts such as Terminus are
/// refused: egui loads them but draws nothing.
pub fn desktop_font() -> Result<DesktopFont, String> {
    let query = |pattern: &str| -> Option<(bool, String, String)> {
        let out = std::process::Command::new("fc-match")
            .args(["-f", "%{outline}\n%{file}\n%{family[0]}", pattern])
            .output()
            .ok()?;
        let text = String::from_utf8(out.stdout).ok()?;
        let mut lines = text.lines().map(str::trim);
        let outline = lines.next()? == "True";
        Some((
            outline,
            lines.next()?.to_string(),
            lines.next().unwrap_or("").to_string(),
        ))
    };
    let (outline, file, name) =
        query("monospace").ok_or("fontconfig (fc-match) doesn't say which font it is")?;
    if !outline {
        return Err(format!("{name} is a bitmap font, which the app can't draw"));
    }
    let regular = std::fs::read(&file).map_err(|e| format!("Could not read {file}: {e}"))?;
    let bold = query("monospace:bold")
        .filter(|(outline, f, family)| *outline && *family == name && *f != file)
        .and_then(|(_, f, _)| std::fs::read(f).ok());
    Ok(DesktopFont {
        name,
        regular,
        bold,
    })
}

/// Monospaced text (slots), in the chosen font: the UI font itself, except with
/// the system font.
pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, bold_family())
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

const FIRA: &[u8] = include_bytes!("../assets/fonts/fira-code/FiraCode-Regular.ttf");
const FIRA_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/fira-code/FiraCode-SemiBold.ttf");
const JETBRAINS: &[u8] =
    include_bytes!("../../../assets/fonts/jetbrains-mono/JetBrainsMonoNerdFont-Regular.ttf");
const JETBRAINS_SEMIBOLD: &[u8] =
    include_bytes!("../../../assets/fonts/jetbrains-mono/JetBrainsMonoNerdFont-SemiBold.ttf");
const HACK: &[u8] = include_bytes!("../../../assets/fonts/hack/HackNerdFont-Regular.ttf");
const HACK_BOLD: &[u8] = include_bytes!("../../../assets/fonts/hack/HackNerdFont-Bold.ttf");

/// The fonts for `font`, or for the desktop's font when `use_desktop` and it is given: it first
/// in every family, then Hack and egui's own fonts for characters it lacks (★, ⇄ and the like).
pub fn fonts(font: Font, desktop: Option<&DesktopFont>, use_desktop: bool) -> FontDefinitions {
    let mut defs = FontDefinitions::default();
    for (name, data) in [
        ("fira", FIRA),
        ("fira-bold", FIRA_SEMIBOLD),
        ("jetbrains", JETBRAINS),
        ("jetbrains-bold", JETBRAINS_SEMIBOLD),
        ("hack", HACK),
        ("hack-bold", HACK_BOLD),
    ] {
        defs.font_data
            .insert(name.into(), Arc::new(FontData::from_static(data)));
    }
    // Hack has ↻ and ⇄; egui's emoji fonts have ★ and ☆.
    let with_hack = |family: &FontFamily| {
        let mut list = defs.families[family].clone();
        list.insert(1, "hack".to_string());
        list
    };
    let fallbacks = with_hack(&FontFamily::Proportional);
    let mono_fallbacks = with_hack(&FontFamily::Monospace);
    let with = |first: &str, rest: &[String]| {
        std::iter::once(first.to_string())
            .chain(rest.iter().cloned())
            .collect::<Vec<_>>()
    };
    // Each font under its own name too, for the samples in the Appearance preferences.
    for (f, first) in [
        (Font::Fira, "fira"),
        (Font::JetbrainsMono, "jetbrains"),
        (Font::Hack, "hack"),
    ] {
        defs.families
            .insert(sample_family(f), with(first, &fallbacks));
    }
    defs.families
        .insert(sample_family(Font::System), fallbacks.clone());
    if let Some(d) = desktop {
        defs.font_data.insert(
            "desktop".into(),
            Arc::new(FontData::from_owned(d.regular.clone())),
        );
        if let Some(bold) = &d.bold {
            defs.font_data.insert(
                "desktop-bold".into(),
                Arc::new(FontData::from_owned(bold.clone())),
            );
        }
        defs.families
            .insert(desktop_sample_family(), with("desktop", &fallbacks));
        if use_desktop {
            let semibold = if d.bold.is_some() {
                "desktop-bold"
            } else {
                "desktop"
            };
            defs.families
                .insert(FontFamily::Proportional, with("desktop", &fallbacks));
            defs.families
                .insert(FontFamily::Monospace, with("desktop", &mono_fallbacks));
            defs.families
                .insert(bold_family(), with(semibold, &fallbacks));
            return defs;
        }
    }
    let (regular, semibold) = match font {
        Font::Fira => ("fira", "fira-bold"),
        Font::JetbrainsMono => ("jetbrains", "jetbrains-bold"),
        Font::Hack => ("hack", "hack-bold"),
        Font::System => {
            // egui's own sans-serif font, with no bolder cut; slots in its monospace.
            defs.families
                .insert(FontFamily::Proportional, fallbacks.clone());
            defs.families.insert(FontFamily::Monospace, mono_fallbacks);
            defs.families.insert(bold_family(), fallbacks);
            return defs;
        }
    };
    defs.families
        .insert(FontFamily::Proportional, with(regular, &fallbacks));
    defs.families
        .insert(FontFamily::Monospace, with(regular, &mono_fallbacks));
    defs.families
        .insert(bold_family(), with(semibold, &fallbacks));
    defs
}

/// Behind help, menus and lists that open: darker than the window, as they are
/// shown over panels and have to stand out from them.
pub fn popup_fill(p: &Palette) -> Color32 {
    p.bg.lerp_to_gamma(Color32::BLACK, if p.dark { 0.4 } else { 0.06 })
}

/// Puts the theme's colours and the app's spacing on egui's widgets.
pub fn apply(ctx: &egui::Context, p: &Palette) {
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, body(16.0)),
            (TextStyle::Body, body(BODY)),
            (TextStyle::Button, body(BODY)),
            (TextStyle::Small, body(SMALL)),
            (TextStyle::Monospace, mono(TABLE)),
        ]
        .into();
        let s = &mut style.spacing;
        s.item_spacing = Vec2::new(6.0, 6.0);
        s.button_padding = Vec2::new(10.0, 4.0);
        s.interact_size.y = 26.0;
        s.window_margin = Margin::symmetric(24, 20);
        s.menu_margin = Margin::same(4);
        s.combo_height = 400.0;

        let v = &mut style.visuals;
        v.dark_mode = p.dark;
        v.override_text_color = None;
        v.weak_text_color = Some(p.muted);
        v.hyperlink_color = p.accent;
        v.faint_bg_color = p.surface_2;
        v.extreme_bg_color = p.surface;
        v.text_edit_bg_color = Some(p.surface);
        v.panel_fill = p.bg;
        // Help, menus and lists that open; dialogs have `dialog_frame`.
        v.window_fill = popup_fill(p);
        v.window_stroke = Stroke::new(1.0, p.muted);
        v.window_corner_radius = CornerRadius::same(8);
        v.menu_corner_radius = CornerRadius::same(6);
        v.window_shadow = egui::Shadow {
            offset: [0, 12],
            blur: 40,
            spread: 0,
            color: Color32::from_black_alpha(90),
        };
        v.popup_shadow = egui::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(77),
        };
        v.error_fg_color = p.danger;
        v.warn_fg_color = p.danger;
        v.selection.bg_fill = p.accent;
        v.selection.stroke = Stroke::new(1.0, p.on_accent);
        v.disabled_alpha = 0.5;
        v.indent_has_left_vline = false;
        v.text_cursor.stroke = Stroke::new(2.0, p.text);

        let radius = CornerRadius::same(5);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = p.surface;
        w.noninteractive.weak_bg_fill = p.surface;
        w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
        w.noninteractive.corner_radius = radius;
        for (state, fill) in [
            (&mut w.inactive, p.surface),
            (&mut w.hovered, p.hover),
            (&mut w.active, p.hover),
            (&mut w.open, p.hover),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, p.border);
            state.fg_stroke = Stroke::new(1.0, p.text);
            state.corner_radius = radius;
            state.expansion = 0.0;
        }
        // Text fields and focused widgets: the accent, as the browser's focus ring.
        w.active.bg_stroke = Stroke::new(1.0, p.accent);
    });
}

/// Whether tooltips appear when something is pointed at.
pub fn hover_help(ctx: &egui::Context, on: bool) {
    let usual = egui::style::Interaction::default();
    ctx.all_styles_mut(|style| {
        // egui has no switch for them; waiting this long is one.
        style.interaction.tooltip_delay = if on { usual.tooltip_delay } else { 1e6 };
        style.interaction.tooltip_grace_time = if on { usual.tooltip_grace_time } else { 0.0 };
    });
}

/// A button: plain, or "primary" in the accent colour.
pub fn button(text: impl Into<String>, primary: bool, p: &Palette) -> egui::Button<'static> {
    let text = text.into();
    if primary {
        egui::Button::new(RichText::new(text).color(p.on_accent))
            .fill(p.accent)
            .stroke(Stroke::new(1.0, p.accent))
    } else {
        egui::Button::new(text)
    }
}

/// A button that shows whether it is on, like the ★ filter and Compare.
pub fn toggle(text: RichText, on: bool, p: &Palette) -> egui::Button<'static> {
    if on {
        egui::Button::new(text.color(p.on_accent))
            .fill(p.accent)
            .stroke(Stroke::new(1.0, p.accent))
    } else {
        egui::Button::new(text)
    }
}

/// Adds a button that may be disabled, with a tooltip either way. `why` is added
/// to the tooltip, e.g. "Connect to the Prophet 12 first."
pub fn add_button(ui: &mut Ui, enabled: bool, button: egui::Button<'_>, tip: &str) -> Response {
    let response = ui.add_enabled(enabled, button);
    if tip.is_empty() {
        response
    } else {
        response.on_hover_text(tip).on_disabled_hover_text(tip)
    }
}

/// The button for what to do next: in the accent colour while it can be used, and an ordinary
/// greyed-out button while it can't, so the accent never marks something unavailable.
pub fn add_primary(
    ui: &mut Ui,
    enabled: bool,
    text: impl Into<String>,
    p: &Palette,
    tip: &str,
) -> Response {
    add_button(ui, enabled, button(text, enabled, p), tip)
}

/// Muted text, as `.muted` in the CSS.
pub fn muted(text: impl Into<String>, p: &Palette) -> RichText {
    RichText::new(text).color(p.muted)
}

/// A note under a dialog's content: small and muted.
pub fn note(ui: &mut Ui, text: impl Into<String>, p: &Palette) {
    ui.add(egui::Label::new(RichText::new(text).size(SMALL).color(p.muted)).wrap());
}

/// Text that says what's wrong, in the danger colour.
pub fn problem(ui: &mut Ui, text: impl Into<String>, p: &Palette) {
    ui.add(egui::Label::new(RichText::new(text).color(p.danger)).wrap());
}

/// A dialog's frame: the surface colour with a border and shadow.
pub fn dialog_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(8)
        .inner_margin(Margin::symmetric(24, 20))
        .shadow(egui::Shadow {
            offset: [0, 12],
            blur: 40,
            spread: 0,
            color: Color32::from_black_alpha(90),
        })
}

/// The frame around a list in a dialog: a border with rounded corners.
pub fn list_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(6)
        .fill(p.surface)
        .inner_margin(Margin::same(1))
}

/// Outlines a focused text field in the accent colour;
/// egui would use the selection's text colour.
pub fn focus_ring(ui: &Ui, response: &egui::Response, p: &Palette) {
    if response.has_focus() {
        let radius = ui.visuals().widgets.inactive.corner_radius;
        ui.painter().rect_stroke(
            response.rect,
            radius,
            Stroke::new(1.0, p.accent),
            egui::StrokeKind::Inside,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The WCAG contrast ratio, from 1 to 21.
    fn contrast(a: Color32, b: Color32) -> f32 {
        let luminance = |c: Color32| {
            let c = egui::Rgba::from(c);
            0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
        };
        let (a, b) = (luminance(a) + 0.05, luminance(b) + 0.05);
        a.max(b) / a.min(b)
    }

    #[test]
    fn help_stands_out_from_the_panels_in_every_theme() {
        for (id, _) in crate::themes::BUILT_IN {
            for system_dark in [true, false] {
                let p = Palette::built_in(id, system_dark).expect("built-in theme");
                let fill = popup_fill(&p);
                assert!(contrast(p.text, fill) >= 4.5, "{id}: text");
                assert!(contrast(p.muted, p.surface) >= 2.0, "{id}: border");
                assert!(contrast(fill, p.surface) >= 1.1, "{id}: fill");
            }
        }
    }
}
