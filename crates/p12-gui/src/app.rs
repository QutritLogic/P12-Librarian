//! The app's state and everything it does: connecting, reading, writing,
//! the File pane's list, tags, settings. Drawing is in `view.rs`, dialogs in
//! `dialogs.rs`.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use eframe::egui;
use p12_core::Location;
use p12_core::Program;

use crate::backend::{self, Backend, Patch, Ports, WriteReport};
use crate::control::{Controls, Sent};
use crate::dialogs::{self, Dialog, Pending, Replace};
use crate::find;
use crate::keyboard;
use crate::plan::{self, ALL_BANKS, PROGRAMS_PER_BANK, Pairs, Query, SearchFilter, USER_BANKS};
use crate::settings::{self, Font, Rearrange, Settings};
use crate::sheet::{Sheet, SheetRow, SheetSection};
use crate::style;
use crate::table::{CompareKind, DropZone, Row, TableState};
use crate::tags::{self, Change, Tags};
use crate::themes::{self, FileTheme, Palette};

/// The window's size at 100% zoom when the app starts, and the smallest it can be.
/// How often, and how far apart, connecting is tried again after the synth
/// comes back and doesn't answer.
/// How often the sound being edited is read again.
const POLL: Duration = Duration::from_secs(2);
/// How long after a click a second one still makes it a double click, with some
/// to spare. A question sooner would take the second click.
const DOUBLE_CLICK: Duration = Duration::from_millis(350);

const RETRIES: u8 = 4;
const RETRY_AFTER: Duration = Duration::from_secs(3);

pub const WINDOW_SIZE: egui::Vec2 = egui::vec2(1280.0, 820.0);
pub const MIN_WINDOW_SIZE: egui::Vec2 = egui::vec2(960.0, 600.0);

/// Tooltip suffix for buttons that need the synth.
pub const OFFLINE: &str = "\n\nConnect to the Prophet 12 first.";

/// The two panes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    Synth,
    File,
}

/// The status bar message. `undo` is the restore point that undoes the change just made.
pub struct Status {
    pub text: String,
    pub error: bool,
    pub undo: Option<String>,
}

/// Work done on the UI thread once a job on the worker thread has finished.
pub type Apply = Box<dyn FnOnce(&mut App) + Send>;

/// A drag of patches in progress.
pub struct Drag {
    pub ids: Vec<u32>,
    pub from: Pane,
    /// What the drag shows next to the pointer.
    pub label: String,
}

/// An open right-click menu.
pub struct ContextMenu {
    pub pane: Pane,
    pub pos: egui::Pos2,
}

/// What the bank sheet is made of, from the Export bank sheet dialog.
pub struct SheetChoice {
    pub from_synth: bool,
    pub banks: Vec<String>,
    pub pdf: bool,
}

/// What the middle of the window shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    /// The Prophet 12 and File panes.
    Patches,
    /// The synth's parameters. The app opens on these.
    #[default]
    Controls,
}

/// A slot picked in the Prophet 12 pane, on its way to being selected on the synth.
struct Picked {
    slot: Location,
    at: Instant,
    /// The sound on the synth has been checked for changes since.
    checked: bool,
}

/// A sound that was replaced before it was stored.
pub struct Recovered {
    pub program: Program,
    /// The slot it came from, if known.
    pub slot: Option<Location>,
    /// It was replaced without the user choosing to, so say so in a dialog
    /// rather than only in a line at the bottom.
    pub announce: bool,
}

pub struct App {
    pub page: Page,
    pub controls: Controls,
    /// The sound last compared, of which a copy has been saved.
    compared: Option<Program>,
    /// When the Controls page last read the sound again.
    pub polled_at: Instant,
    /// The program last selected on the synth, if it has said.
    synth_selected: Option<Location>,
    /// Whether that was worked out by comparing sounds, not told by the synth.
    slot_guessed: bool,
    picked: Option<Picked>,
    /// Look for the slot of the sound when it has next been read.
    find_sound: bool,
    search: Option<find::Search>,
    pub backend: Arc<Backend>,
    pub settings: Settings,
    /// Themes from files: those that come with the app, then the user's.
    pub file_themes: Vec<FileTheme>,
    /// On Omarchy, the desktop's current theme, which System follows.
    pub omarchy_theme: Option<FileTheme>,
    /// On Omarchy, the desktop's monospace font, or why it can't be used.
    pub desktop_font: Option<Result<style::DesktopFont, String>>,
    themes_changed: Arc<AtomicBool>,
    fonts_changed: Arc<AtomicBool>,
    /// When to read the desktop's font again after it changed (once its file is written).
    fonts_at: Option<Instant>,
    _theme_watcher: Option<notify::RecommendedWatcher>,
    /// The colours shown now.
    pub palette: Palette,
    /// The font the fonts were last set up for, and whether that was the desktop's.
    font_shown: Option<(Font, bool)>,
    pub tags: Tags,

    // Connection
    pub ports: Ports,
    pub input: Option<usize>,
    pub output: Option<usize>,
    pub connected: bool,
    /// The synth's OS version while connected, e.g. "1.4.2".
    pub os_version: String,
    /// The name of the patch last loaded into the edit buffer by Audition, shown in the menu bar.
    pub auditioned: Option<String>,
    /// Copies of sounds replaced unsaved, offered to be brought back one at a
    /// time, the first first.
    pub recovered: Vec<Recovered>,
    /// The sound being read may be the last of those, still on the synth after
    /// all: it connected again, or what was to replace the sound failed.
    may_be_there: bool,
    /// In zen mode: whether the window was fullscreen before it.
    pub zen: Option<bool>,
    /// The sound is such a copy brought back, from this slot if known.
    pub brought_back: Option<Option<Location>>,
    /// The port names connected to, to notice when they disappear.
    connected_ports: Option<(String, String)>,
    /// Connect by itself when a Prophet 12 appears; off after Disconnect, on after Connect.
    auto_connect: bool,
    /// Port names last seen, to act only when something changes.
    seen_ports: Vec<String>,
    next_port_check: Instant,
    /// A freshly plugged-in synth may need a moment before it answers.
    connect_at: Option<Instant>,
    /// Further attempts to connect if the synth that came back doesn't answer.
    retries_left: u8,

    /// What the keyboard panel holds down.
    pub keyboard: keyboard::State,
    /// The MIDI input passed through to the synth, if it is plugged in.
    listening: Option<String>,
    /// Why that input couldn't be opened.
    pub keyboard_error: Option<String>,

    // Synth side: patches read from the synth, by slot.
    pub synth_patches: BTreeMap<String, Patch>,
    pub bank: &'static str,
    pub synth_table: TableState,
    pub synth_search: String,
    pub synth_fav_only: bool,

    // File side
    pub file_path: Option<String>,
    pub file_patches: Vec<Patch>,
    pub file_table: TableState,
    pub file_search: String,
    pub file_fav_only: bool,
    /// The list has changes that aren't saved to its file yet.
    pub file_dirty: bool,
    /// Show the Compare column in both panes.
    pub comparing: bool,

    // Activity
    pub busy: Option<String>,
    /// The running job stores programs on the synth, so the app mustn't close.
    pub writing: bool,
    /// Closing was asked for during a write: close once it has finished.
    pub close_when_done: bool,
    pub cancellable: bool,
    job: Option<Receiver<Result<Apply, String>>>,
    pub status: Option<Status>,
    pub backup_dir: String,
    pub dialog: Option<Dialog>,
    /// What to say about the app's own files that couldn't be read at start.
    pub unreadable: Vec<String>,
    pub context_menu: Option<ContextMenu>,
    /// True until the user accepts the disclaimer; nothing touches the synth before that.
    pub must_accept: bool,
    pub drag: Option<Drag>,
    /// The bank tab a drag is held over, and since when: it opens after half a second.
    pub tab_hover: Option<(&'static str, Instant)>,
    /// The pane last clicked, for keyboard shortcuts such as F2.
    pub active_pane: Pane,
    /// The window may close: unsaved changes were discarded.
    pub may_close: bool,
    /// The zoom the window's minimum size was last set for.
    window_zoom: Option<f64>,
}

impl Drop for App {
    /// Nothing is left sounding when the app closes, and the synth has the
    /// sound with its changes.
    fn drop(&mut self) {
        if self.end_compare() {
            self.backend.cancel();
            self.backend.finish_sending();
        }
        self.backend.stop_playing();
    }
}

/// Brings the window up, when it stayed open for something that has to be seen.
/// Wayland lets an app do no such thing.
pub fn show_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        let (settings, settings_problem) = settings::load_or_set_aside();
        let (tags, tags_problem) = tags::load();
        style::hover_help(&ctx, settings.hover_help);
        let themes_changed = Arc::new(AtomicBool::new(false));
        let fonts_changed = Arc::new(AtomicBool::new(false));
        let watcher = themes::watch(
            ctx.clone(),
            Arc::clone(&themes_changed),
            Arc::clone(&fonts_changed),
        );
        let mut app = Self {
            page: Page::default(),
            controls: Controls::default(),
            compared: None,
            synth_selected: None,
            slot_guessed: false,
            picked: None,
            find_sound: false,
            search: None,
            polled_at: Instant::now(),
            backend: Arc::new(Backend::new(ctx.clone())),
            must_accept: settings.disclaimer_accepted < settings::DISCLAIMER_VERSION,
            settings,
            file_themes: load_file_themes(),
            omarchy_theme: themes::omarchy_theme(),
            desktop_font: themes::is_omarchy().then(style::desktop_font),
            themes_changed,
            fonts_changed,
            fonts_at: None,
            _theme_watcher: watcher,
            palette: Palette::built_in("system", true).expect("built-in theme"),
            font_shown: None,
            tags,
            ports: Ports {
                inputs: Vec::new(),
                outputs: Vec::new(),
            },
            input: None,
            output: None,
            connected: false,
            auditioned: None,
            recovered: Vec::new(),
            may_be_there: false,
            zen: None,
            brought_back: None,
            os_version: String::new(),
            connected_ports: None,
            auto_connect: true,
            seen_ports: Vec::new(),
            next_port_check: Instant::now() + Duration::from_secs(2),
            connect_at: None,
            keyboard: keyboard::State::default(),
            listening: None,
            keyboard_error: None,
            retries_left: 0,
            synth_patches: BTreeMap::new(),
            bank: "U1",
            synth_table: TableState::default(),
            synth_search: String::new(),
            synth_fav_only: false,
            file_path: None,
            file_patches: Vec::new(),
            file_table: TableState::default(),
            file_search: String::new(),
            file_fav_only: false,
            file_dirty: false,
            comparing: false,
            busy: None,
            writing: false,
            close_when_done: false,
            cancellable: false,
            job: None,
            status: None,
            backup_dir: crate::paths::backup_dir()
                .map(|d| d.display().to_string())
                .unwrap_or_default(),
            dialog: None,
            unreadable: settings_problem.into_iter().chain(tags_problem).collect(),
            context_menu: None,
            drag: None,
            tab_hover: None,
            active_pane: Pane::Synth,
            may_close: false,
            window_zoom: None,
        };
        if app.must_accept {
            app.dialog = Some(Dialog::disclaimer(true));
        } else {
            app.start();
        }
        app
    }

    // ───────────────────────────── Frame upkeep ─────────────────────────────

    /// Picks up a finished job. For `App::logic`, so that it also happens while
    /// the window is hidden: a quit may be waiting for it.
    pub fn finish_job(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.job
            && let Some(result) = match rx.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                // The job panicked. Without this the app would stay busy.
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("The operation stopped unexpectedly.".into()))
                }
            }
        {
            self.job = None;
            self.busy = None;
            self.writing = false;
            self.backend.clear_progress();
            match result {
                Ok(apply) => apply(self),
                Err(e) => self.error(e),
            }
            if std::mem::take(&mut self.close_when_done) {
                // Stay open if it failed, so that the message can be read.
                if self.status.as_ref().is_some_and(|s| s.error) {
                    show_window(ctx);
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
        // Nothing else asks for another look while the window is hidden.
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }

    /// Keeps up with the sound being edited: what is changed and selected on
    /// the synth. For `App::logic`: a change of program while the window is
    /// hidden must not lose unsaved changes.
    pub fn follow_sound(&mut self, ctx: &egui::Context) {
        let (before, replaced, changes) = self.backend.take_changes();
        self.controls.smooth = self.settings.smooth_knobs;
        self.controls.cable_thickness = self.settings.cable_thickness;
        for change in before {
            self.controls.received(change);
        }
        if replaced {
            self.controls.replaced();
            self.keep_lost(true);
            self.brought_back = None;
        }
        match self.backend.take_sound() {
            Some(Some(sound)) => {
                self.controls.load(&sound);
                self.check_still_there(&sound);
                if std::mem::take(&mut self.find_sound) {
                    let slot = self.synth_selected.or_else(|| self.last_program());
                    self.search = Some(find::Search::new(sound, slot));
                }
            }
            Some(None) => {
                self.controls.unread();
                self.may_be_there = false;
            }
            None => {}
        }
        for (location, program) in self.backend.take_slots() {
            self.search_on(location, program.as_ref());
        }
        // One slot at a time, and not while something else is using the synth.
        if self.connected
            && self.busy.is_none()
            && let Some(search) = &mut self.search
            && let Some(location) = search.next_slot()
        {
            if search.asked == 2 {
                self.info("Looking through the programs for the one being edited…");
            }
            self.backend.read_slot(location);
        }
        if let Some(sound) = self.backend.take_polled()
            && self.controls.polled(&sound)
        {
            self.keep_lost(true);
            self.brought_back = None;
        }
        if let Some(globals) = self.backend.take_globals() {
            self.controls.load_globals(&globals);
        }
        for change in changes {
            self.controls.received(change);
        }
        if let Some(name) = self.backend.take_kept().pop() {
            self.info(format!(
                "\"{name}\" had changes. A copy is in Recovered sounds."
            ));
        }
        if let Some(e) = self.backend.take_not_kept() {
            self.error(e);
        }
        if let Some((e, slot)) = self.backend.take_refused() {
            // Still the sound from before.
            self.synth_selected = slot;
            self.controls.read_again();
            self.controls.mark_unsaved();
            self.error(e);
        }
        self.go_to_picked(ctx);
        // Not under a dialog, menu or drag, which act on what is shown.
        let free = self.dialog.as_ref().is_none_or(Dialog::follows_synth);
        if free
            && self.context_menu.is_none()
            && self.drag.is_none()
            && let Some(location) = self.backend.take_selection()
        {
            self.follow_synth(location);
        }
        // Once nothing else is being asked or done.
        if self.dialog.is_none()
            && self.context_menu.is_none()
            && self.drag.is_none()
            && !(self.connected && self.may_be_there)
            && self.recovered.first().is_some_and(|r| r.announce)
        {
            self.dialog = Some(Dialog::Recovered);
        }
        if !self.connected {
            return;
        }
        // Read on every page, so that there is something to make a copy from.
        if self.busy.is_none() && self.controls.wants_sound() {
            self.backend.read_sound();
            self.polled_at = Instant::now();
        }
        // The synth doesn't report every change, so it is asked now and then,
        // though not while something is being done here.
        let idle = self.busy.is_none()
            && self.dialog.as_ref().is_none_or(Dialog::follows_synth)
            && !ctx.input(|i| i.pointer.any_down());
        if idle && self.polled_at.elapsed() >= POLL {
            self.polled_at = Instant::now();
            self.backend.poll_sound();
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    /// Saves a copy of any sound just replaced with changes unsaved, and offers
    /// to bring it back, in a dialog if `announce`. Call before what says where
    /// it came from moves on.
    fn keep_lost(&mut self, announce: bool) {
        for program in self.controls.take_lost() {
            if let Err(e) = backend::keep_recovered(&program) {
                self.error(e);
            }
            let slot = self.sound_slot();
            // One only said at the bottom gives way to anything newer. Those to
            // be announced wait their turn, so that a dialog doesn't change
            // while it is being read.
            self.recovered.retain(|r| r.announce);
            self.recovered.push(Recovered {
                program,
                slot,
                announce,
            });
        }
    }

    /// Takes back the offer of a copy of `sound`, just read, if it turns out
    /// that the sound wasn't replaced. It still has changes that aren't saved.
    fn check_still_there(&mut self, sound: &Program) {
        if std::mem::take(&mut self.may_be_there)
            && let Some(last) = self.recovered.last()
            && backend::same_sound(&last.program, sound)
        {
            self.recovered.pop();
            self.controls.mark_unsaved();
        }
    }

    /// What was to replace the sound being edited failed, so that is read again
    /// to see that it is still there.
    fn not_replaced(&mut self, unsaved: bool, e: String) {
        self.controls.read_again();
        if unsaved {
            self.controls.mark_unsaved();
            self.may_be_there = true;
        }
        self.error(e);
    }

    /// The slot the sound being edited came from, if known.
    fn sound_slot(&self) -> Option<Location> {
        let selected = self.synth_selected.filter(|_| self.auditioned.is_none());
        self.brought_back.unwrap_or(selected)
    }

    /// The slot bringing a sound back selects on the synth: the one it came
    /// from, if that is known and the synth takes program changes.
    pub fn return_slot(&self, recovered: &Recovered) -> Option<Location> {
        recovered
            .slot
            .filter(|_| self.backend.midi_setup().takes_program_change)
    }

    /// Puts the copy offered back in the synth's edit buffer.
    pub fn bring_back(&mut self) {
        if !self.connected || self.busy.is_some() {
            return;
        }
        if self.recovered.is_empty() {
            return;
        }
        let recovered = self.recovered.remove(0);
        self.end_compare();
        // What is there now is kept in turn, if it holds changes.
        let unsaved = self.controls.unsaved();
        self.controls.set_aside();
        self.keep_lost(true);
        let slot = self.return_slot(&recovered);
        self.backend.replacing_sound();
        self.run("Bringing it back", false, move |b| {
            let sent = b.load_sound(&recovered.program, slot);
            Ok(Box::new(move |app: &mut App| {
                let stored = match sent {
                    Ok(stored) => stored,
                    Err(e) => {
                        app.recovered.insert(0, recovered);
                        app.not_replaced(unsaved, e);
                        return;
                    }
                };
                app.controls.replaced();
                match stored {
                    // What it is compared with again, as before it was left.
                    Some(stored) => app.controls.mark_saved(&stored),
                    // It isn't stored anywhere.
                    None => app.controls.mark_unsaved(),
                }
                app.auditioned = None;
                let name = recovered.program.name();
                if let Some(slot) = slot {
                    // The synth is on its program again, as before it was left.
                    app.follow_synth(slot);
                    app.info(format!(
                        "Brought \"{name}\" back on {slot}. Nothing was stored."
                    ));
                } else {
                    app.brought_back = Some(recovered.slot);
                    app.info(format!(
                        "Brought \"{name}\" back into the edit buffer. Nothing was stored."
                    ));
                }
            }))
        });
    }

    /// Sends what was changed on the Controls page.
    pub fn send(&self, sent: Vec<Sent>) {
        for sent in sent {
            match sent {
                Sent::Parameter(number, value) => self.backend.set_parameter(number, value),
                Sent::Pattern(layer, pattern) => self.backend.set_pattern(layer, pattern),
            }
        }
    }

    /// Lets the sound being edited be heard without its changes. Those are then
    /// only in the app, so a copy is saved first.
    pub fn start_compare(&mut self) {
        if !self.connected || self.busy.is_some() || !self.controls.can_compare() {
            return;
        }
        let Some(copy) = self.controls.copy() else {
            return;
        };
        // One is enough, however often it is compared.
        if self.compared.as_ref() != Some(&copy) {
            if let Err(e) = backend::keep_recovered(&copy) {
                self.error(e);
                return;
            }
            self.compared = Some(copy);
        }
        let sent = self.controls.compare(true);
        self.send(sent);
    }

    /// Goes on with the saved sound, if it was loaded again on the synth rather
    /// than compared. A copy of the one with the changes is kept.
    pub fn drop_edited(&mut self) {
        self.controls.drop_edited();
        self.keep_lost(false);
    }

    /// Whether the synth's own Compare is on, so that the sound being edited
    /// can't be stored. Says so.
    fn compare_in_the_way(&mut self) -> bool {
        let on = self.controls.compared_on_synth();
        if on {
            self.error(
                "Compare is on on the synth, so it would store the sound without your changes. Turn it off there first. Nothing was written.",
            );
        }
        on
    }

    /// Puts the changes back in the sound being edited, unless the synth's own
    /// Compare has them. Returns whether they were out.
    pub fn end_compare(&mut self) -> bool {
        let comparing = self.controls.comparing() && !self.controls.compared_on_synth();
        if comparing && self.connected {
            let sent = self.controls.compare(false);
            self.send(sent);
        }
        comparing
    }

    /// Picks up theme file changes and port changes; keeps the look in step
    /// with the settings.
    pub fn tick(&mut self, ctx: &egui::Context) {
        if self.themes_changed.swap(false, Ordering::Relaxed) {
            self.reload_themes();
        }
        if self.fonts_changed.swap(false, Ordering::Relaxed) {
            self.fonts_at = Some(Instant::now() + Duration::from_millis(300));
        }
        if let Some(at) = self.fonts_at {
            if Instant::now() >= at {
                self.fonts_at = None;
                self.desktop_font = themes::is_omarchy().then(style::desktop_font);
                self.font_shown = None;
            } else {
                ctx.request_repaint_after(at - Instant::now());
            }
        }
        let system_dark = ctx
            .system_theme()
            .map_or_else(system_prefers_dark, |t| t == egui::Theme::Dark);
        let palette = self.theme_palette(&self.settings.theme, system_dark);
        if palette != self.palette || self.font_shown.is_none() {
            self.palette = palette;
            style::apply(ctx, &self.palette);
        }
        let fonts = (self.settings.font, self.uses_desktop_font());
        if self.font_shown != Some(fonts) {
            let desktop = self.desktop_font.as_ref().and_then(|f| f.as_ref().ok());
            ctx.set_fonts(style::fonts(fonts.0, desktop, fonts.1));
            self.font_shown = Some(fonts);
        }
        if (ctx.zoom_factor() - self.settings.zoom as f32).abs() > 0.001 {
            ctx.set_zoom_factor(self.settings.zoom as f32);
        } else {
            self.fit_window(ctx);
        }
        // An attempt that falls due while something else runs waits for it.
        if let Some(at) = self.connect_at {
            if self.connected || !self.auto_connect {
                self.connect_at = None;
            } else if Instant::now() >= at && self.busy.is_none() {
                self.connect_at = None;
                self.connect(true);
            }
        }
        if Instant::now() >= self.next_port_check {
            self.next_port_check = Instant::now() + Duration::from_secs(2);
            self.watch_ports();
        }
        if !self.must_accept {
            self.sync_keyboard();
            // After the disclaimer, which comes back when the settings are gone.
            if self.dialog.is_none() && !self.unreadable.is_empty() {
                self.dialog = Some(Dialog::Unreadable);
            }
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }

    /// Whether the desktop's font is shown: chosen, on Omarchy, and one the app can draw.
    pub fn uses_desktop_font(&self) -> bool {
        self.settings.omarchy_font && matches!(self.desktop_font, Some(Ok(_)))
    }

    /// The System theme's name: "System (Omarchy: Nord)" on Omarchy.
    pub fn system_theme_name(&self) -> String {
        match &self.omarchy_theme {
            Some(t) if t.name.is_empty() => "System (Omarchy)".into(),
            Some(t) => format!("System (Omarchy: {})", t.name),
            None => themes::BUILT_IN[0].1.into(),
        }
    }

    /// The colours of a theme; one whose file is gone or has a mistake shows as System until fixed.
    /// On Omarchy, System is the desktop's theme, unless the app can't read it.
    pub fn theme_palette(&self, id: &str, system_dark: bool) -> Palette {
        let omarchy = || self.omarchy_theme.as_ref().and_then(FileTheme::palette);
        (id == "system")
            .then(omarchy)
            .flatten()
            .or_else(|| Palette::built_in(id, system_dark))
            .or_else(|| {
                self.file_themes
                    .iter()
                    .find(|t| t.id == id)
                    .and_then(FileTheme::palette)
            })
            .or_else(omarchy)
            .or_else(|| Palette::built_in("system", system_dark))
            .expect("built-in theme")
    }

    /// Whether a theme can be used now: built-in ones always, file ones if they read without error.
    pub fn usable_theme(&self, id: &str) -> bool {
        themes::BUILT_IN.iter().any(|(t, _)| *t == id)
            || self
                .file_themes
                .iter()
                .any(|t| t.id == id && t.error.is_none())
    }

    // ───────────────────────────── Messages ─────────────────────────────

    pub fn info(&mut self, text: impl Into<String>) {
        self.status = Some(Status {
            text: text.into(),
            error: false,
            undo: None,
        });
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.status = Some(Status {
            text: text.into(),
            error: true,
            undo: None,
        });
    }

    /// Reports a change on the synth, offering to undo it from its backup:
    /// `text` when it went through, `failure` when it didn't.
    fn changed(&mut self, text: &str, backup_path: String, failure: Option<String>) {
        let error = failure.is_some();
        let text = failure.unwrap_or_else(|| {
            format!("{text} The previous contents are kept as a restore point.")
        });
        self.status = Some(Status {
            text,
            error,
            undo: Some(backup_path),
        });
    }

    // ───────────────────────────── Jobs ─────────────────────────────

    /// Runs one operation at a time on a worker thread and turns errors into the
    /// status message. The job's result is applied on the UI thread.
    pub fn run(
        &mut self,
        label: &str,
        cancellable: bool,
        job: impl FnOnce(&Arc<Backend>) -> Result<Apply, String> + Send + 'static,
    ) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(label.to_string());
        self.cancellable = cancellable;
        self.backend.clear_progress();
        self.status = None;
        let (tx, rx) = mpsc::channel();
        let backend = Arc::clone(&self.backend);
        std::thread::spawn(move || {
            let _ = tx.send(job(&backend));
        });
        self.job = Some(rx);
    }

    /// `run` for a job that stores programs on the synth: it can't be
    /// cancelled, and closing the app waits for it.
    fn run_write(
        &mut self,
        label: &str,
        job: impl FnOnce(&Arc<Backend>) -> Result<Apply, String> + Send + 'static,
    ) {
        if self.busy.is_none() {
            // The sound being edited is put back after the write, so it has to
            // be the one with its changes.
            let compared = self.end_compare();
            self.run(label, false, move |b| {
                if compared {
                    b.finish_sending();
                }
                job(b)
            });
            self.writing = true;
        }
    }

    /// Writes a restore point back to the synth: Undo, or Restore in the Restore points dialog.
    pub fn restore_from(&mut self, path: String, what: String) {
        self.run_write("Restoring", move |b| {
            let report = b.restore(&path)?;
            Ok(Box::new(move |app: &mut App| {
                app.stored(&report);
                let count = plan::count(report.written.len(), "slot", "slots");
                app.changed(
                    &format!("{what}: restored and verified {count}."),
                    report.backup_path,
                    report.failure,
                );
            }))
        });
    }

    pub fn undo(&mut self) {
        if let Some(path) = self.status.as_ref().and_then(|s| s.undo.clone())
            && self.connected
            && self.busy.is_none()
        {
            self.restore_from(path, "Undone".into());
        }
    }

    /// Puts patches read back from the synth in their slots, and empties the
    /// slots that couldn't be read after a write.
    fn absorb(&mut self, written: &[Patch], unread: &[String]) {
        for slot in unread {
            self.synth_patches.remove(slot);
        }
        for p in written {
            self.synth_patches.insert(p.slot().to_string(), p.clone());
        }
    }

    /// Takes in what a write of slots changed. If the sound being edited was
    /// replaced too, the page starts from the new one, as when a program is
    /// selected: it isn't the old one with unsaved changes.
    fn stored(&mut self, report: &WriteReport) {
        self.absorb(&report.written, &report.unread);
        if report.loaded {
            self.backend.replacing_sound();
            self.controls.replaced();
            self.keep_lost(true);
            self.brought_back = None;
        }
    }

    // ───────────────────────────── Connection ─────────────────────────────

    /// Port names change index when devices come and go, so the choice is kept by name.
    fn apply_ports(&mut self, next: Ports) {
        let input_name = self.input.and_then(|i| self.ports.inputs.get(i).cloned());
        let output_name = self.output.and_then(|i| self.ports.outputs.get(i).cloned());
        self.ports = next;
        let find = |names: &[String], keep: Option<String>| {
            keep.and_then(|k| names.iter().position(|n| *n == k))
                .or_else(|| {
                    names
                        .iter()
                        .position(|n| n.to_lowercase().contains("prophet 12"))
                })
        };
        self.input = find(&self.ports.inputs, input_name);
        self.output = find(&self.ports.outputs, output_name);
    }

    fn port_names(ports: &Ports) -> Vec<String> {
        ports.inputs.iter().chain(&ports.outputs).cloned().collect()
    }

    pub fn refresh_ports(&mut self) {
        match Backend::list_ports() {
            Ok(next) => {
                self.seen_ports = Self::port_names(&next);
                self.apply_ports(next);
            }
            Err(e) => self.error(e),
        }
    }

    pub fn connect(&mut self, quiet: bool) {
        let (Some(input), Some(output)) = (self.input, self.output) else {
            return;
        };
        let compared = self.end_compare();
        self.connected = false;
        self.connect_at = None;
        // The program may have been changed meanwhile.
        self.synth_selected = None;
        self.find_sound = false;
        self.search = None;
        let names = (
            self.ports.inputs.get(input).cloned().unwrap_or_default(),
            self.ports.outputs.get(output).cloned().unwrap_or_default(),
        );
        self.run("Connecting", false, move |b| {
            if compared {
                b.finish_sending();
            }
            let result = b.connect(input, output);
            Ok(Box::new(move |app: &mut App| match result {
                Ok(version) => {
                    let unsaved = app.controls.unsaved();
                    app.controls.forget();
                    app.keep_lost(true);
                    // Unless it was switched off, the sound is still on it.
                    app.may_be_there = unsaved;
                    app.brought_back = None;
                    app.os_version = version;
                    app.connected = true;
                    // Where the sound being edited is stored, for the patch lists.
                    app.find_sound = true;
                    app.picked = None;
                    app.auditioned = None;
                    app.auto_connect = true;
                    app.connected_ports = Some(names);
                    // Otherwise the display in the menu bar says it.
                    if quiet {
                        app.info("The Prophet 12 is back; connected again.");
                    }
                }
                Err(e) => {
                    app.error(e);
                    // Just switched on, it may not answer yet.
                    if quiet && app.retries_left > 0 {
                        app.retries_left -= 1;
                        app.connect_at = Some(Instant::now() + RETRY_AFTER);
                    }
                }
            }))
        });
    }

    /// Listens to the chosen keyboard while it is plugged in.
    fn sync_keyboard(&mut self) {
        self.backend.pass_clock(self.settings.keyboard_clock);
        let chosen = self.settings.keyboard_input.as_deref();
        let wanted = chosen.and_then(|name| {
            let mut inputs = self.ports.inputs.iter();
            inputs.find(|port| keyboard::port_stem(port) == name)
        });
        if wanted == self.listening.as_ref() {
            return;
        }
        self.listening = wanted.cloned();
        self.keyboard_error = self.backend.listen_to(self.listening.as_deref()).err();
    }

    /// The MIDI inputs there are.
    pub fn input_names(&self) -> impl Iterator<Item = &String> {
        self.ports.inputs.iter()
    }

    /// Whether key presses are the page's: no dialog or menu is open.
    pub fn takes_keys(&self) -> bool {
        self.dialog.is_none() && self.context_menu.is_none()
    }

    pub fn disconnect(&mut self) {
        if self.end_compare() {
            self.backend.finish_sending();
        }
        self.backend.disconnect();
        self.search = None;
        self.connected = false;
        self.connected_ports = None;
        self.auto_connect = false;
        self.info("Disconnected.");
    }

    /// Every two seconds: notices when the connected synth is unplugged or switched off,
    /// and connects again when a Prophet 12 appears (unless the user chose Disconnect).
    fn watch_ports(&mut self) {
        if self.busy.is_some() || self.must_accept {
            return;
        }
        let Ok(next) = Backend::list_ports() else {
            return;
        };
        let names = Self::port_names(&next);
        if names == self.seen_ports {
            return;
        }
        self.seen_ports = names;
        if self.connected
            && let Some((input, output)) = self.connected_ports.clone()
        {
            if next.inputs.contains(&input) && next.outputs.contains(&output) {
                self.apply_ports(next);
                return;
            }
            self.backend.disconnect();
            self.connected = false;
            self.connected_ports = None;
            self.apply_ports(next);
            // A failed write's message says where the backup is: leave it up.
            if !self
                .status
                .as_ref()
                .is_some_and(|s| s.error && s.undo.is_some())
            {
                self.error(
                    "The Prophet 12 is no longer there (unplugged or switched off). It connects again when it comes back.",
                );
            }
            return;
        }
        self.apply_ports(next);
        let is_p12 =
            |n: Option<&String>| n.is_some_and(|n| n.to_lowercase().contains("prophet 12"));
        if !self.connected
            && self.auto_connect
            && is_p12(self.input.and_then(|i| self.ports.inputs.get(i)))
            && is_p12(self.output.and_then(|i| self.ports.outputs.get(i)))
        {
            self.retries_left = RETRIES;
            self.connect_at = Some(Instant::now() + Duration::from_millis(1500));
        } else {
            self.connect_at = None;
        }
    }

    /// "Prophet 12 Keyboard" or "Prophet 12 Module", from the port name where it says so.
    pub fn model(&self) -> &'static str {
        let name = self
            .connected_ports
            .as_ref()
            .map(|(input, _)| input.to_lowercase())
            .unwrap_or_default();
        if name.contains("module") {
            "Prophet 12 Module"
        } else if name.contains("keyboard") {
            "Prophet 12 Keyboard"
        } else {
            "Prophet 12"
        }
    }

    /// Finds the synth and connects, once the disclaimer is accepted.
    pub fn start(&mut self) {
        self.refresh_ports();
        if self.input.is_some() && self.output.is_some() {
            self.connect(false);
        }
    }

    pub fn accept_disclaimer(&mut self) {
        self.update_settings(|s| s.disclaimer_accepted = settings::DISCLAIMER_VERSION);
        self.must_accept = false;
        self.start();
    }

    // ───────────────────────────── Tags ─────────────────────────────

    pub fn tags_of(&self, p: &Patch) -> Vec<String> {
        self.tags
            .get(&p.fingerprint)
            .map(|e| e.tags.clone())
            .unwrap_or_default()
    }

    pub fn is_favourite(&self, p: &Patch) -> bool {
        self.tags.get(&p.fingerprint).is_some_and(|e| e.favourite)
    }

    /// Every tag in use, sorted.
    pub fn known_tags(&self) -> Vec<String> {
        let mut all: Vec<String> = Vec::new();
        for tag in self.tags.values().flat_map(|e| &e.tags) {
            if !all.contains(tag) {
                all.push(tag.clone());
            }
        }
        all.sort_by_key(|t| t.to_lowercase());
        all
    }

    pub fn update_tags(&mut self, changes: Vec<Change>) -> bool {
        match tags::update(&mut self.tags, changes) {
            Ok(()) => true,
            Err(e) => {
                self.error(e);
                false
            }
        }
    }

    /// Marks the patches as favourites, or unmarks them if they all are already.
    pub fn toggle_favourite(&mut self, patches: &[Patch]) {
        if patches.is_empty() {
            return;
        }
        let favourite = !patches.iter().all(|p| self.is_favourite(p));
        let changes = patches
            .iter()
            .map(|p| Change {
                fingerprint: p.fingerprint.clone(),
                name: p.name.clone(),
                favourite: Some(favourite),
                ..Default::default()
            })
            .collect();
        self.update_tags(changes);
    }

    pub fn save_tags(&mut self, patches: &[Patch], add: Vec<String>, remove: Vec<String>) {
        if add.is_empty() && remove.is_empty() {
            return;
        }
        let changes = patches
            .iter()
            .map(|p| Change {
                fingerprint: p.fingerprint.clone(),
                name: p.name.clone(),
                add: add.clone(),
                remove: remove.clone(),
                favourite: None,
            })
            .collect();
        if self.update_tags(changes) {
            self.info(if patches.len() == 1 {
                format!("Saved the tags for “{}”.", patches[0].name)
            } else {
                format!("Saved the tags for {} patches.", patches.len())
            });
        }
    }

    /// Clicking a tag on a row shows the pane's patches with that tag.
    pub fn show_tag(&mut self, pane: Pane, tag: &str) {
        match pane {
            Pane::Synth => self.synth_search = format!("#{tag}"),
            Pane::File => self.file_search = format!("#{tag}"),
        }
        self.active_pane = pane;
    }

    /// The tag change that gives `after` the tags and favourite mark of `before`,
    /// when the same slot now holds a different sound; None if there's nothing to carry.
    fn carry_tags(&self, before: Option<&Patch>, after: &Patch) -> Option<Change> {
        let before = before?;
        if before.fingerprint == after.fingerprint {
            return None;
        }
        let entry = self.tags.get(&before.fingerprint)?;
        if entry.tags.is_empty() && !entry.favourite {
            return None;
        }
        Some(Change {
            fingerprint: after.fingerprint.clone(),
            name: after.name.clone(),
            add: entry.tags.clone(),
            remove: Vec::new(),
            favourite: entry.favourite.then_some(true),
        })
    }

    // ───────────────────────────── Compare and search ─────────────────────────────

    /// A file patch's label: its slot, or "edit n" for an edit buffer dump.
    pub fn file_label(p: &Patch, index: usize) -> String {
        p.location
            .clone()
            .unwrap_or_else(|| format!("edit {}", index + 1))
    }

    /// Lookups by sound and slot, for Compare and duplicates.
    pub fn lookups(&self) -> Lookups {
        let mut synth_by_fp: HashMap<String, Vec<String>> = HashMap::new();
        for (location, p) in &self.synth_patches {
            synth_by_fp
                .entry(p.fingerprint.clone())
                .or_default()
                .push(location.clone());
        }
        for list in synth_by_fp.values_mut() {
            list.sort();
        }
        let mut file_by_fp: HashMap<String, Vec<(u32, String)>> = HashMap::new();
        let mut file_by_slot: HashMap<String, Patch> = HashMap::new();
        for (i, p) in self.file_patches.iter().enumerate() {
            file_by_fp
                .entry(p.fingerprint.clone())
                .or_default()
                .push((p.id, Self::file_label(p, i)));
            if let Some(location) = &p.location {
                file_by_slot
                    .entry(location.clone())
                    .or_insert_with(|| p.clone());
            }
        }
        Lookups {
            synth_by_fp,
            file_by_fp,
            file_by_slot,
            all_banks_read: self.synth_patches.len() == ALL_BANKS.len() * PROGRAMS_PER_BANK,
        }
    }

    /// How a synth slot compares with the File pane's list.
    fn synth_compare(&self, l: &Lookups, location: &str) -> Option<(String, CompareKind)> {
        let p = self.synth_patches.get(location)?;
        if self.file_patches.is_empty() {
            return None;
        }
        let in_file: Vec<String> = l
            .file_by_fp
            .get(&p.fingerprint)
            .map(|v| v.iter().map(|(_, label)| label.clone()).collect())
            .unwrap_or_default();
        Some(match l.file_by_slot.get(location) {
            Some(there) if there.fingerprint == p.fingerprint => {
                if there.name == p.name {
                    ("same".into(), CompareKind::Same)
                } else {
                    (
                        format!("same sound, named “{}” in the file", there.name),
                        CompareKind::Renamed,
                    )
                }
            }
            Some(_) if in_file.is_empty() => ("differs from the file".into(), CompareKind::Differs),
            Some(_) => (
                format!("differs; in the file at {}", plan::places(&in_file)),
                CompareKind::Differs,
            ),
            None if in_file.is_empty() => ("not in the file".into(), CompareKind::Missing),
            None => (
                format!("in the file at {}", plan::places(&in_file)),
                CompareKind::Elsewhere,
            ),
        })
    }

    /// How a patch in the File pane compares with what has been read from the synth.
    pub fn file_compare(&self, l: &Lookups, p: &Patch) -> (String, CompareKind) {
        let slot = p.location.as_deref();
        let at = slot.and_then(|s| self.synth_patches.get(s));
        let elsewhere: Vec<String> = l
            .synth_by_fp
            .get(&p.fingerprint)
            .map(|v| {
                v.iter()
                    .filter(|l| Some(l.as_str()) != slot)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        match at {
            Some(at) if at.fingerprint == p.fingerprint => {
                if at.name == p.name {
                    ("same".into(), CompareKind::Same)
                } else {
                    (
                        format!("same sound, named “{}” on the synth", at.name),
                        CompareKind::Renamed,
                    )
                }
            }
            Some(_) if elsewhere.is_empty() => {
                ("differs from the synth".into(), CompareKind::Differs)
            }
            Some(_) => (
                format!("differs; on the synth at {}", plan::places(&elsewhere)),
                CompareKind::Differs,
            ),
            None if !elsewhere.is_empty() => (
                format!("on the synth at {}", plan::places(&elsewhere)),
                CompareKind::Elsewhere,
            ),
            None if slot.is_some() && !self.synth_patches.is_empty() => {
                ("slot not read".into(), CompareKind::Unknown)
            }
            None if l.all_banks_read => ("not on the synth".into(), CompareKind::Missing),
            None => ("not in the banks read".into(), CompareKind::Missing),
        }
    }

    /// The is:dup, is:same, is:differs and is:missing search words.
    fn passes_filters(
        filters: &[SearchFilter],
        duplicates: &[String],
        compare: Option<CompareKind>,
    ) -> bool {
        filters.iter().all(|f| match f {
            SearchFilter::Dup => !duplicates.is_empty(),
            SearchFilter::Same => matches!(compare, Some(CompareKind::Same | CompareKind::Renamed)),
            SearchFilter::Differs => compare == Some(CompareKind::Differs),
            SearchFilter::Missing => compare == Some(CompareKind::Missing),
        })
    }

    /// True if a patch passes a pane's search: name words, #tags and the ★ filter.
    fn passes(&self, p: &Patch, location: &str, q: &Query, fav_only: bool) -> bool {
        q.matches_text(&p.name, location)
            && q.matches_tags(&self.tags_of(p))
            && (!fav_only || self.is_favourite(p))
    }

    pub fn synth_query(&self) -> Query {
        Query::parse(&self.synth_search)
    }

    pub fn file_query(&self) -> Query {
        Query::parse(&self.file_search)
    }

    pub fn synth_searching(&self) -> bool {
        !self.synth_query().is_empty() || self.synth_fav_only
    }

    pub fn file_filtering(&self) -> bool {
        !self.file_query().is_empty() || self.file_fav_only
    }

    fn synth_duplicates(l: &Lookups, location: &str, p: &Patch) -> Vec<String> {
        l.synth_by_fp
            .get(&p.fingerprint)
            .map(|v| v.iter().filter(|x| *x != location).cloned().collect())
            .unwrap_or_default()
    }

    fn synth_row(&self, l: &Lookups, location: &str) -> Row {
        let patch = self.synth_patches.get(location);
        Row {
            key: location.to_string(),
            location: location.to_string(),
            name: patch.map(|p| p.name.clone()).unwrap_or_default(),
            layer_b: patch.map(|p| p.layer_b.clone()).unwrap_or_default(),
            id: patch.map(|p| p.id),
            tags: patch.map(|p| self.tags_of(p)).unwrap_or_default(),
            favourite: patch.is_some_and(|p| self.is_favourite(p)),
            compare: if self.comparing {
                self.synth_compare(l, location)
            } else {
                None
            },
            duplicates: patch
                .map(|p| Self::synth_duplicates(l, location, p))
                .unwrap_or_default(),
        }
    }

    pub fn synth_matches(&self, l: &Lookups, q: &Query, location: &str) -> bool {
        self.synth_patches.get(location).is_some_and(|p| {
            self.passes(p, location, q, self.synth_fav_only)
                && Self::passes_filters(
                    &q.filters,
                    &Self::synth_duplicates(l, location, p),
                    self.synth_compare(l, location).map(|c| c.1),
                )
        })
    }

    /// The open bank, or while searching, the matching patches from every bank that has been read.
    pub fn synth_rows(&self, l: &Lookups) -> Vec<Row> {
        let q = self.synth_query();
        if self.synth_searching() {
            ALL_BANKS
                .iter()
                .flat_map(|b| plan::bank_slots(b))
                .filter(|s| self.synth_matches(l, &q, s))
                .map(|s| self.synth_row(l, &s))
                .collect()
        } else {
            plan::bank_slots(self.bank)
                .iter()
                .map(|s| self.synth_row(l, s))
                .collect()
        }
    }

    pub fn file_rows(&self, l: &Lookups) -> Vec<Row> {
        let q = self.file_query();
        self.file_patches
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let location = Self::file_label(p, i);
                let duplicates: Vec<String> = l
                    .file_by_fp
                    .get(&p.fingerprint)
                    .map(|v| {
                        v.iter()
                            .filter(|(id, _)| *id != p.id)
                            .map(|(_, l)| l.clone())
                            .collect()
                    })
                    .unwrap_or_default();
                let compare = self.file_compare(l, p);
                if !self.passes(p, &location, &q, self.file_fav_only)
                    || !Self::passes_filters(&q.filters, &duplicates, Some(compare.1))
                {
                    return None;
                }
                Some(Row {
                    key: p.id.to_string(),
                    location,
                    name: p.name.clone(),
                    layer_b: p.layer_b.clone(),
                    id: Some(p.id),
                    tags: self.tags_of(p),
                    favourite: self.is_favourite(p),
                    compare: self.comparing.then_some(compare),
                    duplicates,
                })
            })
            .collect()
    }

    /// The selected synth patches that are visible, so a search never leaves
    /// hidden patches to be acted on.
    pub fn selected_synth(&self, rows: &[Row]) -> Vec<Patch> {
        self.synth_table
            .selected
            .iter()
            .filter(|k| rows.iter().any(|r| r.key == **k))
            .filter_map(|k| self.synth_patches.get(k).cloned())
            .collect()
    }

    /// The selected file patches that are visible, in the order shown, so writing
    /// and saving follow a sorted list.
    pub fn selected_file(&self, rows: &[Row]) -> Vec<Patch> {
        self.file_table
            .order(rows)
            .into_iter()
            .map(|i| &rows[i])
            .filter(|r| self.file_table.selected.contains(&r.key))
            .filter_map(|r| {
                self.file_patches
                    .iter()
                    .find(|p| Some(p.id) == r.id)
                    .cloned()
            })
            .collect()
    }

    /// The selection of a pane, as shown now.
    pub fn selected_in(&self, pane: Pane) -> Vec<Patch> {
        let l = self.lookups();
        match pane {
            Pane::Synth => self.selected_synth(&self.synth_rows(&l)),
            Pane::File => self.selected_file(&self.file_rows(&l)),
        }
    }

    /// "40 same · 3 differ · 11 not on the synth", for the File pane when comparing.
    pub fn compare_summary(&self, l: &Lookups) -> String {
        let kinds: Vec<CompareKind> = self
            .file_patches
            .iter()
            .map(|p| self.file_compare(l, p).1)
            .collect();
        let n = |k: CompareKind| kinds.iter().filter(|x| **x == k).count();
        let missing = if l.all_banks_read {
            "not on the synth"
        } else {
            "not in the banks read"
        };
        [
            (n(CompareKind::Same) + n(CompareKind::Renamed), "same"),
            (n(CompareKind::Differs), "differ"),
            (n(CompareKind::Elsewhere), "elsewhere on the synth"),
            (n(CompareKind::Missing), missing),
            (n(CompareKind::Unknown), "slot not read"),
        ]
        .iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, what)| format!("{count} {what}"))
        .collect::<Vec<_>>()
        .join(" · ")
    }

    pub fn read_count(&self, bank: &str) -> usize {
        plan::bank_slots(bank)
            .iter()
            .filter(|s| self.synth_patches.contains_key(*s))
            .count()
    }

    pub fn match_count(&self, l: &Lookups, q: &Query, bank: &str) -> usize {
        plan::bank_slots(bank)
            .iter()
            .filter(|s| self.synth_matches(l, q, s))
            .count()
    }

    pub fn file_name(&self) -> Option<String> {
        self.file_path
            .as_deref()
            .map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p).to_string())
    }

    /// Opens a bank tab, clearing the search.
    pub fn open_bank(&mut self, bank: &'static str) {
        self.bank = bank;
        self.synth_search.clear();
        self.synth_fav_only = false;
        self.synth_table.clear_selection();
    }

    /// The program last selected on the synth, if it has said.
    pub fn synth_selected(&self) -> Option<Location> {
        self.synth_selected
    }

    /// Shows the program selected on the synth: opens its bank and selects its
    /// slot. Nothing is sent to the synth, so edits being made there are kept.
    fn follow_synth(&mut self, location: Location) {
        self.synth_selected = Some(location);
        self.slot_guessed = false;
        self.picked = None;
        self.find_sound = false;
        // Its message would stay as if it were still looking.
        if self.search.take().is_some_and(|search| search.asked > 1) {
            self.info("Stopped looking: another program was selected.");
        }
        // Selecting a program replaced whatever was loaded from the app.
        self.auditioned = None;
        self.brought_back = None;
        let slot = location.to_string();
        if self.settings.last_program.as_ref() != Some(&slot) {
            self.update_settings(|s| s.last_program = Some(slot));
        }
        self.show_in_list(location);
    }

    fn last_program(&self) -> Option<Location> {
        self.settings.last_program.as_ref()?.parse().ok()
    }

    /// Takes a slot just read into the search for the sound being edited. The
    /// patch lists are left as they are.
    fn search_on(&mut self, location: Location, program: Option<&Program>) {
        let Some(search) = &mut self.search else {
            return;
        };
        let Some(program) = program else {
            if !search.miss(location) {
                self.search = None;
                self.error("Stopped looking for the sound being edited: the synth didn't answer.");
            }
            return;
        };
        let asked = search.asked;
        if let Some(found) = search.take(location, program) {
            self.search = None;
            match found {
                Some(location) => self.found_sound(location, asked > 1),
                None => self.info("The sound being edited isn't stored in any slot."),
            }
        }
    }

    /// The sound being edited was found in a slot.
    fn found_sound(&mut self, location: Location, say: bool) {
        self.synth_selected = Some(location);
        self.slot_guessed = true;
        let slot = location.to_string();
        if say {
            self.info(format!("Found the sound being edited in {slot}."));
        }
        if self.settings.last_program.as_ref() != Some(&slot) {
            self.update_settings(|s| s.last_program = Some(slot));
        }
        // Not out from under patches picked in the list.
        if self.synth_table.selected.len() <= 1 {
            self.show_in_list(location);
        }
    }

    /// Reads the sound and the Global settings again.
    pub fn read_again(&mut self) {
        self.controls.read_again();
        if !self.connected || self.auditioned.is_some() || self.brought_back.is_some() {
            return;
        }
        // A slot the synth named stands; one not certain is looked for again.
        if self.synth_selected.is_none() || self.slot_guessed {
            self.find_sound = true;
        }
    }

    /// Opens the bank of `location` in the Prophet 12 pane and selects it.
    pub fn show_in_list(&mut self, location: Location) {
        self.bank = ALL_BANKS[usize::from(location.bank())];
        let rows = self.synth_rows(&self.lookups());
        self.synth_table.go_to(&rows, &location.to_string());
    }

    /// The program the Controls page's arrow `by` (-1 or 1) goes to.
    pub fn step_target(&self, by: isize) -> Location {
        match self.synth_selected.or_else(|| self.last_program()) {
            Some(from) => plan::step_program(from, by),
            // Never told where the synth is: start at the first program.
            None => Location::new(0, 0).expect("U1:01 exists"),
        }
    }

    /// Selects the previous (-1) or next (1) program on the synth.
    pub fn step_program(&mut self, by: isize) {
        self.select_on_synth(self.step_target(by));
    }

    /// Selects a program on the synth, after asking if that would lose changes.
    pub fn select_on_synth(&mut self, target: Location) {
        if self.select_blocked().is_none() && self.busy.is_none() {
            self.replace_sound(Replace::Step(target));
        }
    }

    /// Selects a slot picked in the Prophet 12 pane on the synth, if that is
    /// asked for in Preferences, once the sound there has been checked.
    pub fn pick(&mut self, slot: &str) {
        if !self.settings.follow_list || self.select_blocked().is_some() || self.busy.is_some() {
            return;
        }
        let Ok(slot) = slot.parse() else { return };
        // Selecting it again would only undo the changes made to it.
        if self.sound_slot() == Some(slot) {
            self.picked = None;
            return;
        }
        let checking = self.picked.as_ref().is_some_and(|p| !p.checked);
        self.picked = Some(Picked {
            slot,
            at: Instant::now(),
            checked: false,
        });
        if !checking {
            self.backend.check_sound();
        }
    }

    /// Goes to the slot picked once the sound it replaces has been read, to ask
    /// about changes that the synth didn't report too. What can't be asked about
    /// is copied by the backend, as whenever a sound is replaced.
    fn go_to_picked(&mut self, ctx: &egui::Context) {
        if let Some(outcome) = self.backend.take_checked() {
            if let Some(sound) = &outcome
                && self.controls.polled(sound)
            {
                self.keep_lost(true);
                self.brought_back = None;
            }
            match (&mut self.picked, outcome) {
                (Some(picked), Some(_)) => picked.checked = true,
                _ => self.picked = None,
            }
        }
        let Some(picked) = self.picked.as_ref().filter(|p| p.checked) else {
            return;
        };
        if self.controls.unsaved() && picked.at.elapsed() < DOUBLE_CLICK {
            ctx.request_repaint_after(DOUBLE_CLICK);
            return;
        }
        let slot = picked.slot;
        self.picked = None;
        if self.busy.is_some() || self.dialog.is_some() || self.drag.is_some() {
            return;
        }
        self.select_on_synth(slot);
    }

    /// Why the app can't select programs on the synth, if so.
    pub fn select_blocked(&self) -> Option<&'static str> {
        if !self.connected {
            Some("Connect to the Prophet 12 to change programs")
        } else if !self.backend.midi_setup().takes_program_change {
            Some("Set MIDI Program Change to On in the synth's Global settings")
        } else {
            None
        }
    }

    /// Opens the previous (-1) or next (+1) bank tab.
    pub fn switch_bank(&mut self, direction: isize) {
        let index = ALL_BANKS.iter().position(|b| *b == self.bank).unwrap_or(0) as isize;
        let next = (index + direction).rem_euclid(ALL_BANKS.len() as isize) as usize;
        self.open_bank(ALL_BANKS[next]);
        self.active_pane = Pane::Synth;
    }

    // ───────────────────────────── Reading ─────────────────────────────

    /// Takes in programs read from the synth. Returns the slots that differ from
    /// what was read before, and the slots whose tags were kept: a slot that held
    /// a tagged or favourite sound and now holds a different one was changed on
    /// the synth (changes made in the app update synth_patches directly), so the
    /// new sound gets the old one's tags and favourite mark.
    fn take_read(&mut self, patches: Vec<Patch>) -> (Vec<String>, Vec<String>) {
        let mut changed = Vec::new();
        let mut kept = Vec::new();
        let mut carry = Vec::new();
        for p in patches {
            let location = p.slot().to_string();
            let before = self.synth_patches.get(&location);
            if before.is_some_and(|b| b.fingerprint != p.fingerprint || b.name != p.name) {
                changed.push(location.clone());
            }
            if let Some(change) = self.carry_tags(before, &p) {
                carry.push(change);
                kept.push(location.clone());
            }
            self.synth_patches.insert(location, p);
        }
        if !carry.is_empty() {
            self.update_tags(carry);
        }
        (changed, kept)
    }

    /// Status text for slots whose tags were kept after a change on the synth.
    fn kept_note(kept: &[String]) -> String {
        if kept.is_empty() {
            return String::new();
        }
        let whose = if kept.len() == 1 { "its" } else { "their" };
        format!(
            " {} changed on the synth; {whose} tags and favourite mark were kept.",
            plan::slot_list(kept)
        )
    }

    pub fn read_bank(&mut self) {
        let bank = self.bank;
        self.run(&format!("Reading {bank}"), true, move |b| {
            let (patches, complete) = b.read_programs(bank)?;
            Ok(Box::new(move |app: &mut App| {
                let (_, kept) = app.take_read(patches);
                let head = if complete {
                    format!("Read bank {bank}.")
                } else {
                    "Reading cancelled.".into()
                };
                app.info(head + &Self::kept_note(&kept));
            }))
        });
    }

    pub fn read_all_user(&mut self) {
        self.run("Reading all User banks", true, |b| {
            let (patches, complete) = b.read_programs("user")?;
            Ok(Box::new(move |app: &mut App| {
                let (_, kept) = app.take_read(patches);
                let head = if complete {
                    "Read all 4 User banks (396 programs)."
                } else {
                    "Reading cancelled."
                };
                app.info(format!("{head}{}", Self::kept_note(&kept)));
            }))
        });
    }

    /// Reads one slot, so that a dialog can show what it holds.
    pub fn read_slot(&mut self, slot: String) {
        self.run("Reading", false, move |b| {
            let (patches, _) = b.read_programs(&slot)?;
            Ok(Box::new(move |app: &mut App| {
                app.take_read(patches);
            }))
        });
    }

    /// Reads the selected slots again, e.g. after saving an edit on the synth.
    pub fn re_read(&mut self, patches: &[Patch]) {
        let locations: Vec<String> = patches.iter().map(|p| p.slot().to_string()).collect();
        if !self.connected || locations.is_empty() {
            return;
        }
        self.run("Re-reading", true, move |b| {
            let (patches, complete) = b.read_programs(&locations.join(","))?;
            Ok(Box::new(move |app: &mut App| {
                let (changed, kept) = app.take_read(patches);
                if !complete {
                    return app.info("Reading cancelled.");
                }
                let head = if locations.len() == 1 {
                    format!("Re-read {}", locations[0])
                } else {
                    format!("Re-read {} slots", locations.len())
                };
                if changed.is_empty() {
                    return app.info(format!("{head}: no changes."));
                }
                let whose = if changed.len() == 1 { "its" } else { "their" };
                let tags = if kept.is_empty() {
                    String::new()
                } else if kept.len() == changed.len() {
                    format!("; {whose} tags and favourite mark were kept")
                } else {
                    format!("; the tags of {} were kept", plan::slot_list(&kept))
                };
                let what = if changed.len() == 1 && locations.len() == 1 {
                    "it".to_string()
                } else {
                    plan::slot_list(&changed)
                };
                app.info(format!("{head}: {what} had changed on the synth{tags}."));
            }))
        });
    }

    // ───────────────────────────── Files ─────────────────────────────

    fn save_dialog(&self, name: &str, filter: (&str, &str)) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_directory(&self.backup_dir)
            .set_file_name(name)
            .add_filter(filter.0, &[filter.1])
            .save_file()
    }

    fn open_syx_dialog(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_directory(&self.backup_dir)
            .add_filter("SysEx", &["syx"])
            .pick_file()
    }

    pub fn back_up_all(&mut self) {
        if !self.connected {
            return self.error("Connect to the Prophet 12 before backing up.");
        }
        let Some(path) =
            self.save_dialog(&format!("p12-backup-{}.syx", timestamp()), ("SysEx", "syx"))
        else {
            return;
        };
        self.run("Backing up all User banks", true, move |b| {
            let (patches, complete) = b.read_programs("user")?;
            if complete {
                let ids: Vec<u32> = patches.iter().map(|p| p.id).collect();
                b.save_syx(&ids, &path)?;
            }
            Ok(Box::new(move |app: &mut App| {
                app.take_read(patches);
                if complete {
                    app.info(format!("Saved all 396 User programs to {}", path.display()));
                } else {
                    app.info("Backup cancelled; nothing was saved.");
                }
            }))
        });
    }

    /// Saves the chosen banks, or the File pane's list, as a PDF or CSV bank sheet.
    pub fn export_sheet(&mut self, choice: SheetChoice) {
        let now = chrono::Local::now().format("%-d %b %Y, %H:%M").to_string();
        let row = |slot: String, p: &Patch| SheetRow {
            slot,
            name: p.name.clone(),
            layer_b: p.layer_b.clone(),
            favourite: self.is_favourite(p),
            tags: self.tags_of(p),
        };
        let (sheet, suggested) = if choice.from_synth {
            let synth = if self.connected {
                format!("{}, OS {}", self.model(), self.os_version)
            } else {
                "Prophet 12".into()
            };
            let sections = choice
                .banks
                .iter()
                .map(|b| SheetSection {
                    bank: b.clone(),
                    rows: plan::bank_slots(b)
                        .into_iter()
                        .filter_map(|s| self.synth_patches.get(&s).map(|p| row(s.clone(), p)))
                        .collect(),
                })
                .collect();
            let which = if choice.banks.len() == ALL_BANKS.len() {
                "all".to_string()
            } else {
                choice.banks.join("-")
            };
            (
                Sheet {
                    title: "Prophet 12".into(),
                    note: format!("{synth} · {} · {now}", choice.banks.join(", ")),
                    sections,
                },
                format!("p12-bank-sheet-{which}-{}", &timestamp()[..8]),
            )
        } else {
            let name = self.file_name().unwrap_or_else(|| "New list".into());
            let unsaved = if self.file_dirty {
                ", with changes not saved yet"
            } else {
                ""
            };
            (
                Sheet {
                    title: name.clone(),
                    note: format!(
                        "{}{unsaved} · {now}",
                        plan::count(self.file_patches.len(), "patch", "patches")
                    ),
                    sections: vec![SheetSection {
                        bank: String::new(),
                        rows: self
                            .file_patches
                            .iter()
                            .enumerate()
                            .map(|(i, p)| row(Self::file_label(p, i), p))
                            .collect(),
                    }],
                },
                name.trim_end_matches(".syx")
                    .trim_end_matches(".SYX")
                    .to_string(),
            )
        };
        let (ext, filter) = if choice.pdf {
            ("pdf", "PDF")
        } else {
            ("csv", "CSV")
        };
        let Some(mut path) = self.save_dialog(&format!("{suggested}.{ext}"), (filter, ext)) else {
            return;
        };
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(ext))
        {
            path.as_mut_os_string().push(format!(".{ext}"));
        }
        self.run("Exporting", false, move |_| {
            crate::sheet::export_sheet(&sheet, &path)?;
            Ok(Box::new(move |app: &mut App| {
                app.info(format!("Saved the bank sheet to {}", path.display()))
            }))
        });
    }

    pub fn save_selected(&mut self, patches: &[Patch]) {
        let Some(path) = self.save_dialog(&format!("p12-{}.syx", timestamp()), ("SysEx", "syx"))
        else {
            return;
        };
        let ids: Vec<u32> = patches.iter().map(|p| p.id).collect();
        self.run("Saving", false, move |b| {
            b.save_syx(&ids, &path)?;
            Ok(Box::new(move |app: &mut App| {
                app.info(format!(
                    "Saved {} to {}",
                    plan::count(ids.len(), "patch", "patches"),
                    path.display()
                ))
            }))
        });
    }

    pub fn save_separately(&mut self, patches: &[Patch]) {
        let Some(dir) = rfd::FileDialog::new()
            .set_directory(&self.backup_dir)
            .set_title("Choose a folder")
            .pick_folder()
        else {
            return;
        };
        let ids: Vec<u32> = patches.iter().map(|p| p.id).collect();
        self.run("Saving", false, move |b| {
            b.save_syx_split(&ids, &dir)?;
            Ok(Box::new(move |app: &mut App| {
                app.info(format!(
                    "Saved {} to {}",
                    plan::count(ids.len(), ".syx file", ".syx files"),
                    dir.display()
                ))
            }))
        });
    }

    /// Does `then` at once, or after asking, when the File pane's list has unsaved changes.
    pub fn unless_unsaved(&mut self, then: Pending) {
        if self.file_dirty {
            self.dialog = Some(Dialog::confirm_discard(then));
        } else {
            self.carry_out(then);
        }
    }

    /// Does what waited for unsaved changes to be discarded.
    pub fn carry_out(&mut self, then: Pending) {
        match then {
            Pending::NewList => self.new_list(),
            Pending::Open => {
                if let Some(path) = self.open_syx_dialog() {
                    self.open_path(path.display().to_string(), false);
                }
            }
            Pending::OpenRecent(path) => self.open_path(path, true),
            Pending::OpenPath(path) => self.open_path(path, false),
            Pending::Quit => {
                self.may_close = true;
                self.backend
                    .ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn new_list(&mut self) {
        self.backend.close_file();
        self.file_patches.clear();
        self.file_path = None;
        self.file_table.clear_selection();
        self.file_dirty = false;
        self.page = Page::Patches;
        self.info(
            "New, empty list. Drag patches here from the Prophet 12 pane, or add a .syx file.",
        );
    }

    /// Adds a .syx file's patches to the end of the list.
    pub fn add_file(&mut self) {
        let Some(path) = self.open_syx_dialog() else {
            return;
        };
        self.run("Adding", false, move |b| {
            let result = b.add_syx(&path)?;
            Ok(Box::new(move |app: &mut App| {
                let count = plan::count(result.patches.len(), "patch", "patches");
                app.file_patches.extend(result.patches);
                app.file_dirty = true;
                app.page = Page::Patches;
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                app.info(format!(
                    "Added {count} from {name} to the list. Not saved yet."
                ));
            }))
        });
    }

    pub fn save_list(&mut self) {
        if self.file_patches.is_empty() {
            return self.info("The list is empty; there is nothing to save.");
        }
        match self.file_path.clone() {
            Some(path) if !plan::is_restore_point(&path) => self.save_list_to(PathBuf::from(path)),
            _ => self.save_list_as(),
        }
    }

    pub fn save_list_as(&mut self) {
        if self.file_patches.is_empty() {
            return self.info("The list is empty; there is nothing to save.");
        }
        let suggested = match &self.file_path {
            Some(path) if !plan::is_restore_point(path) => path.clone(),
            _ => format!("{}/p12-list-{}.syx", self.backup_dir, timestamp()),
        };
        let suggested = Path::new(&suggested);
        let mut dialog = rfd::FileDialog::new().add_filter("SysEx", &["syx"]);
        if let Some(dir) = suggested.parent() {
            dialog = dialog.set_directory(dir);
        }
        if let Some(name) = suggested.file_name() {
            dialog = dialog.set_file_name(name.to_string_lossy());
        }
        if let Some(path) = dialog.save_file() {
            self.save_list_to(path);
        }
    }

    fn save_list_to(&mut self, path: PathBuf) {
        let ids: Vec<u32> = self.file_patches.iter().map(|p| p.id).collect();
        self.run("Saving", false, move |b| {
            b.save_syx(&ids, &path)?;
            Ok(Box::new(move |app: &mut App| {
                let path = path.display().to_string();
                app.file_path = Some(path.clone());
                app.file_dirty = false;
                app.info(format!(
                    "Saved {} to {path}",
                    plan::count(ids.len(), "patch", "patches")
                ));
                app.update_settings(|s| settings::remember_file(s, &path));
            }))
        });
    }

    pub fn remove_from_list(&mut self, patches: &[Patch]) {
        if patches.is_empty() {
            return;
        }
        let ids: Vec<u32> = patches.iter().map(|p| p.id).collect();
        self.backend.remove_from_file(&ids);
        self.file_patches.retain(|p| !ids.contains(&p.id));
        self.file_table.clear_selection();
        self.file_dirty = true;
        self.info(format!(
            "Removed {} from the list. The file on disk changes only when you save.",
            plan::count(ids.len(), "patch", "patches")
        ));
    }

    /// Index in the list to insert before: the patch with id `before`, or the end.
    fn insert_index(&self, before: Option<u32>) -> usize {
        before
            .and_then(|b| self.file_patches.iter().position(|p| p.id == b))
            .unwrap_or(self.file_patches.len())
    }

    /// Copies patches (from the synth, or from the list itself) into the list.
    pub fn add_to_list(&mut self, ids: Vec<u32>, before: Option<u32>) {
        self.run("Adding", false, move |b| {
            let added = b.copy_to_file(&ids)?;
            Ok(Box::new(move |app: &mut App| {
                let at = app.insert_index(before);
                let keys = added.iter().map(|p| p.id.to_string()).collect();
                let count = plan::count(added.len(), "patch", "patches");
                app.file_patches.splice(at..at, added);
                app.file_table.select(keys);
                app.file_dirty = true;
                app.info(format!("Added {count} to the list. Not saved yet."));
            }))
        });
    }

    /// Moves patches within the list, keeping their order, before the patch with id `before`.
    pub fn move_in_list(&mut self, ids: &[u32], before: Option<u32>) {
        if before.is_some_and(|b| ids.contains(&b)) {
            return; // dropped onto itself
        }
        let (moving, rest): (Vec<Patch>, Vec<Patch>) = self
            .file_patches
            .drain(..)
            .partition(|p| ids.contains(&p.id));
        let at = before
            .and_then(|b| rest.iter().position(|p| p.id == b))
            .unwrap_or(rest.len());
        let mut list = rest;
        list.splice(at..at, moving);
        self.file_patches = list;
        self.file_dirty = true;
    }

    pub fn start_renumber(&mut self) {
        let selected = self.selected_in(Pane::File);
        let selection_only = selected.len() > 1;
        let patches: Vec<Patch> = if selection_only {
            self.file_patches
                .iter()
                .filter(|p| selected.iter().any(|s| s.id == p.id))
                .cloned()
                .collect()
        } else {
            self.file_patches.clone()
        };
        if !patches.is_empty() {
            self.dialog = Some(Dialog::renumber(patches, selection_only));
        }
    }

    pub fn confirm_renumber(&mut self, changes: Vec<(u32, String)>) {
        let first = changes.first().map(|c| c.1.clone()).unwrap_or_default();
        self.run("Renumbering", false, move |b| {
            let updated = b.set_file_locations(&changes)?;
            Ok(Box::new(move |app: &mut App| {
                for p in &mut app.file_patches {
                    if let Some(u) = updated.iter().find(|u| u.id == p.id) {
                        *p = u.clone();
                    }
                }
                app.file_dirty = true;
                app.info(format!(
                    "Renumbered {}, {first} onwards. Not saved yet.",
                    plan::count(changes.len(), "patch", "patches")
                ));
            }))
        });
    }

    pub fn open_path(&mut self, path: String, from_recent: bool) {
        self.run("Opening", false, move |b| {
            let result = b.open_syx(Path::new(&path));
            Ok(Box::new(move |app: &mut App| match result {
                Ok(opened) => {
                    app.file_path = Some(path.clone());
                    let count = plan::count(opened.patches.len(), "patch", "patches");
                    app.file_patches = opened.patches;
                    app.file_table.clear_selection();
                    app.file_dirty = false;
                    app.page = Page::Patches;
                    let skipped = if opened.skipped > 0 {
                        let messages = plan::count(
                            opened.skipped,
                            "other SysEx message",
                            "other SysEx messages",
                        );
                        format!(" ({messages} skipped)")
                    } else {
                        String::new()
                    };
                    app.info(format!("Opened {count}{skipped}."));
                    if !plan::is_restore_point(&path) {
                        app.update_settings(|s| settings::remember_file(s, &path));
                    }
                }
                Err(e) if from_recent => {
                    // Moved, renamed or deleted since: it's no use in the menu.
                    app.update_settings(|s| s.recent_files.retain(|p| *p != path));
                    app.error(format!("{e} It was taken off File → Open recent."));
                }
                Err(e) => app.error(e),
            }))
        });
    }

    // ───────────────────────────── The synth ─────────────────────────────

    pub fn audition(&mut self, patch: Option<Patch>) {
        if let Some(patch) = patch {
            self.replace_sound(Replace::Audition(patch));
        }
    }

    /// Does what takes over the sound being edited, after asking if that would
    /// lose changes to it.
    fn replace_sound(&mut self, then: Replace) {
        self.end_compare();
        if self.connected && self.busy.is_none() && self.controls.unsaved() {
            // So that it can be saved from the question.
            if self.controls.name.is_none() || self.controls.is_stale() {
                self.backend.read_sound();
            }
            self.dialog = Some(Dialog::ReplaceSound {
                then,
                generation: self.backend.sound_generation(),
            });
            return;
        }
        self.replace_now(then);
    }

    /// `replace_sound` without asking.
    pub fn replace_now(&mut self, then: Replace) {
        match then {
            Replace::Step(target) => {
                if !self.connected || self.busy.is_some() {
                    return;
                }
                self.controls.leave();
                // Asked about already, if there was anything to lose.
                self.keep_lost(false);
                self.follow_synth(target);
                self.backend.select_program(target);
            }
            Replace::Audition(patch) => self.audition_now(patch),
            Replace::Initialize => self.initialize_now(),
        }
    }

    /// Starts a new sound from the synth's Basic Patch, after asking if that
    /// would lose changes. Nothing is stored.
    pub fn initialize_sound(&mut self) {
        self.replace_sound(Replace::Initialize);
    }

    fn initialize_now(&mut self) {
        if !self.connected || self.busy.is_some() {
            return;
        }
        // The first time, the Basic Patch has to be read from the synth.
        if !matches!(Backend::has_init_template(), Ok(true)) {
            self.dialog = Some(Dialog::init(Vec::new()));
            return;
        }
        let unsaved = self.controls.unsaved();
        self.controls.set_aside();
        self.keep_lost(false);
        self.backend.replacing_sound();
        self.run("Initializing", false, move |b| {
            let sent = b.init_sound();
            Ok(Box::new(move |app: &mut App| {
                if let Err(e) = sent {
                    app.not_replaced(unsaved, e);
                    return;
                }
                app.controls.replaced();
                app.auditioned = None;
                app.brought_back = None;
                app.info("Initialized the sound in the edit buffer. Nothing was stored.");
            }))
        });
    }

    fn audition_now(&mut self, patch: Patch) {
        // `run` would drop the job, so the Controls page must not be reset for it.
        if self.busy.is_some() {
            return;
        }
        self.picked = None;
        let settings = self.settings.audition;
        let unsaved = self.controls.unsaved();
        self.controls.replaced();
        self.keep_lost(false);
        self.brought_back = None;
        self.backend.replacing_sound();
        self.run("Auditioning", false, move |b| {
            let sent = b.audition(patch.id, settings);
            Ok(Box::new(move |app: &mut App| {
                if let Err(e) = sent {
                    app.not_replaced(unsaved, e);
                    return;
                }
                let note = if settings.play_note {
                    format!(", playing {}", plan::note_name(settings.note))
                } else {
                    String::new()
                };
                app.info(format!(
                    "Loaded \"{}\" into the edit buffer{note}. Nothing was stored.",
                    patch.name
                ));
                app.auditioned = Some(patch.name);
            }))
        });
    }

    /// Asks where to store the sound being edited on the synth.
    pub fn start_save_sound(&mut self, then: Option<Replace>) {
        if self.compare_in_the_way() {
            return;
        }
        self.end_compare();
        let Some(name) = self.controls.name.clone() else {
            return;
        };
        // Still being read after another program was selected.
        if self.controls.is_stale() {
            return;
        }
        let generation = self.backend.sound_generation();
        self.dialog = Some(Dialog::save_sound(
            name,
            generation,
            self.brought_back.flatten().or(self.synth_selected),
            then,
        ));
    }

    pub fn confirm_save_sound(
        &mut self,
        target: Location,
        name: String,
        was: (String, u64),
        then: Option<Replace>,
    ) {
        if self.compare_in_the_way() {
            return;
        }
        self.run_write("Saving", move |b| {
            let (report, stored) = b.save_sound(target, &name, (&was.0, was.1))?;
            Ok(Box::new(move |app: &mut App| {
                let slot = target.to_string();
                let before = app.synth_patches.get(&slot).cloned();
                app.absorb(&report.written, &report.unread);
                let saved = report.failure.is_none();
                // Over a patch of the name it had, it is that patch edited, which
                // keeps its tags and favourite mark. Another patch's stay with that.
                if saved
                    && let Some(before) = before.filter(|b| b.name == was.0)
                    && let Some(after) = report.written.iter().find(|p| p.slot() == slot)
                    && let Some(change) = app.carry_tags(Some(&before), after)
                {
                    app.update_tags(vec![change]);
                }
                // Unless another program was selected on the synth meanwhile.
                let there = app.backend.sound_generation() == was.1;
                if saved && there {
                    app.controls.name = Some(name.clone());
                    app.controls.mark_saved(&stored);
                    if app.brought_back.is_some() {
                        app.brought_back = Some(Some(target));
                    }
                }
                // The patch to audition may be the one just saved over.
                let (then, note) = match then {
                    Some(Replace::Audition(p)) if app.patch_by_id(p.id).is_none() => {
                        let gone =
                            " It replaced the patch to be auditioned, so that wasn't loaded.";
                        (None, gone)
                    }
                    then => (then, ""),
                };
                app.changed(
                    &format!("Saved \"{name}\" to {target} and verified it.{note}"),
                    report.backup_path,
                    report.failure,
                );
                if let Some(then) = then.filter(|_| saved && there) {
                    app.replace_now(then);
                }
            }))
        });
    }

    pub fn start_write(&mut self, patches: Vec<Patch>, start: Option<String>) {
        if !patches.is_empty() {
            self.dialog = Some(Dialog::write(patches, start));
        }
    }

    pub fn confirm_write(&mut self, writes: Vec<(u32, String)>) {
        self.run_write("Writing", move |b| {
            let report = b.write_programs(&writes)?;
            Ok(Box::new(move |app: &mut App| {
                app.stored(&report);
                app.changed(
                    &format!(
                        "Wrote and verified {}.",
                        plan::count(report.written.len(), "patch", "patches")
                    ),
                    report.backup_path,
                    report.failure,
                );
            }))
        });
    }

    /// A patch from either pane, by id.
    fn patch_by_id(&self, id: u32) -> Option<Patch> {
        self.file_patches
            .iter()
            .chain(self.synth_patches.values())
            .find(|p| p.id == id)
            .cloned()
    }

    /// Whether a synth row may receive a drop.
    pub fn can_drop_on_synth(&self, row: &Row, zone: DropZone) -> bool {
        // While searching, a multi-patch drop could fill slots hidden by the search.
        plan::is_user_slot(&row.location) && (zone == DropZone::LayerB || !self.synth_searching())
    }

    pub fn drop_on_synth(
        &mut self,
        target: &str,
        ids: &[u32],
        zone: DropZone,
        same_table: bool,
        copy: bool,
    ) {
        let patches: Vec<Patch> = ids.iter().filter_map(|&id| self.patch_by_id(id)).collect();
        // Within the Prophet 12 pane a drop rearranges; Ctrl, or a Factory patch, copies.
        if zone == DropZone::Row
            && same_table
            && !copy
            && patches.iter().all(|p| plan::is_user_slot(p.slot()))
        {
            self.start_rearrange(&patches, target);
        } else if zone == DropZone::Row {
            self.start_write(patches, Some(target.to_string()));
        } else if patches.len() != 1 {
            self.error("Drop a single patch onto a Layer B.");
        } else {
            let source = patches.into_iter().next().expect("one patch");
            self.dialog = Some(Dialog::layer_b(source, target.to_string()));
        }
    }

    pub fn drop_on_file(
        &mut self,
        before: Option<u32>,
        ids: Vec<u32>,
        same_table: bool,
        copy: bool,
    ) {
        if same_table && !copy {
            self.move_in_list(&ids, before);
        } else {
            self.add_to_list(ids, before);
        }
    }

    /// Asks whether to swap the dragged slots with those from the drop target, or move them there and shift.
    fn start_rearrange(&mut self, patches: &[Patch], target: &str) {
        let sources: Vec<String> = patches.iter().map(|p| p.slot().to_string()).collect();
        let swap = plan::swap_plan(&sources, target);
        let moves = plan::move_plan(&sources, target);
        if moves.as_ref().is_ok_and(|m| m.is_empty()) {
            return; // dropped back where it was
        }
        match (&swap, &moves) {
            (Err(swap), Err(moves)) => {
                let text = if self.settings.rearrange == Rearrange::Swap {
                    swap
                } else {
                    moves
                };
                self.error(text.clone());
            }
            _ => {
                self.dialog = Some(Dialog::rearrange(
                    sources,
                    target.to_string(),
                    swap,
                    moves,
                    self.settings.rearrange,
                ))
            }
        }
    }

    pub fn confirm_rearrange(&mut self, mode: Rearrange, pairs: Pairs) {
        if mode != self.settings.rearrange {
            self.update_settings(|s| s.rearrange = mode);
        }
        if mode == Rearrange::Swap {
            self.run_write("Swapping", move |b| {
                let report = b.swap_programs(&pairs)?;
                Ok(Box::new(move |app: &mut App| {
                    app.stored(&report);
                    let what = if pairs.len() == 1 {
                        format!("{} and {}", pairs[0].0, pairs[0].1)
                    } else {
                        format!("{} pairs of slots", pairs.len())
                    };
                    app.changed(
                        &format!("Swapped and verified {what}."),
                        report.backup_path,
                        report.failure,
                    );
                }))
            });
        } else {
            self.run_write("Moving", move |b| {
                let report = b.move_programs(&pairs)?;
                Ok(Box::new(move |app: &mut App| {
                    app.stored(&report);
                    app.changed(
                        &format!(
                            "Moved and verified {}.",
                            plan::count(pairs.len(), "slot", "slots")
                        ),
                        report.backup_path,
                        report.failure,
                    );
                }))
            });
        }
    }

    pub fn confirm_layer_copy(&mut self, source: Patch, target: String) {
        self.run_write("Copying into Layer B", move |b| {
            let report = b.copy_to_layer_b(source.id, &target)?;
            Ok(Box::new(move |app: &mut App| {
                let before = app.synth_patches.get(&target).cloned();
                app.stored(&report);
                // The new Layer B changes the program's sound, and so its fingerprint; it's
                // still the same patch, so it keeps its tags and favourite mark.
                if let Some(after) = report.written.iter().find(|p| p.slot() == target)
                    && let Some(change) = app.carry_tags(before.as_ref(), after)
                {
                    app.update_tags(vec![change]);
                }
                app.changed(
                    &format!(
                        "Copied \"{}\" into Layer B of {target} and verified it.",
                        source.name
                    ),
                    report.backup_path,
                    report.failure,
                );
            }))
        });
    }

    /// Why the selected patches in `pane` can't be renamed, or None if they can.
    pub fn rename_blocked(&self, pane: Pane, patches: &[Patch]) -> Option<&'static str> {
        if patches.is_empty() {
            Some("Select one or more patches first.")
        } else if pane == Pane::Synth && !self.connected {
            Some("Connect to the Prophet 12 first.")
        } else if pane == Pane::Synth && patches.iter().any(|p| !plan::is_user_slot(p.slot())) {
            Some("Factory banks are read-only. Copy the patch to a User slot to rename it.")
        } else {
            None
        }
    }

    pub fn start_rename(&mut self, pane: Pane) {
        let patches = self.selected_in(pane);
        if self.busy.is_some() || self.rename_blocked(pane, &patches).is_some() {
            return;
        }
        let title = if patches.len() == 1 {
            "Rename patch".to_string()
        } else {
            format!("Rename {} patches", patches.len())
        };
        let proposed = patches.iter().map(|p| p.name.clone()).collect();
        self.dialog = Some(Dialog::rename(pane, title, patches, proposed));
    }

    pub fn start_cleanify(&mut self, pane: Pane) {
        let selected = self.selected_in(pane);
        if self.busy.is_some() || self.rename_blocked(pane, &selected).is_some() {
            return;
        }
        let names: Vec<String> = selected.iter().map(|p| p.name.clone()).collect();
        let cleaned = backend::cleanify_names(&names);
        let changes: Vec<(Patch, String)> = selected
            .into_iter()
            .zip(cleaned)
            .filter(|(p, c)| *c != p.name)
            .collect();
        if changes.is_empty() {
            return self.info(if names.len() == 1 {
                "The selected name is already clean."
            } else {
                "The selected names are already clean."
            });
        }
        let title = format!("Cleanify {}", plan::count(changes.len(), "name", "names"));
        let (patches, proposed) = changes.into_iter().unzip();
        self.dialog = Some(Dialog::rename(pane, title, patches, proposed));
    }

    pub fn confirm_rename(&mut self, pane: Pane, renames: Vec<(u32, String)>) {
        self.run_write("Renaming", move |b| {
            let report = b.rename_programs(&renames)?;
            Ok(Box::new(move |app: &mut App| {
                if pane == Pane::Synth {
                    app.absorb(&report.patches, &report.unread);
                } else {
                    for p in &mut app.file_patches {
                        if let Some(r) = report.patches.iter().find(|r| r.id == p.id) {
                            *p = r.clone();
                        }
                    }
                    app.file_dirty = true;
                }
                let count = plan::count(report.patches.len(), "patch", "patches");
                match report.backup_path {
                    Some(backup) => app.changed(
                        &format!("Renamed and verified {count} on the synth."),
                        backup,
                        report.failure,
                    ),
                    None => app.info(format!(
                        "Renamed {count} in the list. Save it (Ctrl+S) to keep the new names."
                    )),
                }
            }))
        });
    }

    /// Why the selected synth patches can't be initialized, or None if they can.
    pub fn init_blocked(&self, patches: &[Patch]) -> Option<&'static str> {
        if patches.is_empty() {
            Some("Select one or more slots first.")
        } else if !self.connected {
            Some("Connect to the Prophet 12 first.")
        } else if patches.iter().any(|p| !plan::is_user_slot(p.slot())) {
            Some("Factory banks are read-only.")
        } else {
            None
        }
    }

    pub fn start_init(&mut self, patches: &[Patch]) {
        if self.init_blocked(patches).is_none() {
            let locations = patches.iter().map(|p| p.slot().to_string()).collect();
            self.dialog = Some(Dialog::init(locations));
        }
    }

    pub fn confirm_init(&mut self, locations: Vec<String>) {
        self.run_write("Initializing", move |b| {
            let report = b.init_programs(&locations)?;
            Ok(Box::new(move |app: &mut App| {
                app.stored(&report);
                let count = plan::count(report.written.len(), "slot", "slots");
                app.changed(
                    &format!("Initialized and verified {count}."),
                    report.backup_path,
                    report.failure,
                );
            }))
        });
    }

    // ───────────────────────────── Settings ─────────────────────────────

    /// Changes the settings and saves them.
    pub fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        let before = self.settings.zoom;
        change(&mut self.settings);
        self.settings.audition = self.settings.audition.clamped();
        self.settings.split = self.settings.split.clamp(0.25, 0.75);
        let (low, high) = keyboard::OCTAVES.into_inner();
        self.settings.keyboard_octave = self.settings.keyboard_octave.clamp(low, high);
        self.settings.keyboard_velocity = self.settings.keyboard_velocity.clamp(1, 127);
        settings::save(&self.settings);
        if (self.settings.zoom - before).abs() > 0.001 {
            self.info(format!("Zoom {}%", (self.settings.zoom * 100.0).round()));
        }
    }

    /// Keeps the window big enough for the layout at the current zoom: its minimum size
    /// grows and shrinks with the zoom, within the screen, and a window smaller than that
    /// grows. Runs a frame after the zoom changes, when sizes are in the new zoom's points.
    fn fit_window(&mut self, ctx: &egui::Context) {
        if self.window_zoom == Some(self.settings.zoom) {
            return;
        }
        let (monitor, inner, maximized) = ctx.input(|i| {
            let v = i.viewport();
            (
                v.monitor_size,
                v.inner_rect,
                v.maximized.unwrap_or(false) || v.fullscreen.unwrap_or(false),
            )
        });
        let Some(monitor) = monitor else { return };
        self.window_zoom = Some(self.settings.zoom);
        // Sizes here are in points, which already include the zoom.
        let min = MIN_WINDOW_SIZE.min(monitor * 0.9);
        ctx.send_viewport_cmd(egui::ViewportCommand::MinInnerSize(min));
        if let Some(inner) = inner
            && !maximized
            && (inner.width() < min.x || inner.height() < min.y)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(inner.size().max(min)));
        }
    }

    /// +1 zooms in, -1 out, 0 back to actual size.
    pub fn zoom(&mut self, direction: i32) {
        self.update_settings(|s| s.zoom = settings::step_zoom(s.zoom, direction));
    }

    /// Uses a theme, unless its file can't be used.
    pub fn set_theme(&mut self, id: &str) {
        if self.usable_theme(id) {
            let id = id.to_string();
            self.update_settings(|s| s.theme = id);
        }
    }

    pub fn set_theme_favourite(&mut self, id: &str, favourite: bool) {
        let id = id.to_string();
        self.update_settings(|s| {
            s.theme_favourites.retain(|t| *t != id);
            if favourite {
                s.theme_favourites.push(id);
            }
        });
    }

    pub fn reload_themes(&mut self) {
        self.file_themes = load_file_themes();
        self.omarchy_theme = themes::omarchy_theme();
    }

    /// Opens the user guide in the desktop's PDF viewer: the copy in the binary,
    /// written to the cache folder first.
    pub fn open_user_guide(&mut self) {
        const GUIDE: &[u8] = include_bytes!("../../../docs/user-guide.pdf");
        let result = dirs::cache_dir()
            .map(|d| d.join("app.p12librarian"))
            .ok_or_else(|| "No cache folder for the user guide".to_string())
            .and_then(|dir| {
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                let path = dir.join("user-guide.pdf");
                std::fs::write(&path, GUIDE).map_err(|e| e.to_string())?;
                open::that_detached(&path)
                    .map_err(|e| format!("Could not open the user guide: {e}"))
            });
        if let Err(e) = result {
            self.error(e);
        }
    }

    /// The dialog for a menu item, or the item's action.
    pub fn menu_action(&mut self, action: dialogs::MenuItem) {
        use dialogs::MenuItem as M;
        if self.must_accept {
            return;
        }
        match action {
            M::Keyboard => {
                let shown = !self.settings.keyboard_shown;
                self.update_settings(|s| {
                    s.keyboard_shown = shown;
                    // Asked for, it comes with its keys.
                    s.keyboard_folded &= !shown;
                });
            }
            M::About => self.dialog = Some(Dialog::About),
            M::Disclaimer => self.dialog = Some(Dialog::disclaimer(false)),
            M::Licences => self.dialog = Some(Dialog::licences()),
            M::Appearance => self.dialog = Some(Dialog::appearance(&self.settings.theme)),
            M::Preferences => self.dialog = Some(Dialog::preferences(&self.settings.theme)),
            M::RestorePoints => self.dialog = Some(Dialog::restore()),
            M::UserGuide => self.open_user_guide(),
            M::Zen => self.set_zen(self.zen.is_none()),
            M::ReadAgain => self.read_again(),
            M::ZoomIn => self.zoom(1),
            M::ZoomOut => self.zoom(-1),
            M::ZoomReset => self.zoom(0),
            M::ClearRecent => self.update_settings(|s| s.recent_files.clear()),
            M::Quit => self
                .backend
                .ctx()
                .send_viewport_cmd(egui::ViewportCommand::Close),
            _ if self.busy.is_some() || self.dialog.is_some() => {}
            M::NewList => self.unless_unsaved(Pending::NewList),
            M::Open => self.unless_unsaved(Pending::Open),
            M::OpenRecent(path) => self.unless_unsaved(Pending::OpenRecent(path)),
            M::AddFile => self.add_file(),
            M::Save => self.save_list(),
            M::SaveAs => self.save_list_as(),
            M::BankSheet => self.dialog = Some(Dialog::bank_sheet(self)),
            M::Backup => self.back_up_all(),
        }
    }

    /// Zen mode is the Controls page alone on the whole screen.
    pub fn set_zen(&mut self, on: bool) {
        if on == self.zen.is_some() {
            return;
        }
        let ctx = self.backend.ctx().clone();
        let fullscreen = if on {
            self.show_page(Page::Controls);
            self.zen = Some(ctx.input(|i| i.viewport().fullscreen == Some(true)));
            true
        } else {
            self.zen.take() == Some(true)
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fullscreen));
    }

    /// The banks read in full, for the bank sheet.
    pub fn read_banks(&self) -> Vec<&'static str> {
        ALL_BANKS
            .iter()
            .copied()
            .filter(|b| self.read_count(b) == PROGRAMS_PER_BANK)
            .collect()
    }

    pub fn user_banks_read(&self) -> Vec<&'static str> {
        USER_BANKS
            .iter()
            .copied()
            .filter(|b| self.read_count(b) == PROGRAMS_PER_BANK)
            .collect()
    }
}

/// Lookups by sound and slot, made once a frame for Compare and duplicates.
pub struct Lookups {
    synth_by_fp: HashMap<String, Vec<String>>,
    file_by_fp: HashMap<String, Vec<(u32, String)>>,
    file_by_slot: HashMap<String, Patch>,
    all_banks_read: bool,
}

/// `20261218-140502`: local time for file names.
pub fn timestamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

fn load_file_themes() -> Vec<FileTheme> {
    themes::bundled()
        .iter()
        .cloned()
        .chain(themes::user_themes())
        .collect()
}

/// Whether the desktop prefers dark colours, where the windowing system doesn't
/// say: on Linux, from the GNOME/Cinnamon interface settings.
fn system_prefers_dark() -> bool {
    use std::sync::OnceLock;
    static DARK: OnceLock<bool> = OnceLock::new();
    *DARK.get_or_init(|| {
        if let Ok(theme) = std::env::var("GTK_THEME") {
            return theme.to_lowercase().contains("dark");
        }
        #[cfg(target_os = "linux")]
        {
            let get = |schema: &str, key: &str| {
                std::process::Command::new("gsettings")
                    .args(["get", schema, key])
                    .output()
                    .ok()
                    .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase())
                    .unwrap_or_default()
            };
            if get("org.gnome.desktop.interface", "color-scheme").contains("prefer-dark") {
                return true;
            }
            get("org.cinnamon.desktop.interface", "gtk-theme").contains("dark")
                || get("org.gnome.desktop.interface", "gtk-theme").contains("dark")
        }
        #[cfg(not(target_os = "linux"))]
        false
    })
}
