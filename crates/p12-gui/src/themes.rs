//! Colour themes: the built-in ones (`BUILT_IN_COLOURS`, the same as in the Tauri app's
//! `app.css`), kitty terminal themes that come with the app (`themes/*.conf`), and the user's own
//! from the `themes` folder in the app's config directory:
//!
//! - `*.toml`: the app's format (`docs/user-guide.typ`, "Your own themes"). Only `text`,
//!   `accent` and `panel` or `background` are needed; the rest is mixed from those. Qommander's
//!   theme files use the same format and work as they are.
//! - `*.conf`: a kitty terminal theme as it is (background, foreground, color0–15).
//!
//! Each theme is a `Palette` of twelve colours, named after the CSS variables of the Tauri app,
//! which theme files are also saved with. Colours a theme leaves out are mixed by the rules the built-in kitty themes were
//! made by, and lifted until text on them is readable; colours it sets are kept as they are,
//! with a note when text in them is hard to read. The folder is watched, so a saved file shows
//! at once.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use eframe::egui::Color32;

use crate::paths;

/// The themes defined in app.css, in menu order: id (`data-theme`) and display name.
pub const BUILT_IN: [(&str, &str); 11] = [
    ("system", "System (light or dark)"),
    ("dracula", "Dracula"),
    ("catppuccin-mocha", "Catppuccin Mocha"),
    ("catppuccin-latte", "Catppuccin Latte"),
    ("tokyo-night", "Tokyo Night"),
    ("gruvbox-dark", "Gruvbox Dark"),
    ("one-dark-pro", "One Dark Pro"),
    ("rose-pine", "Rosé Pine"),
    ("kanagawa", "Kanagawa"),
    ("everforest-dark", "Everforest Dark"),
    ("solarized-dark", "Solarized Dark"),
];

/// The colours of the built-in themes, as in the Tauri app's app.css, in `KEYS` order: bg,
/// surface, surface-2, hover, border, text, muted, accent, on-accent, ok, danger, highlight.
/// "system" is light or dark, following the desktop.
const BUILT_IN_COLOURS: [(&str, bool, [u32; 12]); 12] = [
    (
        "system-light",
        false,
        [
            0xf4f5f7, 0xffffff, 0xeceef1, 0xf0f3f7, 0xd5d8dd, 0x1d2228, 0x6b7380, 0x2f6fd6,
            0xffffff, 0x2e9e5b, 0xd0453a, 0xffe07a,
        ],
    ),
    (
        "system-dark",
        true,
        [
            0x1e2023, 0x26292d, 0x2f3337, 0x30353a, 0x3b4046, 0xe3e6ea, 0x9198a1, 0x4a86e8,
            0xffffff, 0x4cc27c, 0xf06a5f, 0x7a5f12,
        ],
    ),
    // Dracula (draculatheme.com). Muted is a lighter shade of the "comment" colour #6272a4,
    // which is too faint for text at this size.
    (
        "dracula",
        true,
        [
            0x21222c, 0x282a36, 0x343746, 0x3a3c4e, 0x44475a, 0xf8f8f2, 0xa3aacc, 0xbd93f9,
            0x282a36, 0x50fa7b, 0xff5555, 0x5c5a2e,
        ],
    ),
    // Catppuccin Mocha (catppuccin.com), with Mauve as the accent.
    (
        "catppuccin-mocha",
        true,
        [
            0x181825, 0x1e1e2e, 0x313244, 0x2a2b3c, 0x45475a, 0xcdd6f4, 0xa6adc8, 0xcba6f7,
            0x11111b, 0xa6e3a1, 0xf38ba8, 0x5b5340,
        ],
    ),
    // The themes below are derived from kitty-themes with the same rules: surface = background,
    // text = foreground, the shades in between are mixes of the two, ok/danger are ANSI
    // green/red, and colours are lifted where needed to keep text readable (4.5:1; accents 3:1).
    // Catppuccin-Latte by Pocco81 (MIT).
    (
        "catppuccin-latte",
        false,
        [
            0xe3e5e9, 0xeff1f5, 0xe0e2e8, 0xe5e7ed, 0xced1d9, 0x4c4f69, 0x60627a, 0x1e66f5,
            0xffffff, 0x317c21, 0xd20f39, 0xe8c494,
        ],
    ),
    // Tokyo Night by Folke Lemaitre (MIT).
    (
        "tokyo-night",
        true,
        [
            0x15161f, 0x1a1b26, 0x292b39, 0x242632, 0x3b3e4f, 0xc0caf5, 0x8e96b7, 0x7aa2f7,
            0x1a1b26, 0x9ece6a, 0xf7768e, 0x5f4f3d,
        ],
    ),
    // Gruvbox Dark by Pavel Pertsev (MIT/X11).
    (
        "gruvbox-dark",
        true,
        [
            0x212121, 0x282828, 0x3a3834, 0x343330, 0x4f4c44, 0xebdbb2, 0xb0a589, 0xd79921,
            0x282828, 0x98971a, 0xe07b77, 0x655026,
        ],
    ),
    // OneDark-Pro by VictorPL (MIT).
    (
        "one-dark-pro",
        true,
        [
            0x21242b, 0x282c34, 0x343841, 0x30343c, 0x424750, 0xabb2bf, 0x9ba2ae, 0x61afef,
            0x282c34, 0x98c379, 0xe47e86, 0x4c433f,
        ],
    ),
    // Rosé Pine by mvllow (MIT).
    (
        "rose-pine",
        true,
        [
            0x14131e, 0x191724, 0x2b2937, 0x252330, 0x413f4e, 0xe0def4, 0xa4a2b6, 0xc4a7e7,
            0x191724, 0x6094a8, 0xeb6f92, 0x665241,
        ],
    ),
    // Kanagawa by Tommaso Laurenzi (MIT).
    (
        "kanagawa",
        true,
        [
            0x191921, 0x1f1f28, 0x303035, 0x2a2a31, 0x454445, 0xdcd7ba, 0xa3a08e, 0x7e9cd8,
            0x1f1f28, 0x76946a, 0xd06b6e, 0x574d40,
        ],
    ),
    // Everforest Dark Medium by Sainnhe Park (MIT).
    (
        "everforest-dark",
        true,
        [
            0x252b30, 0x2d353b, 0x3c4245, 0x373e42, 0x4e5251, 0xd3c6aa, 0xb5ac96, 0xa7c080,
            0x2d353b, 0xa7c080, 0xe67e80, 0x525249,
        ],
    ),
    // Solarized Dark by Ethan Schoonover (MIT). Hand-tuned: text is Solarized's emphasised base1
    // and muted its body text base0, since base0 alone is too faint to have a dimmer shade; the
    // search highlight is a dark yellow that stays readable.
    (
        "solarized-dark",
        true,
        [
            0x00232c, 0x002b36, 0x0c343f, 0x08313c, 0x1a4049, 0x93a1a1, 0x839496, 0x2075c7,
            0xffffff, 0x839723, 0xe3767b, 0x36381a,
        ],
    ),
];

/// The colours of a theme: the twelve the Tauri app sets as CSS variables.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub dark: bool,
    /// Behind the panes and bars.
    pub bg: Color32,
    /// The patch lists, dialogs, buttons.
    pub surface: Color32,
    /// Table headers, tags, secondary buttons.
    pub surface_2: Color32,
    /// Under the mouse.
    pub hover: Color32,
    /// Lines between parts.
    pub border: Color32,
    /// Names and text.
    pub text: Color32,
    /// Slot numbers, hints.
    pub muted: Color32,
    /// Selected patches, buttons, focus.
    pub accent: Color32,
    /// Text on the accent.
    pub on_accent: Color32,
    /// Done, connected.
    pub ok: Color32,
    /// Errors, warnings.
    pub danger: Color32,
    /// Search matches.
    pub highlight: Color32,
}

fn colour(rgb: Rgb) -> Color32 {
    let c = |v: f64| v.round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(c(rgb.0), c(rgb.1), c(rgb.2))
}

impl Palette {
    /// A palette from a colour per CSS variable; None if one is missing.
    fn from_lookup(dark: bool, get: impl Fn(&str) -> Option<Rgb>) -> Option<Self> {
        let c = |var: &str| get(var).map(colour);
        Some(Self {
            dark,
            bg: c("--bg")?,
            surface: c("--surface")?,
            surface_2: c("--surface-2")?,
            hover: c("--hover")?,
            border: c("--border")?,
            text: c("--text")?,
            muted: c("--muted")?,
            accent: c("--accent")?,
            on_accent: c("--on-accent")?,
            ok: c("--ok")?,
            danger: c("--danger")?,
            highlight: c("--highlight")?,
        })
    }

    /// A built-in theme's colours. `system_dark` picks the dark or light colours of "system".
    pub fn built_in(id: &str, system_dark: bool) -> Option<Self> {
        let id = match id {
            "system" if system_dark => "system-dark",
            "system" => "system-light",
            id => id,
        };
        let (_, dark, values) = BUILT_IN_COLOURS.iter().find(|(t, ..)| *t == id)?;
        Self::from_lookup(*dark, |var| {
            KEYS.iter()
                .position(|(_, v)| *v == var)
                .map(|i| Rgb::hex(values[i]))
        })
    }

    /// The colours by CSS variable, as theme files are saved.
    pub fn vars(&self) -> HashMap<String, String> {
        let hex = |c: Color32| format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
        [
            ("--bg", self.bg),
            ("--surface", self.surface),
            ("--surface-2", self.surface_2),
            ("--hover", self.hover),
            ("--border", self.border),
            ("--text", self.text),
            ("--muted", self.muted),
            ("--accent", self.accent),
            ("--on-accent", self.on_accent),
            ("--ok", self.ok),
            ("--danger", self.danger),
            ("--highlight", self.highlight),
        ]
        .into_iter()
        .map(|(k, c)| (k.to_string(), hex(c)))
        .collect()
    }
}

/// A theme file's keys, and the CSS variables they set.
const KEYS: [(&str, &str); 12] = [
    ("background", "--bg"),
    ("panel", "--surface"),
    ("alt_row", "--surface-2"),
    ("hover", "--hover"),
    ("border", "--border"),
    ("text", "--text"),
    ("muted", "--muted"),
    ("accent", "--accent"),
    ("on_accent", "--on-accent"),
    ("ok", "--ok"),
    ("danger", "--danger"),
    ("highlight", "--highlight"),
];
/// What each key colours, for saved theme files.
const KEY_NOTES: [&str; 12] = [
    "behind the panes and bars",
    "the patch lists, dialogs, buttons",
    "table headers, tags, secondary buttons",
    "under the mouse",
    "lines between parts",
    "names and text",
    "slot numbers, hints",
    "selected patches, buttons, focus",
    "text on the accent",
    "done, connected",
    "errors, warnings",
    "search matches",
];
/// Keys of Qommander's theme files that this app has no use for; accepted, so those files work.
const IGNORED: [&str; 3] = ["raised", "selected", "link"];
/// Qommander's palette; `red` and `green` stand in for `danger` and `ok` when those are left out.
const PALETTE: [&str; 7] = ["red", "orange", "green", "cyan", "blue", "purple", "pink"];

#[derive(Clone, Copy, PartialEq, Debug)]
struct Rgb(f64, f64, f64);

impl Rgb {
    fn hex(v: u32) -> Rgb {
        Rgb(
            ((v >> 16) & 255) as f64,
            ((v >> 8) & 255) as f64,
            (v & 255) as f64,
        )
    }

    /// `#rgb` or `#rrggbb`.
    fn parse(s: &str) -> Option<Rgb> {
        let h = s.trim().strip_prefix('#')?;
        if !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        match h.len() {
            3 => {
                let v = u32::from_str_radix(h, 16).ok()?;
                let d = |n: u32| ((v >> n) & 15) as f64 * 17.0;
                Some(Rgb(d(8), d(4), d(0)))
            }
            6 => Some(Rgb::hex(u32::from_str_radix(h, 16).ok()?)),
            _ => None,
        }
    }

    fn css(self) -> String {
        let c = |v: f64| v.round().clamp(0.0, 255.0) as u8;
        format!("#{:02x}{:02x}{:02x}", c(self.0), c(self.1), c(self.2))
    }

    /// `t` of the way towards `o`.
    fn mix(self, o: Rgb, t: f64) -> Rgb {
        Rgb(
            self.0 + (o.0 - self.0) * t,
            self.1 + (o.1 - self.1) * t,
            self.2 + (o.2 - self.2) * t,
        )
    }

    /// WCAG relative luminance.
    fn luminance(self) -> f64 {
        let ch = |v: f64| {
            let v = v / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(self.0) + 0.7152 * ch(self.1) + 0.0722 * ch(self.2)
    }

    fn contrast(self, o: Rgb) -> f64 {
        let (a, b) = (self.luminance(), o.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

const BLACK: Rgb = Rgb(0.0, 0.0, 0.0);
const WHITE: Rgb = Rgb(255.0, 255.0, 255.0);

/// A theme from a file, as the frontend uses it.
#[derive(Debug, Clone)]
pub struct FileTheme {
    /// `kitty:<file stem>` for themes that come with the app, `user:<file stem>` for the user's.
    pub id: String,
    pub name: String,
    /// The user's file; empty for themes that come with the app.
    pub file: String,
    pub dark: bool,
    /// CSS variable and colour.
    vars: Vec<(String, String)>,
    /// Readability notes about colours the theme sets.
    pub notes: Vec<String>,
    /// Why the file can't be used; then `vars` is empty.
    pub error: Option<String>,
    /// For a theme that comes with the app: who made it and its licence.
    pub credit: Option<String>,
}

impl FileTheme {
    /// The theme's colours, or None if its file can't be used.
    pub fn palette(&self) -> Option<Palette> {
        if self.error.is_some() {
            return None;
        }
        let get = |var: &str| {
            self.vars
                .iter()
                .find(|(k, _)| k == var)
                .and_then(|(_, v)| Rgb::parse(v))
        };
        Palette::from_lookup(self.dark, get)
    }
}

/// Themes that come with the app: kitty theme files from kitty-themes, kept as they are (their
/// headers name author and licence; see THIRD-PARTY-NOTICES.md). File stem, name, text.
const BUNDLED: &[(&str, &str, &str)] = &[
    (
        "adwaita_light",
        "Adwaita Light",
        include_str!("../../../app/src-tauri/themes/adwaita_light.conf"),
    ),
    (
        "Alabaster",
        "Alabaster",
        include_str!("../../../app/src-tauri/themes/Alabaster.conf"),
    ),
    (
        "Carbonfox",
        "Carbonfox",
        include_str!("../../../app/src-tauri/themes/Carbonfox.conf"),
    ),
    (
        "Catppuccin-Frappe",
        "Catppuccin Frappé",
        include_str!("../../../app/src-tauri/themes/Catppuccin-Frappe.conf"),
    ),
    (
        "Catppuccin-Macchiato",
        "Catppuccin Macchiato",
        include_str!("../../../app/src-tauri/themes/Catppuccin-Macchiato.conf"),
    ),
    (
        "Cobalt2",
        "Cobalt2",
        include_str!("../../../app/src-tauri/themes/Cobalt2.conf"),
    ),
    (
        "Dawnfox",
        "Dawnfox",
        include_str!("../../../app/src-tauri/themes/Dawnfox.conf"),
    ),
    (
        "Dayfox",
        "Dayfox",
        include_str!("../../../app/src-tauri/themes/Dayfox.conf"),
    ),
    (
        "Doom_One",
        "Doom One",
        include_str!("../../../app/src-tauri/themes/Doom_One.conf"),
    ),
    (
        "everforest_light_medium",
        "Everforest Light",
        include_str!("../../../app/src-tauri/themes/everforest_light_medium.conf"),
    ),
    (
        "flexoki_dark",
        "Flexoki Dark",
        include_str!("../../../app/src-tauri/themes/flexoki_dark.conf"),
    ),
    (
        "flexoki_light",
        "Flexoki Light",
        include_str!("../../../app/src-tauri/themes/flexoki_light.conf"),
    ),
    (
        "GitHub_Dark",
        "GitHub Dark",
        include_str!("../../../app/src-tauri/themes/GitHub_Dark.conf"),
    ),
    (
        "GitHub_Dark_Dimmed",
        "GitHub Dark Dimmed",
        include_str!("../../../app/src-tauri/themes/GitHub_Dark_Dimmed.conf"),
    ),
    (
        "GitHub_Light",
        "GitHub Light",
        include_str!("../../../app/src-tauri/themes/GitHub_Light.conf"),
    ),
    (
        "gruvbox-dark-hard",
        "Gruvbox Dark Hard",
        include_str!("../../../app/src-tauri/themes/gruvbox-dark-hard.conf"),
    ),
    (
        "gruvbox-light",
        "Gruvbox Light",
        include_str!("../../../app/src-tauri/themes/gruvbox-light.conf"),
    ),
    (
        "GruvboxMaterialDarkMedium",
        "Gruvbox Material Dark",
        include_str!("../../../app/src-tauri/themes/GruvboxMaterialDarkMedium.conf"),
    ),
    (
        "GruvboxMaterialLightMedium",
        "Gruvbox Material Light",
        include_str!("../../../app/src-tauri/themes/GruvboxMaterialLightMedium.conf"),
    ),
    (
        "kanagawa_dragon",
        "Kanagawa Dragon",
        include_str!("../../../app/src-tauri/themes/kanagawa_dragon.conf"),
    ),
    (
        "kanagawa_light",
        "Kanagawa Lotus",
        include_str!("../../../app/src-tauri/themes/kanagawa_light.conf"),
    ),
    (
        "night_owl",
        "Night Owl",
        include_str!("../../../app/src-tauri/themes/night_owl.conf"),
    ),
    (
        "Nightfox",
        "Nightfox",
        include_str!("../../../app/src-tauri/themes/Nightfox.conf"),
    ),
    (
        "OneHalfLight",
        "One Half Light",
        include_str!("../../../app/src-tauri/themes/OneHalfLight.conf"),
    ),
    (
        "PaperColor_light",
        "PaperColor Light",
        include_str!("../../../app/src-tauri/themes/PaperColor_light.conf"),
    ),
    (
        "Solarized_Light",
        "Solarized Light",
        include_str!("../../../app/src-tauri/themes/Solarized_Light.conf"),
    ),
    (
        "tokyo_night_day",
        "Tokyo Night Day",
        include_str!("../../../app/src-tauri/themes/tokyo_night_day.conf"),
    ),
    (
        "tokyo_night_moon",
        "Tokyo Night Moon",
        include_str!("../../../app/src-tauri/themes/tokyo_night_moon.conf"),
    ),
    (
        "tokyo_night_storm",
        "Tokyo Night Storm",
        include_str!("../../../app/src-tauri/themes/tokyo_night_storm.conf"),
    ),
    (
        "VSCode_Dark",
        "VS Code Dark",
        include_str!("../../../app/src-tauri/themes/VSCode_Dark.conf"),
    ),
];

/// A `## key: value` line of a kitty theme's header.
fn kitty_header(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (k, v) = l.strip_prefix("##")?.split_once(':')?;
        (k.trim().eq_ignore_ascii_case(key) && !v.trim().is_empty()).then(|| v.trim().to_string())
    })
}

fn bundled_theme(stem: &str, name: &str, text: &str) -> FileTheme {
    let credit = [
        kitty_header(text, "author").map(|a| format!("By {a}")),
        kitty_header(text, "license").map(|l| format!("{l} licence")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let mut theme = FileTheme {
        id: format!("kitty:{stem}"),
        name: name.to_string(),
        file: String::new(),
        dark: true,
        vars: Vec::new(),
        notes: Vec::new(),
        error: None,
        credit: Some(credit),
    };
    match from_kitty(text).and_then(|(_, given)| complete(&given, None, true)) {
        Ok((dark, vars, notes)) => (theme.dark, theme.vars, theme.notes) = (dark, vars, notes),
        Err(e) => theme.error = Some(e),
    }
    theme
}

/// The themes that come with the app, read once.
fn bundled_themes() -> &'static [FileTheme] {
    static LIST: OnceLock<Vec<FileTheme>> = OnceLock::new();
    LIST.get_or_init(|| {
        BUNDLED
            .iter()
            .map(|(stem, name, text)| bundled_theme(stem, name, text))
            .collect()
    })
}

/// The colours a file gives, by key. Qommander's palette keys are `palette.red` and so on.
type Given = HashMap<String, Rgb>;

/// A finished theme: dark or not, its CSS variables, and the readability notes.
type Completed = (bool, Vec<(String, String)>, Vec<String>);

/// Fills in a theme from the colours given. `lift_given` (kitty themes) lets given colours be
/// lifted too, as the built-in kitty themes were.
fn complete(given: &Given, dark: Option<bool>, lift_given: bool) -> Result<Completed, String> {
    let get = |k: &str| given.get(k).copied();
    let text = get("text").ok_or("it needs a text colour (text = \"#rrggbb\")")?;
    let accent = get("accent").ok_or("it needs an accent colour (accent = \"#rrggbb\")")?;
    let (panel, background) = match (get("panel"), get("background")) {
        (Some(p), Some(b)) => (p, b),
        (Some(p), None) => (
            p,
            p.mix(BLACK, if p.luminance() < 0.18 { 0.2 } else { 0.05 }),
        ),
        (None, Some(b)) => (b.mix(text, 0.03), b),
        (None, None) => {
            return Err("it needs a background or panel colour (panel = \"#rrggbb\")".into());
        }
    };
    let dark = dark.unwrap_or(panel.luminance() < 0.18);
    // Key, colour, and whether it is kept as the file set it.
    let mut c: Vec<(&str, Rgb, bool)> = Vec::new();
    let put = |c: &mut Vec<(&str, Rgb, bool)>, k: &'static str, def: Rgb| {
        let g = get(k);
        c.push((k, g.unwrap_or(def), g.is_some() && !lift_given));
    };
    let (ok, danger, yellow) = if dark {
        (0x4cc27c, 0xf06a5f, 0xe0af68)
    } else {
        (0x2e9e5b, 0xd0453a, 0xdf8e1d)
    };
    let yellow = get("selected").unwrap_or(Rgb::hex(yellow));
    put(&mut c, "background", background);
    put(&mut c, "panel", panel);
    put(&mut c, "alt_row", panel.mix(text, 0.09));
    put(&mut c, "hover", panel.mix(text, 0.06));
    put(&mut c, "border", panel.mix(text, 0.2));
    put(&mut c, "text", text);
    put(&mut c, "muted", text.mix(panel, 0.3));
    put(&mut c, "accent", accent);
    let on_accent = [panel, text, BLACK, WHITE]
        .into_iter()
        .find(|o| o.contrast(accent) >= 4.5)
        .unwrap_or(if accent.contrast(BLACK) > accent.contrast(WHITE) {
            BLACK
        } else {
            WHITE
        });
    put(&mut c, "on_accent", on_accent);
    // Qommander's palette stands in for ok and danger; made readable here like derived colours,
    // since the file didn't set them for this use.
    for (key, palette, def) in [
        ("ok", "palette.green", ok),
        ("danger", "palette.red", danger),
    ] {
        match get(palette).filter(|_| get(key).is_none()) {
            Some(colour) => c.push((key, colour, false)),
            None => put(&mut c, key, Rgb::hex(def)),
        }
    }
    put(&mut c, "highlight", panel.mix(yellow, 0.35));

    let mut notes = Vec::new();
    let mut check = |key: &str, colour: &mut Rgb, kept: bool, on: Rgb, on_name: &str, min: f64| {
        if colour.contrast(on) >= min {
            return;
        }
        if kept {
            notes.push(format!(
                "{key} is hard to read on {on_name} (contrast {:.1}:1, {min}:1 or more is easier)",
                colour.contrast(on)
            ));
            return;
        }
        // Towards whichever of black and white stands out more from what it is on.
        let to = if on.contrast(WHITE) > on.contrast(BLACK) {
            WHITE
        } else {
            BLACK
        };
        for i in 1..=20 {
            let lifted = colour.mix(to, i as f64 * 0.05);
            if lifted.contrast(on) >= min {
                *colour = lifted;
                return;
            }
        }
    };
    for (key, colour, kept) in c.iter_mut() {
        match *key {
            "text" | "muted" | "ok" | "danger" => {
                check(key, colour, *kept, panel, "the panel", 4.5)
            }
            "accent" => check(key, colour, *kept, panel, "the panel", 3.0),
            "on_accent" => check(key, colour, *kept, accent, "the accent", 4.5),
            _ => {}
        }
    }
    // Search matches are text on the highlight: move it towards the panel until text reads.
    let text = c.iter().find(|(k, ..)| *k == "text").map_or(text, |e| e.1);
    if let Some((_, highlight, kept)) = c.iter_mut().find(|(k, ..)| *k == "highlight") {
        if *kept {
            if text.contrast(*highlight) < 4.5 {
                notes.push(format!(
                    "text is hard to read on the highlight (contrast {:.1}:1, 4.5:1 or more is easier)",
                    text.contrast(*highlight)
                ));
            }
        } else {
            let start = *highlight;
            for i in 0..=20 {
                *highlight = start.mix(panel, i as f64 * 0.05);
                // A little over 4.5, so rounding to #rrggbb doesn't take it under.
                if text.contrast(*highlight) >= 4.6 {
                    break;
                }
            }
        }
    }

    let vars = c
        .iter()
        .map(|(k, v, _)| {
            let var = KEYS.iter().find(|(n, _)| n == k).map_or("", |(_, var)| var);
            (var.to_string(), v.css())
        })
        .collect();
    Ok((dark, vars, notes))
}

/// A theme in the app's TOML format: name, dark or not, and the colours given.
fn from_toml(text: &str) -> Result<(String, Option<bool>, Given), String> {
    let doc: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| e.message().to_string())?;
    let mut given = Given::new();
    let mut name = String::new();
    let mut dark = None;
    let colour = |k: &str, v: &toml::Value| -> Result<Rgb, String> {
        v.as_str()
            .and_then(Rgb::parse)
            .ok_or_else(|| format!("{k} should be a colour such as \"#1e2227\""))
    };
    for (k, v) in &doc {
        match k.as_str() {
            "name" => {
                name = v
                    .as_str()
                    .ok_or("name should be text in quotes")?
                    .to_string()
            }
            "dark" => dark = Some(v.as_bool().ok_or("dark should be true or false")?),
            "palette" => {
                let t = v
                    .as_table()
                    .ok_or("palette should be a [palette] section")?;
                for (pk, pv) in t {
                    if !PALETTE.contains(&pk.as_str()) {
                        return Err(format!(
                            "the palette has no colour {pk} (it has {})",
                            PALETTE.join(", ")
                        ));
                    }
                    given.insert(format!("palette.{pk}"), colour(pk, pv)?);
                }
            }
            _ if KEYS.iter().any(|(n, _)| n == k) || IGNORED.contains(&k.as_str()) => {
                given.insert(k.clone(), colour(k, v)?);
            }
            _ => return Err(format!("unknown key {k}")),
        }
    }
    Ok((name, dark, given))
}

/// A kitty terminal theme: `background #1a1b26`, `color4 #7aa2f7`, `## name: Tokyo Night`.
fn from_kitty(text: &str) -> Result<(String, Given), String> {
    let mut name = String::new();
    let mut k: HashMap<&str, Rgb> = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(n) = line.strip_prefix("## name:") {
            name = n.trim().to_string();
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        if let (Some(key), Some(value)) = (parts.next(), parts.next())
            && let Some(c) = Rgb::parse(value)
        {
            k.insert(key, c);
        }
    }
    let need = |key: &str| {
        k.get(key)
            .copied()
            .ok_or(format!("the kitty theme has no {key} colour"))
    };
    let (bg, fg) = (need("background")?, need("foreground")?);
    let ansi = |n: u8, fallback: u32| {
        k.get(format!("color{n}").as_str())
            .copied()
            .unwrap_or(Rgb::hex(fallback))
    };
    let mut given = Given::new();
    for (key, c) in [
        ("panel", bg),
        ("text", fg),
        ("accent", ansi(4, 0x6aaaf0)),
        ("ok", ansi(2, 0x8fcf6e)),
        ("danger", ansi(1, 0xcc6666)),
        ("selected", ansi(3, 0xe0af68)),
    ] {
        given.insert(key.to_string(), c);
    }
    Ok((name, given))
}

/// Reads a theme file; `None` if it isn't one (by its extension).
fn load(path: &Path) -> Option<FileTheme> {
    let ext = path.extension()?.to_str()?;
    if ext != "toml" && ext != "conf" {
        return None;
    }
    let stem = path.file_stem()?.to_string_lossy().into_owned();
    let mut theme = FileTheme {
        id: format!("user:{stem}"),
        name: stem.replace(['_', '-'], " "),
        file: path.to_string_lossy().into_owned(),
        dark: true,
        vars: Vec::new(),
        notes: Vec::new(),
        error: None,
        credit: None,
    };
    let result = std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|text| {
            let (name, dark, given, kitty) = if ext == "toml" {
                let (n, d, g) = from_toml(&text)?;
                (n, d, g, false)
            } else {
                let (n, g) = from_kitty(&text)?;
                (n, None, g, true)
            };
            if !name.trim().is_empty() {
                theme.name = name.trim().to_string();
            }
            complete(&given, dark, kitty)
        });
    match result {
        Ok((dark, vars, notes)) => (theme.dark, theme.vars, theme.notes) = (dark, vars, notes),
        Err(e) => theme.error = Some(e),
    }
    Some(theme)
}

/// Reads the user's themes from the themes folder, by name.
pub fn user_themes() -> Vec<FileTheme> {
    let mut list: Vec<FileTheme> = paths::themes_dir()
        .and_then(|dir| std::fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| load(&e.path()))
        .collect();
    list.sort_by_key(|t| t.name.to_lowercase());
    list
}

/// Where Omarchy keeps the desktop's current theme: `theme/`, `theme.name`, `theme.generation`.
fn omarchy_dir() -> Option<PathBuf> {
    dirs::state_dir().map(|dir| dir.join("omarchy/current"))
}

/// Whether this is the Omarchy desktop: then System follows its theme, and its font can be chosen.
pub fn is_omarchy() -> bool {
    omarchy_dir().is_some_and(|dir| dir.join("theme").is_dir())
}

/// An Omarchy theme's `colors.toml`: `mode`, `accent`, `background`, `dark_background`,
/// `foreground` and the terminal colours. Its other shades are left out, as themes use them
/// differently (in some light themes `lighter_background` is darker than `background`).
fn from_omarchy(text: &str) -> Result<(Option<bool>, Given), String> {
    let doc: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| e.message().to_string())?;
    let colour = |k: &str| doc.get(k).and_then(|v| v.as_str()).and_then(Rgb::parse);
    let dark = doc
        .get("mode")
        .and_then(|v| v.as_str())
        .map(|m| m != "light");
    let mut given = Given::new();
    for (key, from) in [
        ("panel", "background"),
        ("background", "dark_background"),
        ("text", "foreground"),
        ("accent", "accent"),
        ("ok", "green"),
        ("danger", "red"),
        ("selected", "yellow"),
    ] {
        if let Some(c) = colour(from) {
            given.insert(key.to_string(), c);
        }
    }
    if !given.contains_key("text") {
        return Err("its colors.toml has no foreground colour".into());
    }
    Ok((dark, given))
}

/// `tokyo-night` → `Tokyo Night`.
fn omarchy_name(slug: &str) -> String {
    slug.split(['-', '_', ' '])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().chain(c).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The Omarchy desktop's current theme, read from `dir` (see `omarchy_dir`): its `colors.toml`,
/// or its kitty theme when it has none. None when there is no such folder (not Omarchy).
fn omarchy_theme_in(dir: &Path) -> Option<FileTheme> {
    let theme_dir = dir.join("theme");
    if !theme_dir.is_dir() {
        return None;
    }
    let slug = std::fs::read_to_string(dir.join("theme.name")).unwrap_or_default();
    let mut theme = FileTheme {
        id: "system".into(),
        name: omarchy_name(slug.trim()),
        file: theme_dir.to_string_lossy().into_owned(),
        dark: true,
        vars: Vec::new(),
        notes: Vec::new(),
        error: None,
        credit: None,
    };
    let result = match std::fs::read_to_string(theme_dir.join("colors.toml")) {
        Ok(text) => from_omarchy(&text).and_then(|(dark, given)| complete(&given, dark, true)),
        Err(_) => std::fs::read_to_string(theme_dir.join("kitty.conf"))
            .map_err(|_| "the theme has neither colors.toml nor kitty.conf".to_string())
            .and_then(|text| from_kitty(&text))
            .and_then(|(_, given)| complete(&given, None, true)),
    };
    match result {
        Ok((dark, vars, notes)) => (theme.dark, theme.vars, theme.notes) = (dark, vars, notes),
        Err(e) => theme.error = Some(e),
    }
    Some(theme)
}

/// The Omarchy desktop's current theme, which the System theme follows; None elsewhere.
pub fn omarchy_theme() -> Option<FileTheme> {
    omarchy_theme_in(&omarchy_dir()?)
}

/// The fontconfig file `omarchy-font-set` writes the desktop's monospace font to.
fn omarchy_fonts_conf() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("fontconfig/fonts.conf"))
}

/// The themes that come with the app, in `BUNDLED`'s order.
pub fn bundled() -> &'static [FileTheme] {
    bundled_themes()
}

/// Opens the themes folder in the desktop's file manager, making it first.
pub fn open_themes_folder() -> Result<(), String> {
    let dir = paths::themes_dir().ok_or("The app has no config folder.")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    open::that_detached(&dir).map_err(|e| format!("Could not open {}: {e}", dir.display()))
}

/// Writes `palette` as a theme file, `<name>.toml` (made unique), and returns its id and path.
pub fn save_theme(name: &str, palette: &Palette) -> Result<(String, PathBuf), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Give the theme a name.".into());
    }
    let dir = paths::themes_dir().ok_or("The app has no config folder.")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let slug = slug(name);
    let mut path = dir.join(format!("{slug}.toml"));
    for n in 2.. {
        if !path.exists() {
            break;
        }
        path = dir.join(format!("{slug}-{n}.toml"));
    }
    std::fs::write(&path, theme_text(name, palette.dark, &palette.vars()))
        .map_err(|e| e.to_string())?;
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    Ok((format!("user:{stem}"), path))
}

/// A file name for a theme called `name`: lower case, words joined by hyphens.
fn slug(name: &str) -> String {
    let slug = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        "theme".to_string()
    } else {
        slug
    }
}

/// A theme file with the colours given by CSS variable, each with a word on what it colours.
fn theme_text(name: &str, dark: bool, vars: &HashMap<String, String>) -> String {
    let mut out = format!(
        "# A P12 Librarian theme. Change a colour and save: the app shows it at once.\n\
         # Leave a colour out and it is mixed from text, accent and panel.\n\
         name = {name:?}\ndark = {dark}\n\n"
    );
    for ((key, var), what) in KEYS.iter().zip(KEY_NOTES) {
        if let Some(c) = vars.get(*var).and_then(|v| Rgb::parse(v)) {
            out.push_str(&format!("{key:<11}= \"{}\"   # {what}\n", c.css()));
        }
    }
    out
}

/// Watches the themes folder (made if missing), and on Omarchy the desktop's theme and font:
/// sets `themes` when a theme file or the desktop's theme changes, `fonts` when the desktop's
/// font does, and wakes the UI. Omarchy writes `theme.generation` once a new theme is in place,
/// and the font to fontconfig's `fonts.conf`. The watcher stops when the returned value is dropped.
pub fn watch(
    ctx: eframe::egui::Context,
    themes: Arc<AtomicBool>,
    fonts: Arc<AtomicBool>,
) -> Option<notify::RecommendedWatcher> {
    use notify::{RecursiveMode, Watcher};
    let dir = paths::themes_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    let themes_dir = dir.clone();
    let fonts_conf = omarchy_fonts_conf();
    let font_file = fonts_conf.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(e) = res else { return };
        if e.kind.is_access() {
            return;
        }
        let theme = |p: &PathBuf| {
            p.starts_with(&themes_dir) || p.file_name().is_some_and(|n| n == "theme.generation")
        };
        if e.paths.iter().any(theme) {
            themes.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        }
        if font_file.as_ref().is_some_and(|f| e.paths.contains(f)) {
            fonts.store(true, Ordering::Relaxed);
            ctx.request_repaint();
        }
    })
    .ok()?;
    if let Some(omarchy) = omarchy_dir().filter(|d| d.join("theme").is_dir()) {
        let _ = watcher.watch(&omarchy, RecursiveMode::NonRecursive);
        // The folder, as the file is written anew; made if missing, as omarchy-font-set does.
        if let Some(fontconfig) = fonts_conf.as_deref().and_then(Path::parent)
            && std::fs::create_dir_all(fontconfig).is_ok()
        {
            let _ = watcher.watch(fontconfig, RecursiveMode::NonRecursive);
        }
    }
    watcher.watch(&dir, RecursiveMode::NonRecursive).ok()?;
    Some(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn var<'a>(vars: &'a [(String, String)], name: &str) -> &'a str {
        &vars
            .iter()
            .find(|(k, _)| k == name)
            .unwrap_or_else(|| panic!("{name}"))
            .1
    }

    fn rgb(vars: &[(String, String)], name: &str) -> Rgb {
        Rgb::parse(var(vars, name)).unwrap()
    }

    /// Omarchy's Nord, as `~/.local/state/omarchy/current/theme/colors.toml` has it.
    const NORD: &str = "mode = \"dark\"\naccent = \"#81a1c1\"\nselection = \"#434c5e\"\n\
        muted = \"#4c566a\"\nbackground = \"#2e3440\"\ndark_background = \"#222730\"\n\
        lighter_background = \"#3b4252\"\nforeground = \"#d8dee9\"\nred = \"#bf616a\"\n\
        yellow = \"#ebcb8b\"\ngreen = \"#a3be8c\"\ncyan = \"#88c0d0\"\nblue = \"#81a1c1\"\n";

    #[test]
    fn omarchy_colours() {
        let (dark, given) = from_omarchy(NORD).unwrap();
        let (dark, vars, notes) = complete(&given, dark, true).unwrap();
        assert!(dark);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(var(&vars, "--surface"), "#2e3440");
        assert_eq!(var(&vars, "--bg"), "#222730");
        assert_eq!(var(&vars, "--text"), "#d8dee9");
        assert_eq!(var(&vars, "--accent"), "#81a1c1");
        assert_eq!(var(&vars, "--ok"), "#a3be8c");
        // Search matches are mixed from yellow and still read.
        assert!(rgb(&vars, "--text").contrast(rgb(&vars, "--highlight")) >= 4.5);

        // Omarchy's "white": light, with a grey red that is lifted to be readable.
        let white = "mode = \"light\"\naccent = \"#6e6e6e\"\nbackground = \"#ffffff\"\n\
                     dark_background = \"#f5f5f5\"\nforeground = \"#000000\"\nred = \"#c0c0c0\"\n";
        let (dark, given) = from_omarchy(white).unwrap();
        assert_eq!(dark, Some(false));
        let (dark, vars, _) = complete(&given, dark, true).unwrap();
        assert!(!dark);
        let panel = rgb(&vars, "--surface");
        assert!(rgb(&vars, "--danger").contrast(panel) >= 4.5);

        assert_eq!(
            from_omarchy("background = \"#000000\"\n").unwrap_err(),
            "its colors.toml has no foreground colour"
        );
        assert_eq!(omarchy_name("tokyo-night"), "Tokyo Night");
        assert_eq!(omarchy_name("catppuccin-latte"), "Catppuccin Latte");
    }

    #[test]
    fn omarchy_current_theme() {
        let dir = std::env::temp_dir().join(format!("p12-omarchy-test-{}", std::process::id()));
        assert!(omarchy_theme_in(&dir).is_none(), "no folder, not Omarchy");
        std::fs::create_dir_all(dir.join("theme")).unwrap();
        std::fs::write(dir.join("theme.name"), "nord\n").unwrap();
        std::fs::write(dir.join("theme/colors.toml"), NORD).unwrap();
        let t = omarchy_theme_in(&dir).unwrap();
        assert_eq!(
            (t.id.as_str(), t.name.as_str(), t.error.as_deref(), t.dark),
            ("system", "Nord", None, true)
        );
        assert_eq!(
            t.palette().unwrap().surface,
            Color32::from_rgb(0x2e, 0x34, 0x40)
        );

        // A theme without colors.toml: its kitty theme.
        std::fs::remove_file(dir.join("theme/colors.toml")).unwrap();
        std::fs::write(
            dir.join("theme/kitty.conf"),
            "background #fafafa\nforeground #383a42\ncolor4 #4078f2\n",
        )
        .unwrap();
        let t = omarchy_theme_in(&dir).unwrap();
        assert_eq!((t.error.as_deref(), t.dark), (None, false));

        std::fs::remove_file(dir.join("theme/kitty.conf")).unwrap();
        let t = omarchy_theme_in(&dir).unwrap();
        assert_eq!(
            t.error.as_deref(),
            Some("the theme has neither colors.toml nor kitty.conf")
        );
        assert!(t.palette().is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_few_colours_make_a_theme() {
        let (_, dark, given) =
            from_toml("text = \"#eceff4\"\naccent = \"#88c0d0\"\npanel = \"#3b4252\"\n").unwrap();
        let (dark, vars, notes) = complete(&given, dark, false).unwrap();
        assert!(dark);
        assert_eq!(vars.len(), KEYS.len());
        assert_eq!(var(&vars, "--surface"), "#3b4252");
        assert_eq!(var(&vars, "--text"), "#eceff4");
        assert!(notes.is_empty(), "{notes:?}");
        let panel = rgb(&vars, "--surface");
        for v in ["--muted", "--ok", "--danger"] {
            assert!(
                rgb(&vars, v).contrast(panel) >= 4.5,
                "{v} {}",
                var(&vars, v)
            );
        }
        assert!(rgb(&vars, "--text").contrast(rgb(&vars, "--highlight")) >= 4.5);
    }

    #[test]
    fn colours_set_are_kept_with_a_note() {
        let (_, dark, given) =
            from_toml("text = \"#555\"\naccent = \"#88c0d0\"\npanel = \"#444444\"\n").unwrap();
        let (_, vars, notes) = complete(&given, dark, false).unwrap();
        assert_eq!(var(&vars, "--text"), "#555555");
        assert!(
            notes
                .iter()
                .any(|n| n.starts_with("text is hard to read on the panel")),
            "{notes:?}"
        );
    }

    #[test]
    fn mistakes_are_explained() {
        let err = |t: &str| {
            from_toml(t)
                .and_then(|(_, d, g)| complete(&g, d, false).map(|_| ()))
                .unwrap_err()
        };
        assert_eq!(
            err("text = \"#fff\"\npanel = \"#000\"\n"),
            "it needs an accent colour (accent = \"#rrggbb\")"
        );
        assert_eq!(
            err("text = \"white\"\n"),
            "text should be a colour such as \"#1e2227\""
        );
        assert_eq!(err("txt = \"#fff\"\n"), "unknown key txt");
    }

    /// A Qommander theme file works as it is; its palette gives ok and danger.
    #[test]
    fn qommander_themes() {
        let file = "name = \"Nord\"\ndark = true\nbackground = \"#2e3440\"\npanel = \"#3b4252\"\n\
                    text = \"#eceff4\"\naccent = \"#88c0d0\"\nselected = \"#ebcb8b\"\nraised = \"#434c5e\"\n\
                    link = \"#8fbcbb\"\n[palette]\nred = \"#ff8a94\"\ngreen = \"#a3be8c\"\n";
        let (name, dark, given) = from_toml(file).unwrap();
        assert_eq!(name, "Nord");
        let (_, vars, _) = complete(&given, dark, false).unwrap();
        assert_eq!(var(&vars, "--bg"), "#2e3440");
        assert_eq!(var(&vars, "--ok"), "#a3be8c");
        // Too faint on the panel, so lifted, as a colour the file didn't set for this would be.
        assert!(rgb(&vars, "--danger").contrast(rgb(&vars, "--surface")) >= 4.5);
    }

    #[test]
    fn light_themes_are_light() {
        let (_, dark, given) =
            from_toml("text = \"#1f2328\"\naccent = \"#1675aa\"\npanel = \"#ffffff\"\n").unwrap();
        let (dark, vars, _) = complete(&given, dark, false).unwrap();
        assert!(!dark);
        assert_eq!(var(&vars, "--on-accent"), "#ffffff");
    }

    /// Tokyo Night from kitty comes out as the built-in one was made.
    #[test]
    fn kitty_themes() {
        let conf = "## name: Tokyo Night\nbackground #1a1b26\nforeground #c0caf5\ncolor1 #f7768e\n\
                    color2 #9ece6a\ncolor3 #e0af68\ncolor4 #7aa2f7\n";
        let (name, given) = from_kitty(conf).unwrap();
        assert_eq!(name, "Tokyo Night");
        let (dark, vars, notes) = complete(&given, None, true).unwrap();
        assert!(dark && notes.is_empty());
        for (v, c) in [
            ("--bg", "#15161e"),
            ("--surface", "#1a1b26"),
            ("--hover", "#242632"),
            ("--accent", "#7aa2f7"),
            ("--highlight", "#5f4f3d"),
        ] {
            assert_eq!(var(&vars, v), c, "{v}");
        }
        assert_eq!(
            from_kitty("foreground #fff\n").unwrap_err(),
            "the kitty theme has no background colour"
        );
    }

    #[test]
    fn saved_themes_load_again() {
        let dir = std::env::temp_dir().join(format!("p12-theme-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.toml");
        let mut vars = HashMap::new();
        for (k, v) in [
            ("--surface", "#202020"),
            ("--text", "#e0e0e0"),
            ("--accent", "#3399ff"),
            ("--highlight", "#5a4a20"),
        ] {
            vars.insert(k.to_string(), v.to_string());
        }
        std::fs::write(&path, theme_text("T", true, &vars)).unwrap();
        let t = load(&path).unwrap();
        assert_eq!(
            (t.id.as_str(), t.name.as_str(), t.error.as_deref()),
            ("user:t", "T", None)
        );
        assert_eq!(var(&t.vars, "--highlight"), "#5a4a20");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(slug("My Theme (mine)"), "my-theme-mine");
        assert_eq!(slug("!!"), "theme");
    }

    #[test]
    fn bundled_themes_are_readable_and_credited() {
        assert_eq!(bundled_themes().len(), 30);
        for t in bundled_themes() {
            assert_eq!(t.error, None, "{}", t.name);
            let credit = t.credit.as_deref().unwrap_or_default();
            assert!(
                credit.starts_with("By ") && credit.contains("licence"),
                "{}: {credit}",
                t.name
            );
            assert!(credit.contains("MIT"), "{}: {credit}", t.name);
            let c = |k: &str| rgb(&t.vars, k);
            assert!(c("--text").contrast(c("--surface")) >= 4.5, "{}", t.name);
            assert!(
                c("--on-accent").contrast(c("--accent")) >= 4.5,
                "{}",
                t.name
            );
            assert!(c("--text").contrast(c("--highlight")) >= 4.5, "{}", t.name);
        }
        let light = bundled_themes().iter().filter(|t| !t.dark).count();
        assert_eq!(light, 14);
    }

    #[test]
    fn built_in_palettes() {
        for (id, _) in BUILT_IN {
            for dark in [false, true] {
                let p = Palette::built_in(id, dark).unwrap_or_else(|| panic!("{id}"));
                assert!(colour_contrast(p.text, p.surface) >= 4.5, "{id}");
            }
        }
        assert!(Palette::built_in("system", true).unwrap().dark);
        assert!(!Palette::built_in("system", false).unwrap().dark);
        assert_eq!(
            Palette::built_in("dracula", false).unwrap().accent,
            Color32::from_rgb(0xbd, 0x93, 0xf9)
        );
        assert!(Palette::built_in("nope", false).is_none());
        let t = &bundled_themes()[0];
        assert!(t.palette().is_some());
    }

    fn colour_contrast(a: Color32, b: Color32) -> f64 {
        let rgb = |c: Color32| Rgb(c.r().into(), c.g().into(), c.b().into());
        rgb(a).contrast(rgb(b))
    }
}
