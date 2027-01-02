//! Settings: zoom, font, theme, audition and the rest. Saved as JSON in the app's config
//! directory, in the same file and format as versions up to 1.1.2.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{files, paths};

/// Version of DISCLAIMER.md that users must accept before using the app.
/// Increase it whenever the disclaimer text changes, so everyone is asked
/// again.
pub const DISCLAIMER_VERSION: u32 = 4;

const ZOOM_STEPS: [f64; 9] = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5];

/// How many files File → Open recent lists.
const MAX_RECENT_FILES: usize = 8;

/// UI font. The serialized names are those of versions up to 1.1.2.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Font {
    Fira,
    JetbrainsMono,
    Hack,
    System,
}

impl Font {
    /// Every font, in menu order, with its display name.
    pub const ALL: [(Font, &'static str); 4] = [
        (Font::Fira, "Fira Code"),
        (Font::JetbrainsMono, "JetBrains Mono"),
        (Font::Hack, "Hack"),
        (Font::System, "System font"),
    ];
}

/// What auditioning a patch does besides loading it into the edit buffer.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Audition {
    /// Play a note after loading the patch.
    pub play_note: bool,
    /// MIDI note number; 60 is C3, the Prophet 12's middle C.
    pub note: u8,
    pub length_ms: u16,
    /// 1-16, or 0 to use the channel set on the synth.
    pub channel: u8,
    /// Audition each patch the arrow keys move to.
    pub on_move: bool,
}

impl Default for Audition {
    fn default() -> Self {
        Self {
            play_note: true,
            note: 60,
            length_ms: 1000,
            channel: 0,
            on_move: false,
        }
    }
}

impl Audition {
    /// Keeps values in the ranges the app offers.
    pub fn clamped(self) -> Self {
        Self {
            note: self.note.min(127),
            length_ms: self.length_ms.clamp(100, 10_000),
            channel: self.channel.min(16),
            ..self
        }
    }
}

/// What a drop within the Prophet 12 pane does, as last chosen in its dialog.
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rearrange {
    #[default]
    Swap,
    Move,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub zoom: f64,
    pub font: Font,
    /// On Omarchy, use the desktop's monospace font instead of `font`. A field of its own, as
    /// versions up to 1.1.2 read this file and don't know that font.
    pub omarchy_font: bool,
    /// A built-in theme's `data-theme` name, or a file theme's id (see `themes`).
    pub theme: String,
    /// Themes marked as favourites, listed first.
    pub theme_favourites: Vec<String>,
    pub audition: Audition,
    /// The disclaimer version the user accepted; 0 if none.
    pub disclaimer_accepted: u32,
    /// The Prophet 12 pane's share of the window width, 0.25-0.75.
    pub split: f64,
    /// `.syx` files opened or saved in the File pane, newest first.
    pub recent_files: Vec<String>,
    pub rearrange: Rearrange,
    /// Whether a patch picked in the Prophet 12 pane is selected on the synth.
    pub follow_list: bool,
    /// Whether the Controls page's knobs move to a new sound's values rather
    /// than jump.
    pub smooth_knobs: bool,
    /// Whether pointing at things shows what they do.
    pub hover_help: bool,
    /// Whether the Controls page draws cables from the modulation sources.
    pub cables: bool,
    /// How thick those cables are, times the usual.
    pub cable_thickness: f32,
    /// Whether the keyboard panel is shown.
    pub keyboard_shown: bool,
    /// Whether its keys are folded away, leaving the row above them.
    pub keyboard_folded: bool,
    /// The MIDI input played through to the synth, by its name without the
    /// numbers the system adds.
    pub keyboard_input: Option<String>,
    /// Whether that input's clock is passed on to the synth too.
    pub keyboard_clock: bool,
    /// The octave of the panel's lowest C; 3 has the synth's middle C. Not
    /// saved: the keys start at C0 each time.
    #[serde(skip)]
    pub keyboard_octave: i8,
    /// How hard the panel's keys are played, 1-127.
    pub keyboard_velocity: u8,
    /// The last program seen selected on the synth, e.g. "U1:05", for the
    /// Controls page's arrows to step from until the synth says where it is.
    pub last_program: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            font: Font::Fira,
            omarchy_font: false,
            theme: "system".into(),
            theme_favourites: Vec::new(),
            audition: Audition::default(),
            disclaimer_accepted: 0,
            split: 0.5,
            recent_files: Vec::new(),
            rearrange: Rearrange::Swap,
            hover_help: true,
            follow_list: false,
            smooth_knobs: true,
            cables: false,
            cable_thickness: 1.0,
            keyboard_shown: false,
            keyboard_folded: false,
            keyboard_input: None,
            keyboard_clock: false,
            keyboard_octave: 0,
            keyboard_velocity: 100,
            last_program: None,
        }
    }
}

/// The menu label for a recent file: its name, then its folder.
pub fn recent_label(path: &str) -> String {
    let path = std::path::Path::new(path);
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => format!("{name}    ({})", dir.display()),
        _ => name.into_owned(),
    }
}

/// Puts `path` first in the recent files.
pub fn remember_file(settings: &mut Settings, path: &str) {
    settings.recent_files.retain(|p| p != path);
    settings.recent_files.insert(0, path.to_owned());
    settings.recent_files.truncate(MAX_RECENT_FILES);
}

fn path() -> Option<PathBuf> {
    paths::config_dir().map(|dir| dir.join("settings.json"))
}

/// The saved settings, or the defaults.
pub fn load() -> Settings {
    let saved = path()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|json| serde_json::from_str(&json).ok());
    checked(saved.unwrap_or_default())
}

/// As `load`, but a file that can't be read is set aside, and what to tell the
/// user is returned too.
pub fn load_or_set_aside() -> (Settings, Option<String>) {
    let Some(path) = path() else {
        return Default::default();
    };
    let (saved, problem) = files::read_own(&path, |json| {
        serde_json::from_str(json).map_err(|e| e.to_string())
    });
    (checked(saved.unwrap_or_default()), problem)
}

fn checked(mut settings: Settings) -> Settings {
    settings.zoom = settings
        .zoom
        .clamp(ZOOM_STEPS[0], ZOOM_STEPS[ZOOM_STEPS.len() - 1]);
    settings
}

/// Saves the settings; a failure only means they aren't kept for next time.
pub fn save(settings: &Settings) {
    let Some(path) = path() else { return };
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = files::write(&path, json.as_bytes());
    }
}

/// The next zoom step in `direction` (+1 bigger, -1 smaller, 0 actual size).
pub fn step_zoom(current: f64, direction: i32) -> f64 {
    match direction {
        0 => 1.0,
        d if d > 0 => ZOOM_STEPS
            .iter()
            .copied()
            .find(|&z| z > current + 0.001)
            .unwrap_or(current),
        _ => ZOOM_STEPS
            .iter()
            .rev()
            .copied()
            .find(|&z| z < current - 0.001)
            .unwrap_or(current),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_steps() {
        assert_eq!(step_zoom(1.0, 1), 1.1);
        assert_eq!(step_zoom(1.0, -1), 0.9);
        assert_eq!(step_zoom(2.5, 1), 2.5);
        assert_eq!(step_zoom(0.8, -1), 0.8);
        assert_eq!(step_zoom(1.3, -1), 1.25); // off-step values snap to a step
        assert_eq!(step_zoom(1.75, 0), 1.0);
    }

    #[test]
    fn recent_files_newest_first_without_repeats() {
        let mut settings = Settings::default();
        for i in 0..10 {
            remember_file(&mut settings, &format!("/syx/{i}.syx"));
        }
        remember_file(&mut settings, "/syx/5.syx");
        assert_eq!(settings.recent_files.len(), MAX_RECENT_FILES);
        assert_eq!(settings.recent_files[0], "/syx/5.syx");
        assert_eq!(settings.recent_files[1], "/syx/9.syx");
        assert_eq!(
            settings
                .recent_files
                .iter()
                .filter(|p| *p == "/syx/5.syx")
                .count(),
            1
        );
    }
}
