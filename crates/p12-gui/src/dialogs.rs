//! The dialogs, each drawn as a modal window over the app: a title, the content,
//! and buttons at the bottom right. Esc or a click outside closes them, except the disclaimer at first start.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use eframe::egui::{
    self, Align, Align2, Color32, CursorIcon, Id, Key, Layout, Margin, Pos2, Rect, RichText, Sense,
    Stroke, StrokeKind, TextureHandle, Ui, Vec2,
};

use p12_core::Location;

use crate::app::{App, Pane, SheetChoice};
use crate::backend::{Backend, Patch, RestorePoint};
use crate::plan::{
    self, ALL_BANKS, MAX_NAME_LENGTH, PROGRAMS_PER_BANK, Pairs, STARTER_TAGS, USER_BANKS,
};
use crate::settings::{Font, Rearrange};
use crate::style::{self, add_button, add_primary, button};
use crate::tags::clean_tag;
use crate::themes::{self, Palette};

/// What waits for the user to discard unsaved changes to the File pane's list.
#[derive(Clone, Debug)]
pub enum Pending {
    NewList,
    Open,
    OpenRecent(String),
    OpenPath(String),
    Quit,
}

/// What was asked for that takes over the sound being edited on the synth.
#[derive(Clone)]
pub enum Replace {
    /// Selecting a program on the synth.
    Step(Location),
    Audition(Patch),
    /// Starting a new sound from the Basic Patch.
    Initialize,
}

/// The items of the menu bar.
#[derive(Clone, Debug)]
pub enum MenuItem {
    NewList,
    Open,
    OpenRecent(String),
    ClearRecent,
    AddFile,
    Save,
    SaveAs,
    Backup,
    RestorePoints,
    BankSheet,
    Preferences,
    Keyboard,
    Quit,
    Zen,
    ReadAgain,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Appearance,
    UserGuide,
    Disclaimer,
    Licences,
    About,
}

pub enum Dialog {
    About,
    Disclaimer {
        accept: bool,
        agreed: bool,
    },
    Licences {
        tab: usize,
    },
    Preferences(Box<PreferencesState>),
    Restore(RestoreState),
    BankSheet(SheetState),
    Write(WriteState),
    SaveSound(SaveState),
    Rename(RenameState),
    Init(InitState),
    LayerB {
        source: Patch,
        target: String,
    },
    Rearrange(RearrangeState),
    Tags(TagsState),
    Renumber(RenumberState),
    ConfirmDiscard(Pending),
    /// Says which of the app's own files couldn't be read (`App::unreadable`).
    Unreadable,
    /// Says that unsaved changes were replaced, and offers `App::recovered`.
    Recovered,
    /// Asks before unsaved changes to the sound being edited are lost.
    ReplaceSound {
        then: Replace,
        /// The sound's generation when asked.
        generation: u64,
    },
}

pub struct WriteState {
    patches: Vec<Patch>,
    keep: bool,
    can_keep: bool,
    bank: &'static str,
    program: u32,
}

pub struct SaveState {
    name: String,
    /// The sound's name and generation when the dialog was opened.
    was: (String, u64),
    bank: &'static str,
    program: u32,
    /// The slot last asked for, to show what it holds.
    asked: Option<String>,
    focused: bool,
    /// What to carry on with once it has been saved.
    then: Option<Replace>,
}

pub struct RenameState {
    pane: Pane,
    title: String,
    patches: Vec<Patch>,
    names: Vec<String>,
    focused: bool,
}

pub struct InitState {
    locations: Vec<String>,
    /// Asks for the Basic Patch first; then lists the slots.
    capture_step: bool,
    capturing: Option<Receiver<Result<String, String>>>,
    error: Option<String>,
    captured: Option<String>,
}

pub struct RearrangeState {
    sources: Vec<String>,
    target: String,
    swap: Result<Pairs, String>,
    moves: Result<Pairs, String>,
    mode: Rearrange,
}

pub struct TagsState {
    patches: Vec<Patch>,
    added: Vec<String>,
    removed: Vec<String>,
    input: String,
    focus: bool,
}

pub struct RenumberState {
    patches: Vec<Patch>,
    selection_only: bool,
    bank: &'static str,
    start: usize,
}

pub struct RestoreState {
    points: Result<Vec<RestorePoint>, String>,
    chosen: Option<String>,
    confirming_delete: Option<String>,
    error: Option<String>,
}

pub struct SheetState {
    from_synth: bool,
    chosen: Vec<&'static str>,
    pdf: bool,
}

pub struct PreferencesState {
    /// The section to show, on the frame the dialog opens; None for the one shown last.
    open_at: Option<usize>,
    appearance: AppearanceState,
}

struct AppearanceState {
    /// The theme picked in the list; differs from the one shown when its file can't be used.
    at: String,
    /// The name typed for "Save current theme as…", while that is open.
    save_name: Option<String>,
    status: Option<(String, bool)>,
    scroll_to_pick: bool,
}

impl Dialog {
    pub fn disclaimer(accept: bool) -> Self {
        Self::Disclaimer {
            accept,
            agreed: false,
        }
    }

    pub fn licences() -> Self {
        Self::Licences { tab: 0 }
    }

    /// Preferences, at the section shown last. `theme` is the one in use.
    pub fn preferences(theme: &str) -> Self {
        Self::preferences_at(theme, None)
    }

    /// Preferences at its Appearance section.
    pub fn appearance(theme: &str) -> Self {
        Self::preferences_at(theme, SECTIONS.iter().position(|s| *s == "Appearance"))
    }

    fn preferences_at(theme: &str, open_at: Option<usize>) -> Self {
        Self::Preferences(Box::new(PreferencesState {
            open_at,
            appearance: AppearanceState {
                at: theme.to_string(),
                save_name: None,
                status: None,
                scroll_to_pick: true,
            },
        }))
    }

    pub fn restore() -> Self {
        let points = crate::backend::list_restore_points();
        let chosen = points
            .as_ref()
            .ok()
            .and_then(|p| p.first())
            .map(|p| p.path.clone());
        Self::Restore(RestoreState {
            points,
            chosen,
            confirming_delete: None,
            error: None,
        })
    }

    pub fn bank_sheet(app: &App) -> Self {
        let read = app.read_banks();
        Self::BankSheet(SheetState {
            from_synth: !read.is_empty() || app.file_patches.is_empty(),
            chosen: app.user_banks_read(),
            pdf: true,
        })
    }

    pub fn write(patches: Vec<Patch>, start: Option<String>) -> Self {
        let can_keep = patches
            .iter()
            .all(|p| p.location.as_deref().is_some_and(plan::is_user_slot));
        let (bank, program) = start
            .as_deref()
            .and_then(|s| s.split_once(':'))
            .map(|(b, n)| {
                (
                    USER_BANKS.iter().copied().find(|u| *u == b).unwrap_or("U1"),
                    n.parse().unwrap_or(1),
                )
            })
            .unwrap_or(("U1", 1));
        Self::Write(WriteState {
            keep: start.is_none() && can_keep,
            can_keep,
            bank,
            program,
            patches,
        })
    }

    /// Saving the sound on the synth, to its own slot if that is a User one.
    pub fn save_sound(
        name: String,
        generation: u64,
        selected: Option<Location>,
        then: Option<Replace>,
    ) -> Self {
        let slot = selected.filter(|l| l.is_user());
        let (bank, program) = slot.map_or(("U1", 1), |l| {
            let text = l.to_string();
            let bank = USER_BANKS.iter().copied().find(|b| text.starts_with(b));
            (bank.unwrap_or("U1"), u32::from(l.program()) + 1)
        });
        Self::SaveSound(SaveState {
            was: (name.clone(), generation),
            name,
            bank,
            program,
            asked: None,
            focused: false,
            then,
        })
    }

    pub fn rename(pane: Pane, title: String, patches: Vec<Patch>, names: Vec<String>) -> Self {
        Self::Rename(RenameState {
            pane,
            title,
            patches,
            names,
            focused: false,
        })
    }

    pub fn init(locations: Vec<String>) -> Self {
        let (capture_step, error) = match Backend::has_init_template() {
            Ok(has) => (!has, None),
            Err(e) => (true, Some(e)),
        };
        Self::Init(InitState {
            locations,
            capture_step,
            capturing: None,
            error,
            captured: None,
        })
    }

    pub fn layer_b(source: Patch, target: String) -> Self {
        Self::LayerB { source, target }
    }

    pub fn rearrange(
        sources: Vec<String>,
        target: String,
        swap: Result<Pairs, String>,
        moves: Result<Pairs, String>,
        last: Rearrange,
    ) -> Self {
        // Start with the last choice, unless it isn't possible this time.
        let mode = match last {
            Rearrange::Swap if swap.is_ok() => Rearrange::Swap,
            Rearrange::Move if moves.is_err() => Rearrange::Swap,
            Rearrange::Swap => Rearrange::Move,
            Rearrange::Move => Rearrange::Move,
        };
        Self::Rearrange(RearrangeState {
            sources,
            target,
            swap,
            moves,
            mode,
        })
    }

    pub fn tags(patches: Vec<Patch>) -> Self {
        Self::Tags(TagsState {
            patches,
            added: Vec::new(),
            removed: Vec::new(),
            input: String::new(),
            focus: true,
        })
    }

    pub fn renumber(patches: Vec<Patch>, selection_only: bool) -> Self {
        Self::Renumber(RenumberState {
            patches,
            selection_only,
            bank: "U1",
            start: 1,
        })
    }

    pub fn confirm_discard(then: Pending) -> Self {
        Self::ConfirmDiscard(then)
    }

    /// Whether what is selected on the synth is still followed while it is
    /// open: it doesn't act on what is shown.
    pub fn follows_synth(&self) -> bool {
        matches!(self, Self::Recovered)
    }

    /// Whether the user must answer before doing anything else (the disclaimer at first start).
    pub fn blocks_menu(&self) -> bool {
        matches!(self, Self::Disclaimer { accept: true, .. })
    }

    /// Draws the dialog; returns whether it stays open.
    pub fn show(&mut self, ctx: &egui::Context, app: &mut App) -> bool {
        match self {
            Self::About => about(ctx, app),
            Self::Disclaimer { accept, agreed } => disclaimer(ctx, app, *accept, agreed),
            Self::Licences { tab } => licences(ctx, app, tab),
            Self::Preferences(state) => preferences(ctx, app, state),
            Self::Restore(state) => restore(ctx, app, state),
            Self::BankSheet(state) => bank_sheet(ctx, app, state),
            Self::Write(state) => write(ctx, app, state),
            Self::SaveSound(state) => save_sound(ctx, app, state),
            Self::Rename(state) => rename(ctx, app, state),
            Self::Init(state) => init(ctx, app, state),
            Self::LayerB { source, target } => layer_b(ctx, app, source, target),
            Self::Rearrange(state) => rearrange(ctx, app, state),
            Self::Tags(state) => tags(ctx, app, state),
            Self::Renumber(state) => renumber(ctx, app, state),
            Self::ConfirmDiscard(then) => confirm_discard(ctx, app, then),
            Self::Unreadable => unreadable(ctx, app),
            Self::Recovered => recovered(ctx, app),
            Self::ReplaceSound { then, generation } => replace_sound(ctx, app, then, *generation),
        }
    }
}

// ───────────────────────────── Building blocks ─────────────────────────────

/// Where an open dialog's top edge is, so it stays put when its content
/// changes height.
#[derive(Clone, Copy)]
struct DialogTop {
    top: Option<f32>,
    opened: u64,
    shown: u64,
}

/// A modal window with a title. Returns what `add` returns and whether Esc or
/// a click outside asks to close it.
///
/// It opens centred, then keeps its top edge where it is while it stays open,
/// so buttons don't move under the pointer when an option changes the
/// dialog's height. It only moves up if it would reach past the window's
/// bottom edge.
fn save_sound(ctx: &egui::Context, app: &mut App, state: &mut SaveState) -> bool {
    let p = app.palette;
    let target = plan::slot(state.bank, state.program as usize);
    let location: Option<Location> = target.parse().ok();
    // What would be replaced is read and shown before Save can be used. Not
    // while the program number is being dragged past other slots.
    if location.is_some()
        && !app.synth_patches.contains_key(&target)
        && state.asked.as_ref() != Some(&target)
        && app.busy.is_none()
        && !ctx.input(|i| i.pointer.any_down())
    {
        state.asked = Some(target.clone());
        app.read_slot(target.clone());
    }
    let shown = app.synth_patches.get(&target).map(|x| x.name.clone());
    let read = shown.is_some();
    let replaces = shown.unwrap_or_else(|| {
        if state.asked.as_ref() == Some(&target) && app.busy.is_none() {
            "couldn’t be read".to_string()
        } else {
            "reading…".to_string()
        }
    });
    let problem = if location.is_none() {
        Some("Program must be 1–99.".to_string())
    } else if app.backend.sound_generation() != state.was.1 {
        Some("A program was selected on the synth. Close this and try again.".to_string())
    } else {
        p12_core::name::validate(&state.name)
            .err()
            .map(|e| e.to_string())
    };
    // Reading another slot, which a save would have to wait for.
    let wait = waiting(app);
    let ready = problem.is_none() && read && wait.is_none();
    let mut confirm = false;
    let mut cancel = false;
    let (_, close) = modal(ctx, &p, "Save the sound to the Prophet 12", 480.0, |ui| {
        ui.horizontal(|ui| {
            ui.label("Name");
            let response = ui.add(
                egui::TextEdit::singleline(&mut state.name)
                    .char_limit(MAX_NAME_LENGTH)
                    .font(style::mono(style::TABLE))
                    .desired_width(220.0),
            );
            style::focus_ring(ui, &response, &p);
            if !std::mem::replace(&mut state.focused, true) {
                response.request_focus();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Slot");
            egui::ComboBox::from_id_salt("save-bank")
                .selected_text(state.bank)
                .width(64.0)
                .show_ui(ui, |ui| {
                    for b in USER_BANKS {
                        ui.selectable_value(&mut state.bank, b, b);
                    }
                });
            ui.add(
                egui::DragValue::new(&mut state.program)
                    .range(1..=99)
                    .speed(0.2),
            )
            .on_hover_text("Program number (1–99)");
        });
        ui.label(style::muted(format!("Replaces: {replaces}"), &p));
        style::note(
            ui,
            format!(
                "The slot's current contents are read and saved to {} first. The sound is read back and checked.",
                app.backup_dir
            ),
            &p,
        );
        let off = app.controls.disabled();
        if off > 0 {
            let which = if off == 1 {
                "1 modulation is disabled and is".to_string()
            } else {
                format!("{off} modulations are disabled and are")
            };
            style::note(ui, format!("{which} saved at no amount."), &p);
        }
        if let Some(problem) = &problem {
            style::problem(ui, problem, &p);
        }
        buttons(
            ui,
            |_| {},
            |ui| {
                let tip = problem.as_deref().or(wait.as_deref()).unwrap_or(if read {
                    "Back up the slot, save the sound and verify it"
                } else {
                    "The slot hasn’t been read"
                });
                confirm = add_primary(ui, ready, "Save", &p, tip).clicked();
                cancel = ui
                    .button("Cancel")
                    .on_hover_text("Close without writing anything (Esc)")
                    .clicked();
            },
        );
    });
    if confirm
        && ready
        && let Some(location) = location
    {
        let name = state.name.trim_end().to_string();
        app.confirm_save_sound(location, name, state.was.clone(), state.then.clone());
        return false;
    }
    !(cancel || close)
}

fn modal<R>(
    ctx: &egui::Context,
    p: &Palette,
    title: &str,
    width: f32,
    add: impl FnOnce(&mut Ui) -> R,
) -> (R, bool) {
    let screen = ctx.content_rect();
    let width = width.min(screen.width() * 0.92) - 48.0;
    let frame = ctx.cumulative_frame_nr();
    let top_id = Id::unique(("dialog top", title));
    let mut top = ctx
        .data(|d| d.get_temp::<DialogTop>(top_id))
        .filter(|t| t.shown + 1 >= frame)
        .unwrap_or(DialogTop {
            top: None,
            opened: frame,
            shown: frame,
        });
    let mut area = egui::Modal::default_area(Id::unique("dialog"));
    if let Some(y) = top.top {
        area = area.anchor(Align2::CENTER_TOP, egui::vec2(0.0, y - screen.top()));
    }
    let response = egui::Modal::new(Id::unique("dialog"))
        .area(area)
        .frame(style::dialog_frame(p))
        .backdrop_color(Color32::from_black_alpha(115))
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.set_max_height(screen.height() * 0.85 - 40.0);
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.label(RichText::new(title).font(style::bold(16.0)).color(p.text));
            add(ui)
        });
    let rect = response.response.rect;
    // The first frame only measures the dialog; its centred place is known from the second.
    if top.top.is_none() && frame > top.opened {
        top.top = Some(rect.top());
    }
    if let Some(y) = top.top {
        let lowest = (screen.bottom() - rect.height() - 8.0).max(screen.top() + 8.0);
        top.top = Some(y.min(lowest));
    }
    top.shown = frame;
    ctx.data_mut(|d| d.insert_temp(top_id, top));
    let close = response.should_close();
    (response.inner, close)
}

/// The row of buttons at the bottom of a dialog: `left` at the left, `right`
/// from the right edge leftwards (so the main button comes first).
fn buttons(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    ui.add_space(0.0);
    egui::Sides::new().spacing(8.0).show(ui, left, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        right(ui)
    });
}

/// The columns of a table in a dialog. `widths` are shares of the width, or
/// pixels where above 1; with no `headings` there is no heading row.
struct Columns<'a> {
    id: &'a str,
    widths: &'a [f32],
    headings: &'a [&'a str],
}

/// A table in a dialog: a heading row on the alt-row colour and rows of
/// cells, in a bordered frame that scrolls.
fn list_table(
    ui: &mut Ui,
    p: &Palette,
    columns: Columns,
    rows: usize,
    max_height: f32,
    mut row: impl FnMut(&mut Ui, usize, &[f32]),
) {
    let Columns {
        id,
        widths: cols,
        headings,
    } = columns;
    style::list_frame(p).show(ui, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let width = ui.available_width();
        let fixed: f32 = cols.iter().filter(|c| **c > 1.0).sum();
        let shares: f32 = cols.iter().filter(|c| **c <= 1.0).sum();
        let widths: Vec<f32> = cols
            .iter()
            .map(|c| {
                if *c > 1.0 {
                    *c
                } else {
                    (width - fixed).max(0.0) * c / shares.max(0.001)
                }
            })
            .collect();
        if !headings.is_empty() {
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::hover());
            ui.painter().rect_filled(
                rect,
                egui::CornerRadius {
                    nw: 5,
                    ne: 5,
                    sw: 0,
                    se: 0,
                },
                p.surface_2,
            );
            let mut x = rect.left();
            for (heading, w) in headings.iter().zip(&widths) {
                ui.painter()
                    .with_clip_rect(Rect::from_min_size(
                        Pos2::new(x, rect.top()),
                        Vec2::new(*w, 26.0),
                    ))
                    .text(
                        Pos2::new(x + 10.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        *heading,
                        style::bold(style::TABLE),
                        p.text,
                    );
                x += w;
            }
        }
        egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height(max_height)
            .auto_shrink([false, true])
            .show_rows(ui, 24.0, rows, |ui, range| {
                for i in range {
                    ui.horizontal(|ui| {
                        ui.set_height(24.0);
                        row(ui, i, &widths);
                    });
                }
            });
    });
}

/// A cell of a dialog table.
fn cell(ui: &mut Ui, width: f32, text: RichText) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 24.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(width);
            ui.add_space(10.0);
            ui.add(egui::Label::new(text).truncate());
        },
    );
}

fn mono(text: impl Into<String>, p: &Palette) -> RichText {
    RichText::new(text)
        .font(style::mono(style::TABLE))
        .color(p.muted)
}

fn table_text(text: impl Into<String>) -> RichText {
    RichText::new(text).size(style::TABLE)
}

/// A paragraph with some words in bold: `**bold**` marks them.
fn paragraph(ui: &mut Ui, text: &str, size: f32, colour: Color32) {
    let mut job = egui::text::LayoutJob::default();
    for (i, part) in text.split("**").enumerate() {
        let font = if i % 2 == 1 {
            style::bold(size)
        } else {
            style::body(size)
        };
        job.append(part, 0.0, egui::TextFormat::simple(font, colour));
    }
    job.wrap.max_width = ui.available_width();
    ui.add(egui::Label::new(job).wrap());
}

/// Why a dialog's action has to wait. Only one job runs at a time, and one
/// asked for meanwhile is dropped, so the dialog stays open until then.
fn waiting(app: &App) -> Option<String> {
    app.busy
        .as_ref()
        .map(|job| format!("Wait until “{job}” has finished."))
}

fn enter_pressed(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter))
}

/// A picture from the app's files, decoded once and kept for the session.
fn texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let id = Id::unique(("texture", name));
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(t);
    }
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    let colour = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    let handle = ctx.load_texture(name, colour, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

pub const ICON: &[u8] = include_bytes!("../../../assets/icons/128x128@2x.png");
const STUDIO_PHOTO: &[u8] = include_bytes!("../../../assets/prophet12-studio.webp");
const MARK_ON_DARK: &[u8] = include_bytes!("../assets/brand/mark-dark@4x.png");
const MARK_ON_LIGHT: &[u8] = include_bytes!("../assets/brand/mark-light@4x.png");

/// Whether a background is dark, by its relative luminance (sRGB, WCAG).
fn is_dark(c: Color32) -> bool {
    let lin = |v: u8| {
        let v = v as f32 / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b()) < 0.18
}

/// The QutritLogic mark (Ternary Wave), `height` points high, in the colours for the
/// palette's background: Snow Storm and Frost on dark, Polar Night and blue on light.
fn qutrit_mark(ui: &mut Ui, p: &Palette, height: f32) {
    let (name, bytes) = if is_dark(p.bg) {
        ("mark-on-dark", MARK_ON_DARK)
    } else {
        ("mark-on-light", MARK_ON_LIGHT)
    };
    if let Some(mark) = texture(ui.ctx(), name, bytes) {
        // The trace fills x 8–112 and y 26–94 of the mark's 120-unit square.
        let uv = Rect::from_min_max(
            Pos2::new(8.0 / 120.0, 26.0 / 120.0),
            Pos2::new(112.0 / 120.0, 94.0 / 120.0),
        );
        let size = Vec2::new(height * 104.0 / 68.0, height);
        ui.add(egui::Image::new((mark.id(), size)).uv(uv))
            .on_hover_text("QutritLogic");
    }
}

// ───────────────────────────── About and texts ─────────────────────────────

const WEBSITE: &str = "https://qutrit.se/p12-studio/";
const PRODUCT_PAGE: &str = "https://sequential.com/product/prophet-12-keyboard/";
const EMAIL: &str = "qutritlogic@proton.me";
const SUPPORT_PAGE: &str = "https://buymeacoffee.com/qutritlogic";

fn open_link(app: &mut App, target: &str) {
    if let Err(e) = open::that_detached(target) {
        app.error(format!("Could not open {target}: {e}"));
    }
}

fn about(ctx: &egui::Context, app: &mut App) -> bool {
    let p = app.palette;
    let mut close_clicked = false;
    let mut link = None;
    let mut open = None;
    let (_, close) = modal(ctx, &p, "About", 480.0, |ui| {
        ui.spacing_mut().item_spacing.y = 16.0;
        studio_photo(ui);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            if let Some(icon) = texture(ctx, "icon", ICON) {
                ui.add(egui::Image::new((icon.id(), Vec2::splat(52.0))));
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    ui.label(
                        RichText::new("P12 Studio")
                            .font(style::bold(18.0))
                            .color(p.text),
                    );
                    ui.label(style::muted(env!("CARGO_PKG_VERSION"), &p));
                });
                ui.add(
                    egui::Label::new(style::muted(
                        "Editor and patch librarian for the Prophet 12",
                        &p,
                    ))
                    .wrap(),
                );
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            paragraph(
                ui,
                "The **Prophet 12** was designed by **Dave Smith Instruments** and released in 2013. The company is now called Sequential: ",
                style::BODY,
                p.text,
            );
            if ui
                .link(RichText::new("sequential.com").size(style::BODY))
                .on_hover_text(PRODUCT_PAGE)
                .clicked()
            {
                link = Some(PRODUCT_PAGE.to_string());
            }
        });
        ui.separator();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.vertical(|ui| {
                ui.add_space(3.0);
                qutrit_mark(ui, &p, 14.0);
            });
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Made by Daniel Sandberg (QutritLogic) and Claude (Anthropic)",
                        )
                        .color(p.text),
                    )
                    .wrap(),
                );
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    if ui
                        .link(EMAIL)
                        .on_hover_text(format!("Email {EMAIL}"))
                        .clicked()
                    {
                        link = Some(format!("mailto:{EMAIL}"));
                    }
                    if ui.link("qutrit.se").on_hover_text(WEBSITE).clicked() {
                        link = Some(WEBSITE.to_string());
                    }
                });
                if ui
                    .link("Buy me a coffee")
                    .on_hover_text(SUPPORT_PAGE)
                    .clicked()
                {
                    link = Some(SUPPORT_PAGE.to_string());
                }
            });
        });
        style::note(
            ui,
            "MIT License, without warranty. Not affiliated with Sequential or Dave Smith Instruments; Prophet 12 is a trademark of its owner.",
            &p,
        );
        buttons(
            ui,
            |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if ui.add(button("Licences", false, &p)).clicked() {
                    open = Some(Dialog::licences());
                }
                if ui.add(button("Disclaimer", false, &p)).clicked() {
                    open = Some(Dialog::disclaimer(false));
                }
            },
            |ui| {
                close_clicked = ui
                    .add(button("Close", true, &p))
                    .on_hover_text("Close (Esc)")
                    .clicked();
            },
        );
    });
    if let Some(target) = link {
        open_link(app, &target);
    }
    if let Some(dialog) = open {
        app.dialog = Some(dialog);
        return false;
    }
    !(close || close_clicked)
}

/// The Prophet 12 in Daniel Sandberg's studio, across the dialog, with its caption on the photo.
fn studio_photo(ui: &mut Ui) {
    let Some(photo) = texture(ui.ctx(), "studio", STUDIO_PHOTO) else {
        return;
    };
    let width = ui.available_width();
    let response =
        ui.add(egui::Image::new((photo.id(), Vec2::new(width, width / 3.0))).corner_radius(6));
    let caption = "Prophet 12 in my studio";
    let at = response.rect.right_bottom() + Vec2::new(-10.0, -8.0);
    let font = style::body(style::TINY);
    let painter = ui.painter();
    painter.text(
        at + Vec2::new(0.0, 1.0),
        Align2::RIGHT_BOTTOM,
        caption,
        font.clone(),
        Color32::from_black_alpha(200),
    );
    painter.text(
        at,
        Align2::RIGHT_BOTTOM,
        caption,
        font,
        Color32::from_white_alpha(225),
    );
}

const DISCLAIMER: &str = include_str!("../../../DISCLAIMER.md");

fn disclaimer(ctx: &egui::Context, app: &mut App, accept: bool, agreed: &mut bool) -> bool {
    let p = app.palette;
    let title = DISCLAIMER
        .lines()
        .find_map(|l| l.strip_prefix("# "))
        .unwrap_or("Disclaimer");
    let mut done = false;
    let (_, close) = modal(ctx, &p, title, 680.0, |ui| {
        if accept {
            ui.add(
                egui::Label::new(RichText::new(
                    "This app writes to your Prophet 12's memory and can overwrite or erase programs. Please read and accept the following before using it.",
                ).font(style::bold(style::BODY)))
                .wrap(),
            );
        }
        let height = ctx.content_rect().height() * 0.5;
        egui::Frame::new()
            .fill(p.surface_2)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(6)
            .inner_margin(Margin::symmetric(14, 10))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(height)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        // DISCLAIMER.md is plain paragraphs under "#" and "##" headings.
                        for block in DISCLAIMER.split("\n\n").map(str::trim) {
                            if block.is_empty() || block.starts_with("# ") {
                                continue;
                            }
                            if let Some(heading) = block.strip_prefix("## ") {
                                ui.add_space(6.0);
                                ui.label(RichText::new(heading).font(style::bold(style::TABLE)));
                            } else {
                                let text = block.split_whitespace().collect::<Vec<_>>().join(" ");
                                ui.add(
                                    egui::Label::new(RichText::new(text).size(style::SMALL)).wrap(),
                                );
                            }
                        }
                    });
            });
        if accept {
            ui.checkbox(
                agreed,
                "I have read and agree to this disclaimer, and I use the software at my own risk.",
            );
        }
        buttons(
            ui,
            |_| {},
            |ui| {
                if accept {
                    let tip = if *agreed { "" } else { "Tick the box first" };
                    if add_primary(ui, *agreed, "I agree", &p, tip).clicked() {
                        app.accept_disclaimer();
                        done = true;
                    }
                    if ui
                        .button("Quit")
                        .on_hover_text("Close the app without using it")
                        .clicked()
                    {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                } else if ui
                    .add(button("Close", true, &p))
                    .on_hover_text("Close (Esc)")
                    .clicked()
                {
                    done = true;
                }
            },
        );
    });
    // When accepting, Esc and clicks outside do nothing: the user must choose.
    !(done || (close && !accept))
}

const LICENCE_TEXTS: [(&str, &str); 3] = [
    ("P12 Studio", include_str!("../../../LICENSE")),
    (
        "Themes and fonts",
        include_str!("../../../THIRD-PARTY-NOTICES.md"),
    ),
    ("Rust libraries", include_str!("../../../licenses/rust.md")),
];

fn licences(ctx: &egui::Context, app: &mut App, tab: &mut usize) -> bool {
    let p = app.palette;
    let mut done = false;
    let (_, close) = modal(ctx, &p, "Licences", 820.0, |ui| {
        ui.add(egui::Label::new(style::muted(
            "P12 Studio is under the MIT License. It includes libraries, fonts and colour themes by other authors under their own licences, which this licence doesn't limit.",
            &p,
        )).wrap());
        ui.horizontal_wrapped(|ui| {
            for (i, (label, _)) in LICENCE_TEXTS.iter().enumerate() {
                if ui
                    .add(style::toggle(RichText::new(*label), *tab == i, &p))
                    .clicked()
                {
                    *tab = i;
                }
            }
        });
        let text = LICENCE_TEXTS[*tab].1;
        let lines: Vec<&str> = text.lines().collect();
        let height = ctx.content_rect().height() * 0.52;
        let font = style::mono(style::SMALL);
        let row = ui.fonts_mut(|f| f.row_height(&font));
        egui::Frame::new()
            .fill(p.surface_2)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(6)
            .inner_margin(Margin::symmetric(14, 12))
            .show(ui, |ui| {
                ui.set_height(height);
                // show_rows counts this spacing into every row.
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::ScrollArea::both()
                    .id_salt(("licence", *tab))
                    .auto_shrink([false, false])
                    .show_rows(ui, row, lines.len(), |ui, range| {
                        for line in &lines[range] {
                            ui.add(
                                egui::Label::new(RichText::new(*line).font(font.clone())).extend(),
                            );
                        }
                    });
            });
        buttons(
            ui,
            |_| {},
            |ui| {
                done = ui
                    .add(button("Close", true, &p))
                    .on_hover_text("Close (Esc)")
                    .clicked();
            },
        );
    });
    !(done || close)
}

fn confirm_discard(ctx: &egui::Context, app: &mut App, then: &Pending) -> bool {
    let p = app.palette;
    let opens = matches!(
        then,
        Pending::Open | Pending::OpenRecent(_) | Pending::OpenPath(_)
    );
    let wait = waiting(app).filter(|_| opens);
    let mut answer = None;
    let (_, close) = modal(ctx, &p, "Unsaved changes", 460.0, |ui| {
        ui.add(
            egui::Label::new(
                "The list in the File pane has changes that aren't saved. Discard them?",
            )
            .wrap(),
        );
        buttons(
            ui,
            |_| {},
            |ui| {
                let tip = wait.as_deref().unwrap_or_default();
                let discard = button("Discard", wait.is_none(), &p);
                if add_button(ui, wait.is_none(), discard, tip).clicked() {
                    answer = Some(true);
                }
                if ui.button("Keep them").clicked() {
                    answer = Some(false);
                }
            },
        );
    });
    match answer {
        Some(true) => {
            app.carry_out(then.clone());
            false
        }
        Some(false) => false,
        None => !close,
    }
}

fn unreadable(ctx: &egui::Context, app: &mut App) -> bool {
    let p = app.palette;
    let mut done = false;
    let (_, close) = modal(ctx, &p, "A file couldn't be read", 520.0, |ui| {
        ui.add(
            egui::Label::new(
                "The app started without what was in it: your settings, or your tags and \
                 favourites. Nothing on the synth or in your .syx files is affected.",
            )
            .wrap(),
        );
        for problem in &app.unreadable {
            style::note(ui, problem, &p);
        }
        buttons(
            ui,
            |_| {},
            |ui| done = ui.button("Close").on_hover_text("Close (Esc)").clicked(),
        );
    });
    if done || close {
        app.unreadable.clear();
        return false;
    }
    true
}

fn replace_sound(ctx: &egui::Context, app: &mut App, then: &Replace, generation: u64) -> bool {
    let p = app.palette;
    // The sound asked about is gone.
    if app.backend.sound_generation() != generation {
        app.info("A program was selected on the synth, so nothing else was done.");
        return false;
    }
    let what = match then {
        Replace::Step(target) => format!("Selecting {target}"),
        Replace::Audition(patch) => format!("Auditioning \"{}\"", patch.name),
        Replace::Initialize => "Initializing".to_string(),
    };
    let text = format!(
        "The sound being edited on the synth has changes that aren't saved. {what} replaces \
         it. A copy is kept that you can bring back."
    );
    let wait = waiting(app);
    // Saving needs the sound, which may still be on its way.
    let readable = app.controls.name.is_some() && !app.controls.is_stale();
    let mut save = false;
    let mut go_on = false;
    let mut cancel = false;
    let (_, close) = modal(ctx, &p, "Unsaved sound", 480.0, |ui| {
        ui.add(egui::Label::new(text).wrap());
        buttons(
            ui,
            |_| {},
            |ui| {
                let tip = if readable {
                    "Choose a slot for it first, then carry on"
                } else {
                    "The sound is still being read"
                };
                save = add_primary(
                    ui,
                    readable && wait.is_none(),
                    "Save to slot…",
                    &p,
                    wait.as_deref().unwrap_or(tip),
                )
                .clicked();
                let discard = egui::Button::new("Continue without saving");
                let tip = wait
                    .as_deref()
                    .unwrap_or("A copy is kept, which you can bring back");
                go_on = add_button(ui, wait.is_none(), discard, tip).clicked();
                cancel = ui
                    .button("Cancel")
                    .on_hover_text("Leave the sound as it is (Esc)")
                    .clicked();
            },
        );
    });
    if save {
        app.start_save_sound(Some(then.clone()));
        return false;
    }
    if go_on {
        app.replace_now(then.clone());
        return false;
    }
    !(cancel || close)
}

/// Closed only by its buttons and Esc: a stray click while playing mustn't
/// throw the offer away.
fn recovered(ctx: &egui::Context, app: &mut App) -> bool {
    let p = app.palette;
    let Some(recovered) = app.recovered.first() else {
        return false;
    };
    let from = recovered
        .slot
        .map_or_else(String::new, |slot| format!(" from {slot}"));
    let what = format!(
        "\"{}\"{from} had changes that weren't saved when another sound took its place on \
         the synth. The app kept a copy.",
        recovered.program.name()
    );
    let folder = format!(
        "The copy is also in Recovered sounds, in {}.",
        app.backup_dir
    );
    let waiting_after = app.recovered.len() - 1;
    let how = match app.return_slot(recovered) {
        Some(slot) => format!(
            "Bring it back selects {slot} on the synth again and loads the copy, so the sound \
             is as you left it. Nothing is stored until you use Save to slot…."
        ),
        None => "Bring it back loads the copy into the synth's edit buffer, so you can hear it \
                 again. Nothing is stored until you use Save to slot…."
            .to_string(),
    };
    let wait =
        waiting(app).or_else(|| (!app.connected).then(|| "Connect to the Prophet 12".into()));
    let mut back = false;
    let mut dismiss = false;
    modal(ctx, &p, "Your changes weren't saved", 480.0, |ui| {
        ui.add(egui::Label::new(what).wrap());
        ui.add(egui::Label::new(how).wrap());
        if waiting_after > 0 {
            let more = if waiting_after == 1 {
                "1 more sound was replaced since, and is offered next.".to_string()
            } else {
                format!("{waiting_after} more sounds were replaced since, and are offered next.")
            };
            ui.add(egui::Label::new(more).wrap());
        }
        style::note(ui, folder, &p);
        buttons(
            ui,
            |_| {},
            |ui| {
                let tip = wait.as_deref().unwrap_or("Load the copy into the synth");
                back = add_primary(ui, wait.is_none(), "Bring it back", &p, tip).clicked();
                dismiss = ui
                    .button("Dismiss")
                    .on_hover_text("Leave the sound that is there now (Esc)")
                    .clicked();
            },
        );
    });
    if back {
        app.bring_back();
        return false;
    }
    if dismiss || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.recovered.remove(0);
        return false;
    }
    true
}

// ───────────────────────────── Preferences ─────────────────────────────

/// Preferences' sections, listed down its left side.
const SECTIONS: [&str; 4] = ["Audition", "Controls", "Appearance", "Help"];
/// The height kept for a section, so the dialog keeps its size between them. Less in a
/// window too low for it, where Appearance scrolls.
const SECTION_HEIGHT: f32 = 610.0;

fn preferences(ctx: &egui::Context, app: &mut App, state: &mut PreferencesState) -> bool {
    let p = app.palette;
    let mut audition = app.settings.audition;
    let mut follow_list = app.settings.follow_list;
    let mut smooth_knobs = app.settings.smooth_knobs;
    let mut thickness = app.settings.cable_thickness;
    let mut hover_help = app.settings.hover_help;
    // The one shown last is shown again.
    let id = Id::unique("preferences section");
    let mut section: usize = state
        .open_at
        .take()
        .or_else(|| ctx.data(|d| d.get_temp(id)))
        .unwrap_or_default();
    // What the dialog needs around a section: its title, buttons and margins.
    let height = (ctx.content_rect().height() - 170.0).clamp(240.0, SECTION_HEIGHT);
    let mut done = false;
    let (_, close) = modal(ctx, &p, "Preferences", 1016.0, |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            section_list(ui, &mut section, height, &p);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                ui.set_min_height(height);
                ui.spacing_mut().item_spacing.x = 8.0;
                match SECTIONS.get(section) {
                    Some(&"Controls") => {
                        controls_preferences(ui, &mut smooth_knobs, &mut thickness)
                    }
                    Some(&"Appearance") => {
                        egui::ScrollArea::vertical()
                            .id_salt("appearance")
                            .max_height(height)
                            .show(ui, |ui| {
                                appearance_preferences(ui, app, &mut state.appearance)
                            });
                    }
                    Some(&"Help") => help_preferences(ui, &mut hover_help, &p),
                    _ => audition_preferences(ui, &mut audition, &mut follow_list, &p),
                }
            });
        });
        buttons(
            ui,
            |_| {},
            |ui| {
                done = ui
                    .add(button("Close", true, &p))
                    .on_hover_text("Close (Esc)")
                    .clicked();
            },
        );
    });
    ctx.data_mut(|d| d.insert_temp(id, section));
    // A name being typed for a theme is dropped with its section.
    if SECTIONS.get(section) != Some(&"Appearance") {
        state.appearance.save_name = None;
    }
    // Esc then closes that name first, not the dialog.
    let naming = state.appearance.save_name.is_some();
    // Saved at once, as each choice is made.
    if audition != app.settings.audition {
        app.update_settings(|s| s.audition = audition);
    }
    if follow_list != app.settings.follow_list {
        app.update_settings(|s| s.follow_list = follow_list);
    }
    if smooth_knobs != app.settings.smooth_knobs {
        app.update_settings(|s| s.smooth_knobs = smooth_knobs);
    }
    if thickness != app.settings.cable_thickness {
        app.update_settings(|s| s.cable_thickness = thickness);
    }
    if hover_help != app.settings.hover_help {
        app.update_settings(|s| s.hover_help = hover_help);
        style::hover_help(ctx, hover_help);
    }
    !(done || (close && !naming))
}

/// The sections' names, the one shown marked, with a line to their right.
fn section_list(ui: &mut Ui, section: &mut usize, height: f32, p: &Palette) {
    let (column, _) = ui.allocate_exact_size(Vec2::new(140.0, height), Sense::hover());
    ui.painter().vline(
        column.right() - 0.5,
        column.y_range(),
        Stroke::new(1.0, p.border),
    );
    for (i, name) in SECTIONS.into_iter().enumerate() {
        let min = column.min + Vec2::new(0.0, i as f32 * 34.0);
        let rect = Rect::from_min_size(min, Vec2::new(128.0, 32.0));
        let response = ui.interact(rect, Id::unique(("preferences", i)), Sense::click());
        if response.clicked() {
            *section = i;
        }
        let current = *section == i;
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, current, name));
        if current {
            let fill = p.accent.gamma_multiply(0.22);
            ui.painter().rect_filled(rect, 5.0, fill);
        } else if response.hovered() || response.has_focus() {
            ui.painter().rect_filled(rect, 5.0, p.hover);
        }
        let font = if current {
            style::bold(style::BODY)
        } else {
            egui::FontId::proportional(style::BODY)
        };
        let at = rect.left_center() + Vec2::new(11.0, 0.0);
        ui.painter()
            .text(at, Align2::LEFT_CENTER, name, font, p.text);
    }
}

fn audition_preferences(
    ui: &mut Ui,
    audition: &mut crate::settings::Audition,
    follow_list: &mut bool,
    p: &Palette,
) {
    ui.add(egui::Label::new(style::muted(
        "Auditioning (double-click or Space) loads a patch into the synth's edit buffer without storing it.",
        p,
    )).wrap());
    ui.checkbox(
        &mut audition.on_move,
        "Audition each patch as you move with the arrow keys",
    );
    ui.checkbox(
        follow_list,
        "Select a patch on the synth when you pick it in the Prophet 12 pane",
    )
    .on_hover_text(
        "With a click or the arrow keys, which then don't audition there. The app asks first if \
         the sound being edited has unsaved changes. Needs MIDI Program Change on in the synth's \
         Global settings.",
    );
    ui.checkbox(
        &mut audition.play_note,
        "Play a note after loading the patch",
    )
    .on_hover_text(
        "The note stops early when you audition another patch or the app reads or writes.",
    );
    ui.add_enabled_ui(audition.play_note, |ui| {
        egui::Grid::new("audition")
            .num_columns(2)
            .spacing([16.0, 8.0])
            .show(ui, |ui| {
                ui.label("Note");
                // C1 to C6: the Prophet 12 keyboard's range is C1-C6 without transposing.
                let note_label = |n: u8| {
                    format!(
                        "{}{}",
                        plan::note_name(n),
                        if n == 60 { " (middle C)" } else { "" }
                    )
                };
                egui::ComboBox::from_id_salt("note")
                    .selected_text(note_label(audition.note))
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for n in 36..=96 {
                            ui.selectable_value(&mut audition.note, n, note_label(n));
                        }
                    });
                ui.end_row();
                ui.label("Length");
                egui::ComboBox::from_id_salt("length")
                    .selected_text(format!("{} s", f32::from(audition.length_ms) / 1000.0))
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for ms in [250u16, 500, 1000, 2000, 4000] {
                            ui.selectable_value(
                                &mut audition.length_ms,
                                ms,
                                format!("{} s", f32::from(ms) / 1000.0),
                            );
                        }
                    });
                ui.end_row();
                let tip = "Automatic reads the channel from the Prophet 12's Global settings each time, and uses channel 1 when the synth is set to All.";
                ui.label("MIDI channel").on_hover_text(tip);
                let channel_label = |c: u8| {
                    if c == 0 {
                        "Same as the synth (automatic)".to_string()
                    } else {
                        c.to_string()
                    }
                };
                egui::ComboBox::from_id_salt("channel")
                    .selected_text(channel_label(audition.channel))
                    .width(220.0)
                    .show_ui(ui, |ui| {
                        for c in 0..=16 {
                            ui.selectable_value(&mut audition.channel, c, channel_label(c));
                        }
                    })
                    .response
                    .on_hover_text(tip);
                ui.end_row();
            });
    });
}

fn help_preferences(ui: &mut Ui, hover_help: &mut bool, p: &Palette) {
    ui.checkbox(hover_help, "Show help when pointing at things");
    style::note(
        ui,
        "What a button or knob does, and why a greyed one is off. F1 opens the user guide.",
        p,
    );
}

fn controls_preferences(ui: &mut Ui, smooth_knobs: &mut bool, thickness: &mut f32) {
    ui.checkbox(
        smooth_knobs,
        "Move the knobs smoothly to a new sound's values",
    );
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        ui.label("Cable thickness");
        let percent = |t: f32| format!("{:.0} %", t * 100.0);
        egui::ComboBox::from_id_salt("cables")
            .selected_text(percent(*thickness))
            .width(220.0)
            .show_ui(ui, |ui| {
                for t in [1.0, 1.5, 2.0, 3.0] {
                    ui.selectable_value(thickness, t, percent(t));
                }
            });
    });
}

// ───────────────────────────── Restore points ─────────────────────────────

/// "10 Oct 2026, 20:32": day first and 24-hour.
fn when(time: &str) -> String {
    chrono::NaiveDateTime::parse_from_str(time, "%Y-%m-%d %H:%M:%S")
        .map(|t| t.format("%-d %b %Y, %H:%M").to_string())
        .unwrap_or_else(|_| time.to_string())
}

/// "U1:03–U1:07" for a run of slots in one bank, otherwise the first few.
fn point_summary(point: &RestorePoint) -> String {
    let slots: Vec<&str> = point.slots.iter().map(|s| s.location.as_str()).collect();
    if slots.len() == 1 {
        return slots[0].to_string();
    }
    let same_bank = slots.iter().all(|s| s[..2] == slots[0][..2]);
    let numbers: Vec<u32> = slots.iter().map(|s| s[3..].parse().unwrap_or(0)).collect();
    let consecutive = numbers.windows(2).all(|w| w[1] == w[0] + 1);
    if same_bank && consecutive {
        format!("{}–{}", slots[0], slots[slots.len() - 1])
    } else if slots.len() <= 3 {
        slots.join(", ")
    } else {
        format!("{} and {} more", slots[..2].join(", "), slots.len() - 2)
    }
}

fn restore(ctx: &egui::Context, app: &mut App, state: &mut RestoreState) -> bool {
    let p = app.palette;
    let mut done = false;
    let mut act: Option<(&str, RestorePoint)> = None;
    let (_, close) = modal(ctx, &p, "Restore points", 860.0, |ui| {
        ui.add(egui::Label::new(style::muted(
            "Before every change on the synth, the slots about to change are saved here. Restoring writes them back, with the usual backup and verification, so a restore can be undone too.",
            &p,
        )).wrap());
        if let Some(e) = &state.error {
            style::problem(ui, e, &p);
        }
        match &state.points {
            Err(e) => style::problem(ui, e, &p),
            Ok(points) if points.is_empty() => {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| {
                    ui.label(style::muted(
                        "No restore points yet. One is made before every write, rename, initialize or Layer B copy.",
                        &p,
                    ));
                });
                ui.add_space(24.0);
            }
            Ok(points) => {
                let height = ctx.content_rect().height() * 0.48;
                let width = ui.available_width();
                let list_width = (width * 0.4).max(220.0);
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    ui.allocate_ui_with_layout(
                        Vec2::new(list_width, height),
                        Layout::top_down(Align::Min),
                        |ui| {
                            style::list_frame(&p).inner_margin(4).show(ui, |ui| {
                                ui.set_min_size(Vec2::new(list_width - 10.0, height - 10.0));
                                egui::ScrollArea::vertical()
                                    .id_salt("points")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        for point in points {
                                            let chosen = state.chosen.as_deref()
                                                == Some(point.path.as_str());
                                            let (rect, response) = ui.allocate_exact_size(
                                                Vec2::new(ui.available_width(), 42.0),
                                                Sense::click(),
                                            );
                                            let (fill, colour) = if chosen {
                                                (p.accent, p.on_accent)
                                            } else if response.hovered() {
                                                (p.hover, p.text)
                                            } else {
                                                (Color32::TRANSPARENT, p.text)
                                            };
                                            ui.painter().rect_filled(rect, 5.0, fill);
                                            ui.painter().text(
                                                rect.left_top() + Vec2::new(10.0, 5.0),
                                                Align2::LEFT_TOP,
                                                when(&point.time),
                                                style::bold(style::BODY),
                                                colour,
                                            );
                                            ui.painter().text(
                                                rect.left_top() + Vec2::new(10.0, 24.0),
                                                Align2::LEFT_TOP,
                                                format!(
                                                    "{}Before {} · {}",
                                                    if point.damaged { "Damaged · " } else { "" },
                                                    point.kind.to_lowercase(),
                                                    point_summary(point)
                                                ),
                                                style::body(style::SMALL),
                                                colour.gamma_multiply(0.85),
                                            );
                                            if response.clicked() {
                                                state.chosen = Some(point.path.clone());
                                                state.confirming_delete = None;
                                            }
                                        }
                                    });
                            });
                        },
                    );
                    if let Some(point) = points
                        .iter()
                        .find(|pt| Some(&pt.path) == state.chosen.as_ref())
                    {
                        ui.vertical(|ui| {
                            ui.set_height(height);
                            ui.spacing_mut().item_spacing.y = 8.0;
                            let slots = &point.slots;
                            let count = plan::count(slots.len(), "slot", "slots");
                            let mut table_height = height - 80.0;
                            if point.damaged {
                                style::problem(
                                    ui,
                                    format!(
                                        "This file is damaged: only {count} can be read. Open it in the File pane to write back the patches you want.",
                                    ),
                                    &p,
                                );
                                table_height -= 48.0;
                            }
                            list_table(
                                ui,
                                &p,
                                Columns {
                                    id: "point-slots",
                                    widths: &[0.2, 0.4, 0.4],
                                    headings: &["Slot", "Saved", "On the synth now"],
                                },
                                slots.len(),
                                table_height,
                                |ui, i, w| {
                                    let slot = &slots[i];
                                    let now = app
                                        .synth_patches
                                        .get(&slot.location)
                                        .map(|x| x.name.clone());
                                    cell(ui, w[0], mono(&slot.location, &p));
                                    cell(ui, w[1], table_text(&slot.name));
                                    let text = match &now {
                                        None => style::muted("not read", &p),
                                        Some(n) if *n == slot.name => style::muted("same name", &p),
                                        Some(n) => RichText::new(n),
                                    };
                                    cell(ui, w[2], text.size(style::TABLE));
                                },
                            );
                            ui.with_layout(Layout::right_to_left(Align::Max), |ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let wait = waiting(app);
                                let tip = if point.damaged {
                                    "This restore point is damaged".into()
                                } else if let Some(wait) = &wait {
                                    wait.clone()
                                } else if app.connected {
                                    format!("Write these {count} back to the synth")
                                } else {
                                    "Connect to the Prophet 12 first".into()
                                };
                                let ready = app.connected && !point.damaged && wait.is_none();
                                if add_button(
                                    ui,
                                    ready,
                                    button(format!("Restore {count}"), ready, &p),
                                    &tip,
                                )
                                .clicked()
                                {
                                    act = Some(("restore", point.clone()));
                                }
                                let tip = wait.as_deref().unwrap_or(
                                    "Open it in the File pane, to restore only some patches",
                                );
                                if add_button(
                                    ui,
                                    wait.is_none(),
                                    egui::Button::new("Open in File pane"),
                                    tip,
                                )
                                .clicked()
                                {
                                    act = Some(("open", point.clone()));
                                }
                                if ui
                                    .button("Show in folder")
                                    .on_hover_text(&point.path)
                                    .clicked()
                                {
                                    act = Some(("folder", point.clone()));
                                }
                                let delete = if state.confirming_delete.as_deref()
                                    == Some(point.path.as_str())
                                {
                                    "Click again to delete"
                                } else {
                                    "Delete"
                                };
                                if ui
                                    .button(delete)
                                    .on_hover_text("Delete this restore point's file")
                                    .clicked()
                                {
                                    act = Some(("delete", point.clone()));
                                }
                            });
                        });
                    }
                });
            }
        }
        buttons(
            ui,
            |_| {},
            |ui| {
                done = ui.button("Close").on_hover_text("Close (Esc)").clicked();
            },
        );
    });
    match act {
        Some(("restore", point)) => {
            app.restore_from(
                point.path.clone(),
                format!("Restore point of {}", point.time),
            );
            return false;
        }
        Some(("open", point)) => {
            app.unless_unsaved(Pending::OpenPath(point.path));
            return false;
        }
        Some(("folder", point)) => {
            if let Some(dir) = std::path::Path::new(&point.path).parent() {
                open_link(app, &dir.display().to_string());
            }
        }
        Some(("delete", point)) => {
            if state.confirming_delete.as_deref() != Some(point.path.as_str()) {
                state.confirming_delete = Some(point.path);
            } else {
                state.confirming_delete = None;
                match crate::backend::delete_restore_point(&point.path) {
                    Ok(()) => {
                        let Dialog::Restore(fresh) = Dialog::restore() else {
                            unreachable!()
                        };
                        let chosen = state.chosen.clone().filter(|c| *c != point.path);
                        *state = fresh;
                        if chosen.is_some() {
                            state.chosen = chosen;
                        }
                    }
                    Err(e) => state.error = Some(e),
                }
            }
        }
        _ => {}
    }
    !(done || close)
}

// ───────────────────────────── Bank sheet ─────────────────────────────

fn bank_sheet(ctx: &egui::Context, app: &mut App, state: &mut SheetState) -> bool {
    let p = app.palette;
    let read = app.read_banks();
    let file = (!app.file_patches.is_empty()).then(|| {
        (
            app.file_name().unwrap_or_else(|| "New list".into()),
            app.file_patches.len(),
        )
    });
    let wait = waiting(app);
    let problem = if let Some(wait) = &wait {
        Some(wait.as_str())
    } else if !state.from_synth {
        file.is_none().then_some("The File pane is empty.")
    } else if read.is_empty() {
        Some("Read a bank from the Prophet 12 first.")
    } else if state.chosen.is_empty() {
        Some("Choose at least one bank.")
    } else {
        None
    };
    let mut export = enter_pressed(ctx) && problem.is_none();
    let mut cancel = false;
    let (_, close) = modal(ctx, &p, "Export bank sheet", 520.0, |ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(RichText::new("Patches").font(style::bold(style::BODY)));
        ui.radio_value(&mut state.from_synth, true, "Prophet 12 banks");
        ui.horizontal_wrapped(|ui| {
            ui.add_space(24.0);
            ui.spacing_mut().item_spacing.x = 14.0;
            for bank in ALL_BANKS {
                let is_read = read.contains(&bank);
                let mut on = state.chosen.contains(&bank);
                let tip = if is_read {
                    format!("The {PROGRAMS_PER_BANK} programs of {bank}")
                } else {
                    format!("Read {bank} first")
                };
                let response = ui
                    .add_enabled(
                        state.from_synth && is_read,
                        egui::Checkbox::new(
                            &mut on,
                            RichText::new(bank).font(style::mono(style::BODY)),
                        ),
                    )
                    .on_hover_text(&tip)
                    .on_disabled_hover_text(&tip);
                if response.changed() {
                    state.chosen.retain(|b| *b != bank);
                    if on {
                        state.chosen.push(bank);
                    }
                }
            }
        });
        let label = match &file {
            Some((name, n)) => format!(
                "The list in the File pane: {name}, {}",
                plan::count(*n, "patch", "patches")
            ),
            None => "The list in the File pane".into(),
        };
        ui.add_enabled_ui(file.is_some(), |ui| {
            ui.radio_value(&mut state.from_synth, false, label)
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Format").font(style::bold(style::BODY)));
        ui.radio_value(&mut state.pdf, true, "PDF, to print")
            .on_hover_text(
                "A4 pages to print: one bank per page, with slot, name, Layer B and favourites",
            );
        ui.radio_value(&mut state.pdf, false, "CSV, for a spreadsheet")
            .on_hover_text("For a spreadsheet: slot, name, Layer B, favourite and tags");
        if let Some(problem) = problem {
            style::problem(ui, problem, &p);
        }
        buttons(
            ui,
            |_| {},
            |ui| {
                if add_button(
                    ui,
                    problem.is_none(),
                    button("Export…", true, &p),
                    "Choose where to save it (Enter)",
                )
                .clicked()
                {
                    export = true;
                }
                cancel = ui
                    .button("Cancel")
                    .on_hover_text("Close without exporting (Esc)")
                    .clicked();
            },
        );
    });
    if export && problem.is_none() {
        let banks = ALL_BANKS
            .iter()
            .filter(|b| state.chosen.contains(b))
            .map(|b| b.to_string())
            .collect();
        app.export_sheet(SheetChoice {
            from_synth: state.from_synth,
            banks,
            pdf: state.pdf,
        });
        return false;
    }
    !(cancel || close)
}

// ───────────────────────────── Writing and renaming ─────────────────────────────

fn write(ctx: &egui::Context, app: &mut App, state: &mut WriteState) -> bool {
    let p = app.palette;
    let start = plan::slot(state.bank, state.program as usize);
    let plan: Vec<(&Patch, Option<String>)> = state
        .patches
        .iter()
        .enumerate()
        .map(|(i, patch)| {
            let target = if state.keep {
                patch.location.clone()
            } else {
                plan::offset_slot(&start, i)
            };
            (patch, target)
        })
        .collect();
    let problem = if let Some(wait) = waiting(app) {
        Some(wait)
    } else if !state.keep && !(1..=99).contains(&state.program) {
        Some("Program must be 1–99.".to_string())
    } else if plan.iter().any(|(_, t)| t.is_none()) {
        Some(format!("Not enough slots after {start}."))
    } else if plan
        .iter()
        .any(|(_, t)| !t.as_deref().is_some_and(plan::is_user_slot))
    {
        Some("Factory banks are read-only.".to_string())
    } else {
        None
    };
    let mut confirm = false;
    let mut cancel = false;
    let title = format!(
        "Write {} to the Prophet 12",
        plan::count(state.patches.len(), "patch", "patches")
    );
    let (_, close) = modal(ctx, &p, &title, 640.0, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let tip = if state.can_keep {
                "Write each patch back to the slot it was saved from"
            } else {
                "Only possible when every patch comes from a User slot"
            };
            ui.add_enabled(
                state.can_keep,
                egui::RadioButton::new(state.keep, "Original locations"),
            )
            .on_hover_text(tip)
            .on_disabled_hover_text(tip)
            .clicked()
            .then(|| state.keep = true);
            if ui
                .radio(!state.keep, "Consecutive slots starting at")
                .on_hover_text(
                    "Write the patches one after another, starting at the slot chosen here",
                )
                .clicked()
            {
                state.keep = false;
            }
            ui.add_enabled_ui(!state.keep, |ui| {
                egui::ComboBox::from_id_salt("write-bank")
                    .selected_text(state.bank)
                    .width(64.0)
                    .show_ui(ui, |ui| {
                        for b in USER_BANKS {
                            ui.selectable_value(&mut state.bank, b, b);
                        }
                    })
                    .response
                    .on_hover_text("User bank to write to");
                ui.add(
                    egui::DragValue::new(&mut state.program)
                        .range(1..=99)
                        .speed(0.2),
                )
                .on_hover_text("Program number (1–99) for the first patch");
            });
        });
        let rows = plan.len();
        list_table(
            ui,
            &p,
            Columns {
                id: "write-plan",
                widths: &[0.4, 30.0, 70.0, 0.6],
                headings: &["Patch", "", "Slot", "Replaces"],
            },
            rows,
            260.0,
            |ui, i, w| {
                let (patch, target) = &plan[i];
                cell(ui, w[0], table_text(&patch.name));
                cell(ui, w[1], style::muted("→", &p).size(style::TABLE));
                cell(
                    ui,
                    w[2],
                    RichText::new(target.as_deref().unwrap_or("—")).font(style::mono(style::TABLE)),
                );
                let replaces = target
                    .as_ref()
                    .map(|t| {
                        app.synth_patches
                            .get(t)
                            .map_or("not read yet".to_string(), |x| x.name.clone())
                    })
                    .unwrap_or_default();
                cell(ui, w[3], style::muted(replaces, &p).size(style::TABLE));
            },
        );
        style::note(
            ui,
            format!(
                "The current contents of these slots are read and saved to {} first. Each written patch is read back and checked.",
                app.backup_dir
            ),
            &p,
        );
        if let Some(problem) = &problem {
            style::problem(ui, problem, &p);
        }
        buttons(
            ui,
            |_| {},
            |ui| {
                let tip = problem
                    .as_deref()
                    .unwrap_or("Back up the target slots, write the patches and verify them");
                confirm = add_primary(ui, problem.is_none(), "Write", &p, tip).clicked();
                cancel = ui
                    .button("Cancel")
                    .on_hover_text("Close without writing anything (Esc)")
                    .clicked();
            },
        );
    });
    if confirm && problem.is_none() {
        let writes = plan
            .into_iter()
            .map(|(patch, target)| (patch.id, target.unwrap_or_default()))
            .collect();
        app.confirm_write(writes);
        return false;
    }
    !(cancel || close)
}

fn rename(ctx: &egui::Context, app: &mut App, state: &mut RenameState) -> bool {
    let p = app.palette;
    let on_synth = state.pane == Pane::Synth;
    // A name that is left as it is isn't written, whatever it holds.
    let problems: Vec<Option<String>> = state
        .patches
        .iter()
        .zip(&state.names)
        .map(|(patch, name)| plan::name_problem(name).filter(|_| patch.name != *name))
        .collect();
    let changed = state
        .patches
        .iter()
        .zip(&state.names)
        .filter(|(patch, name)| patch.name != **name)
        .count();
    let invalid = problems.iter().any(Option::is_some);
    let wait = waiting(app);
    let ready = !invalid && changed > 0 && wait.is_none();
    let mut confirm = false;
    let mut cancel = false;
    let title = state.title.clone();
    let (_, close) = modal(ctx, &p, &title, 640.0, |ui| {
        let rows = state.patches.len();
        let focus_first = !state.focused;
        list_table(
            ui,
            &p,
            Columns {
                id: "rename",
                widths: &[70.0, 0.45, 0.55],
                headings: &["Slot", "Current name", "New name"],
            },
            rows,
            300.0,
            |ui, i, w| {
                let patch = &state.patches[i];
                cell(
                    ui,
                    w[0],
                    mono(patch.location.as_deref().unwrap_or("edit"), &p),
                );
                cell(ui, w[1], style::muted(&patch.name, &p).size(style::TABLE));
                ui.allocate_ui_with_layout(
                    Vec2::new(w[2], 24.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.add_space(10.0);
                        let bad = problems[i].is_some();
                        let unchanged = state.names[i] == patch.name;
                        let mut edit = egui::TextEdit::singleline(&mut state.names[i])
                            .char_limit(MAX_NAME_LENGTH)
                            .font(style::mono(style::TABLE))
                            .desired_width(w[2] - 20.0)
                            .margin(Margin::symmetric(6, 2));
                        if unchanged {
                            edit = edit.text_color(p.muted);
                        }
                        let response = ui
                            .scope(|ui| {
                                if bad {
                                    let v = &mut ui.visuals_mut().widgets;
                                    v.inactive.bg_stroke = Stroke::new(1.0, p.danger);
                                    v.hovered.bg_stroke = Stroke::new(1.0, p.danger);
                                    v.active.bg_stroke = Stroke::new(1.0, p.danger);
                                    ui.visuals_mut().selection.stroke = Stroke::new(1.0, p.danger);
                                }
                                ui.add(edit)
                            })
                            .inner;
                        let tip = problems[i].clone().unwrap_or_else(|| {
                    format!("Up to {MAX_NAME_LENGTH} characters. Not allowed: * / : < > ? \\ | ~")
                });
                        let response = response.on_hover_text(tip);
                        if !bad {
                            style::focus_ring(ui, &response, &p);
                        }
                        if i == 0 && focus_first {
                            response.request_focus();
                            if let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), response.id) {
                                let end = egui::text::CCursor::new(state.names[0].chars().count());
                                s.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                    egui::text::CCursor::new(0),
                                    end,
                                )));
                                s.store(ui.ctx(), response.id);
                            }
                        }
                        if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            confirm = true;
                        }
                    },
                );
            },
        );
        state.focused = true;
        if on_synth {
            style::note(
                ui,
                format!(
                    "Each slot is read again from the synth and only its name is changed, so nothing else in the patch is touched. The current contents are saved to {} first, and every renamed patch is read back and checked.",
                    app.backup_dir
                ),
                &p,
            );
        } else {
            paragraph(
                ui,
                "This renames the patches in this list only. Use **Save selected…** to save them to a file, or write them to the synth.",
                style::SMALL,
                p.muted,
            );
        }
        if let Some(problem) = wait.as_ref().or(problems.iter().flatten().next()) {
            style::problem(ui, problem, &p);
        }
        buttons(
            ui,
            |_| {},
            |ui| {
                let label = if changed == 0 {
                    "Rename".to_string()
                } else if on_synth {
                    format!("Rename {changed} on synth")
                } else {
                    format!("Rename {changed}")
                };
                let tip = if let Some(wait) = &wait {
                    wait.as_str()
                } else if invalid {
                    "Fix the highlighted names first"
                } else if changed == 0 {
                    "No names have been changed"
                } else if on_synth {
                    "Back up the slots, store the new names on the synth and verify them (Enter)"
                } else {
                    "Apply the new names (Enter)"
                };
                if add_primary(ui, ready, label, &p, tip).clicked() {
                    confirm = true;
                }
                cancel = ui
                    .button("Cancel")
                    .on_hover_text("Close without renaming anything (Esc)")
                    .clicked();
            },
        );
    });
    if confirm && ready {
        let renames = state
            .patches
            .iter()
            .zip(&state.names)
            .filter(|(patch, name)| patch.name != **name)
            .map(|(patch, name)| (patch.id, name.clone()))
            .collect();
        app.confirm_rename(state.pane, renames);
        return false;
    }
    !(cancel || close)
}

fn init(ctx: &egui::Context, app: &mut App, state: &mut InitState) -> bool {
    let p = app.palette;
    if let Some(rx) = &state.capturing
        && let Ok(result) = rx.try_recv()
    {
        state.capturing = None;
        match result {
            Ok(name) => {
                state.captured = Some(name);
                state.capture_step = false;
                // Opened for the sound being edited rather than for slots:
                // there is nothing more to confirm.
                if state.locations.is_empty() {
                    app.replace_now(Replace::Initialize);
                    return false;
                }
            }
            Err(e) => state.error = Some(e),
        }
    }
    let count = plan::count(state.locations.len(), "slot", "slots");
    let mut confirm = false;
    let mut cancel = false;
    let mut capture = false;
    let mut recapture = false;
    let title = if state.locations.is_empty() {
        "Initialize the sound".to_string()
    } else {
        format!("Initialize {count}")
    };
    let (_, close) = modal(ctx, &p, &title, 640.0, |ui| {
        if state.capture_step {
            paragraph(
                ui,
                "Initializing uses the Prophet 12's own **Basic Patch** as a template. The app needs to read it from the synth once:",
                style::BODY,
                p.text,
            );
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for (n, step) in [
                    "On the Prophet 12, press **Global** and go to **23 Basic Patch**.",
                    "Press **Write Now** (soft key 1). This loads the Basic Patch into the edit buffer and replaces any unsaved edits on the synth. Nothing is stored.",
                    "Click **Capture template** below.",
                ]
                .iter()
                .enumerate()
                {
                    ui.horizontal_top(|ui| {
                        ui.add_space(8.0);
                        ui.label(format!("{}.", n + 1));
                        paragraph(ui, step, style::BODY, p.text);
                    });
                }
            });
            style::note(
                ui,
                "The template is kept by the app, so this is only needed once.",
                &p,
            );
        } else {
            if let Some(name) = &state.captured {
                ui.label(
                    RichText::new(format!(
                        "Captured the Basic Patch (“{name}”) as the init template."
                    ))
                    .color(p.ok),
                );
            }
            paragraph(
                ui,
                "These slots will be overwritten with the Basic Patch, named **Init Patch**:",
                style::BODY,
                p.text,
            );
            let rows = state.locations.len();
            let height = ctx.content_rect().height() * 0.4;
            list_table(
                ui,
                &p,
                Columns {
                    id: "init",
                    widths: &[70.0, 1.0],
                    headings: &["Slot", "Replaces"],
                },
                rows,
                height,
                |ui, i, w| {
                    let location = &state.locations[i];
                    cell(
                        ui,
                        w[0],
                        RichText::new(location).font(style::mono(style::TABLE)),
                    );
                    let name = app
                        .synth_patches
                        .get(location)
                        .map_or("not read yet".to_string(), |x| x.name.clone());
                    cell(ui, w[1], style::muted(name, &p).size(style::TABLE));
                },
            );
            style::note(
                ui,
                format!(
                    "The current contents are saved to {} first, and every slot is read back and checked.",
                    app.backup_dir
                ),
                &p,
            );
        }
        if let Some(e) = &state.error {
            style::problem(ui, e, &p);
        }
        buttons(
            ui,
            |ui| {
                if !state.capture_step
                    && state.captured.is_none()
                    && ui
                        .button("Recapture template…")
                        .on_hover_text(
                            "Read the Basic Patch from the synth again, e.g. after an OS update",
                        )
                        .clicked()
                {
                    recapture = true;
                }
            },
            |ui| {
                if state.capture_step {
                    let label = if state.capturing.is_some() {
                        "Capturing…"
                    } else {
                        "Capture template"
                    };
                    capture = add_button(
                        ui,
                        state.capturing.is_none(),
                        button(label, true, &p),
                        "Read the synth's edit buffer and keep it as the init template",
                    )
                    .clicked();
                } else {
                    let wait = waiting(app);
                    confirm = add_button(
                        ui,
                        wait.is_none(),
                        button(format!("Initialize {count}"), wait.is_none(), &p),
                        wait.as_deref().unwrap_or(
                            "Back up these slots, write the Init Patch to them and verify",
                        ),
                    )
                    .clicked();
                }
                cancel = ui
                    .button("Cancel")
                    .on_hover_text("Close without changing anything (Esc)")
                    .clicked();
            },
        );
    });
    if recapture {
        state.capture_step = true;
        state.error = None;
    }
    if capture && state.capturing.is_none() {
        state.error = None;
        let (tx, rx) = mpsc::channel();
        let backend = Arc::clone(&app.backend);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(backend.capture_init_template());
            ctx.request_repaint();
        });
        state.capturing = Some(rx);
    }
    if confirm {
        app.confirm_init(state.locations.clone());
        return false;
    }
    !(cancel || close)
}

fn layer_b(ctx: &egui::Context, app: &mut App, source: &Patch, target: &str) -> bool {
    let p = app.palette;
    let current = app.synth_patches.get(target).cloned();
    let mut confirm = false;
    let mut cancel = false;
    let (_, close) = modal(
        ctx,
        &p,
        &format!("Copy into Layer B of {target}"),
        560.0,
        |ui| {
            egui::Grid::new("layer-b")
                .num_columns(3)
                .spacing([16.0, 8.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Layer A").font(style::bold(style::TABLE)));
                    ui.label(table_text(
                        current.as_ref().map_or("not read yet", |c| c.name.as_str()),
                    ));
                    ui.label(style::muted("kept as it is", &p).size(style::TABLE));
                    ui.end_row();
                    ui.label(RichText::new("Layer B").font(style::bold(style::TABLE)));
                    ui.horizontal(|ui| {
                        if let Some(c) = &current {
                            ui.label(
                                style::muted(&c.layer_b, &p)
                                    .size(style::TABLE)
                                    .strikethrough(),
                            );
                            ui.label(table_text("→"));
                        }
                        ui.label(RichText::new(&source.name).font(style::bold(style::TABLE)));
                    });
                    ui.label(
                        style::muted(
                            format!(
                                "sound and name from {}",
                                source.location.as_deref().unwrap_or("the file")
                            ),
                            &p,
                        )
                        .size(style::TABLE),
                    );
                    ui.end_row();
                });
            paragraph(
                ui,
                "This does the same as the synth's **Layers → Copy A -> B**, but from another patch. Layer B is only heard when the program is set to **Split** or **Stack**; otherwise press **Edit Layer B** on the synth to hear it.",
                style::SMALL,
                p.muted,
            );
            style::note(
                ui,
                format!(
                    "The slot is read again first so its Layer A stays exactly as it is on the synth. Its current contents are saved to {}, and the result is read back and checked.",
                    app.backup_dir
                ),
                &p,
            );
            buttons(
                ui,
                |_| {},
                |ui| {
                    let wait = waiting(app);
                    let tip = wait.clone().unwrap_or_else(|| {
                        format!("Back up {target}, write the new Layer B and verify it")
                    });
                    confirm = add_button(
                        ui,
                        wait.is_none(),
                        button("Copy into Layer B", wait.is_none(), &p),
                        &tip,
                    )
                    .clicked();
                    cancel = ui
                        .button("Cancel")
                        .on_hover_text("Close without changing anything (Esc)")
                        .clicked();
                },
            );
        },
    );
    if confirm {
        app.confirm_layer_copy(source.clone(), target.to_string());
        return false;
    }
    !(cancel || close)
}

fn rearrange(ctx: &egui::Context, app: &mut App, state: &mut RearrangeState) -> bool {
    let p = app.palette;
    let name = |location: &str| {
        app.synth_patches
            .get(location)
            .map_or("not read yet".to_string(), |x| x.name.clone())
    };
    let pairs = match state.mode {
        Rearrange::Swap => &state.swap,
        Rearrange::Move => &state.moves,
    };
    let problem = pairs.as_ref().err().cloned();
    let wait = waiting(app);
    let ready = problem.is_none() && wait.is_none();
    let mut confirm = enter_pressed(ctx);
    let mut cancel = false;
    let (_, close) = modal(ctx, &p, "Rearrange on the Prophet 12", 600.0, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let target = &state.target;
            let swap_tip = format!("The dragged patches and the ones in the slots from {target} on trade places");
            if ui
                .add_enabled(state.swap.is_ok(), egui::RadioButton::new(state.mode == Rearrange::Swap, "Swap"))
                .on_hover_text(&swap_tip)
                .on_disabled_hover_text(&swap_tip)
                .clicked()
            {
                state.mode = Rearrange::Swap;
            }
            let move_tip = format!(
                "Put the dragged patches at {target}; the patches in between move up or down to close the gap"
            );
            if ui
                .add_enabled(state.moves.is_ok(), egui::RadioButton::new(state.mode == Rearrange::Move, "Move and shift"))
                .on_hover_text(&move_tip)
                .on_disabled_hover_text(&move_tip)
                .clicked()
            {
                state.mode = Rearrange::Move;
            }
        });
        let height = ctx.content_rect().height() * 0.4;
        match (&problem, state.mode) {
            (Some(problem), _) => style::problem(ui, problem, &p),
            (None, Rearrange::Swap) => {
                let swap = state.swap.as_ref().expect("no problem");
                ui.label(if swap.len() == 1 {
                    "Swap these two patches on the synth?".to_string()
                } else {
                    format!("Swap {} pairs of patches on the synth?", swap.len())
                });
                list_table(
                    ui,
                    &p,
                    Columns {
                        id: "swap",
                        widths: &[70.0, 0.5, 36.0, 70.0, 0.5],
                        headings: &[],
                    },
                    swap.len(),
                    height,
                    |ui, i, w| {
                        let (a, b) = &swap[i];
                        cell(ui, w[0], mono(a, &p));
                        cell(ui, w[1], table_text(name(a)));
                        cell(ui, w[2], RichText::new("⇄").color(p.accent).size(16.0));
                        cell(ui, w[3], mono(b, &p));
                        cell(ui, w[4], table_text(name(b)));
                    },
                );
            }
            (None, Rearrange::Move) => {
                let moves = state.moves.as_ref().expect("no problem");
                let patches = if state.sources.len() == 1 {
                    "this patch".to_string()
                } else {
                    format!("{} patches", state.sources.len())
                };
                let shifted = moves.len() - state.sources.len();
                let shift = match shifted {
                    0 => String::new(),
                    1 => ", shifting one other patch to close the gap".into(),
                    n => format!(", shifting {n} others to close the gap"),
                };
                ui.label(format!("Move {patches} to {}{shift}?", state.target));
                list_table(
                    ui,
                    &p,
                    Columns {
                        id: "move",
                        widths: &[70.0, 1.0, 70.0],
                        headings: &["Slot", "Gets", "From"],
                    },
                    moves.len(),
                    height,
                    |ui, i, w| {
                        let (from, to) = &moves[i];
                        let dragged = state.sources.contains(from);
                        cell(ui, w[0], mono(to, &p));
                        let gets = table_text(name(from));
                        cell(ui, w[1], if dragged { gets.color(p.accent) } else { gets });
                        cell(ui, w[2], mono(from, &p));
                    },
                );
            }
        }
        if problem.is_none() {
            let slots = match (state.mode, pairs) {
                (Rearrange::Swap, Ok(pairs)) => pairs.len() * 2,
                (_, Ok(pairs)) => pairs.len(),
                _ => 0,
            };
            style::note(
                ui,
                format!(
                    "{slots} slots are rewritten, which takes {}. They are read first and kept as a restore point, and every slot is read back and checked afterwards. Undo (Ctrl+Z) puts them back. Hold Ctrl while dropping to copy instead.",
                    plan::duration(slots)
                ),
                &p,
            );
        }
        if let Some(wait) = &wait {
            style::problem(ui, wait, &p);
        }
        buttons(
            ui,
            |_| {},
            |ui| {
                let label = if state.mode == Rearrange::Swap {
                    "Swap"
                } else {
                    "Move"
                };
                if add_button(
                    ui,
                    ready,
                    button(label, ready, &p),
                    "Back up, rearrange and verify (Enter)",
                )
                .clicked()
                {
                    confirm = true;
                }
                cancel = ui
                    .button("Cancel")
                    .on_hover_text("Close without changing anything (Esc)")
                    .clicked();
            },
        );
    });
    if confirm
        && wait.is_none()
        && let Ok(pairs) = pairs
    {
        app.confirm_rearrange(state.mode, pairs.clone());
        return false;
    }
    !(cancel || close)
}

fn renumber(ctx: &egui::Context, app: &mut App, state: &mut RenumberState) -> bool {
    let p = app.palette;
    let slots = plan::consecutive_user_slots(state.bank, state.start, state.patches.len());
    let wait = waiting(app);
    let mut confirm = false;
    let mut cancel = false;
    let title = format!(
        "Renumber {}",
        plan::count(state.patches.len(), "patch", "patches")
    );
    let (_, close) = modal(ctx, &p, &title, 480.0, |ui| {
        ui.add(
            egui::Label::new(format!(
                "Give {} consecutive User slots, in list order. Only the list changes; save it to keep the new numbers.",
                if state.selection_only { "the selected patches" } else { "every patch in the list" }
            ))
            .wrap(),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label("Start at");
            egui::ComboBox::from_id_salt("renumber-bank")
                .selected_text(state.bank)
                .width(64.0)
                .show_ui(ui, |ui| {
                    for b in USER_BANKS {
                        ui.selectable_value(&mut state.bank, b, b);
                    }
                });
            egui::ComboBox::from_id_salt("renumber-slot")
                .selected_text(format!("{:02}", state.start))
                .width(64.0)
                .show_ui(ui, |ui| {
                    for n in 1..=PROGRAMS_PER_BANK {
                        ui.selectable_value(&mut state.start, n, format!("{n:02}"));
                    }
                });
        });
        match &slots {
            Some(slots) => {
                let first = &slots[0];
                let last = &slots[slots.len() - 1];
                let range = if slots.len() == 1 {
                    first.clone()
                } else {
                    format!("{first} – {last}")
                };
                let next = if slots.len() > 1 && first[..2] != last[..2] {
                    ", continuing into the next bank"
                } else {
                    ""
                };
                ui.label(style::muted(format!("{range}{next}"), &p));
            }
            None => style::problem(
                ui,
                "That runs past U4:99. Start earlier, or renumber fewer patches.",
                &p,
            ),
        }
        if let Some(wait) = &wait {
            style::problem(ui, wait, &p);
        }
        buttons(
            ui,
            |_| {},
            |ui| {
                let ready = slots.is_some() && wait.is_none();
                confirm = ui
                    .add_enabled(ready, button("Renumber", ready, &p))
                    .clicked();
                cancel = ui
                    .button("Cancel")
                    .on_hover_text("Close without changing anything (Esc)")
                    .clicked();
            },
        );
    });
    if confirm
        && wait.is_none()
        && let Some(slots) = slots
    {
        let changes = state.patches.iter().map(|p| p.id).zip(slots).collect();
        app.confirm_renumber(changes);
        return false;
    }
    !(cancel || close)
}

// ───────────────────────────── Tags ─────────────────────────────

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

impl TagsState {
    fn add(&mut self, raw: &str) {
        let Some(tag) = clean_tag(raw) else { return };
        self.removed.retain(|r| !same(r, &tag));
        if !self.added.iter().any(|a| same(a, &tag)) {
            self.added.push(tag);
        }
        self.input.clear();
        self.focus = true;
    }

    fn remove(&mut self, tag: &str, counts: &[(String, usize)]) {
        self.added.retain(|a| !same(a, tag));
        if counts.iter().any(|(t, _)| same(t, tag)) && !self.removed.iter().any(|r| same(r, tag)) {
            self.removed.push(tag.to_string());
        }
    }
}

fn tags(ctx: &egui::Context, app: &mut App, state: &mut TagsState) -> bool {
    let p = app.palette;
    // How many of the patches have each tag now. Patches that sound the same count once.
    let mut sounds: Vec<&str> = Vec::new();
    for patch in &state.patches {
        if !sounds.contains(&patch.fingerprint.as_str()) {
            sounds.push(&patch.fingerprint);
        }
    }
    let sound_count = sounds.len();
    let mut counts: Vec<(String, usize)> = Vec::new();
    for fp in &sounds {
        for tag in app
            .tags
            .get(*fp)
            .map(|e| e.tags.clone())
            .unwrap_or_default()
        {
            match counts.iter_mut().find(|(t, _)| same(t, &tag)) {
                Some(seen) => seen.1 += 1,
                None => counts.push((tag, 1)),
            }
        }
    }
    // The tags shown: current ones not removed, then new ones, with how many patches will have each.
    let shown: Vec<(String, usize)> = counts
        .iter()
        .filter(|(t, _)| !state.removed.iter().any(|r| same(r, t)))
        .map(|(t, n)| {
            (
                t.clone(),
                if state.added.iter().any(|a| same(a, t)) {
                    sound_count
                } else {
                    *n
                },
            )
        })
        .chain(
            state
                .added
                .iter()
                .filter(|a| !counts.iter().any(|(t, _)| same(t, a)))
                .map(|a| (a.clone(), sound_count)),
        )
        .collect();
    let known = app.known_tags();
    let suggestions: Vec<String> = known
        .iter()
        .cloned()
        .chain(
            STARTER_TAGS
                .iter()
                .filter(|s| !known.iter().any(|k| same(k, s)))
                .map(|s| s.to_string()),
        )
        .filter(|s| !shown.iter().any(|(t, n)| same(t, s) && *n == sound_count))
        .take(24)
        .collect();

    let mut save = false;
    let mut cancel = false;
    let mut add: Option<String> = None;
    let mut remove: Option<String> = None;
    let title = if state.patches.len() == 1 {
        format!("Tags for “{}”", state.patches[0].name)
    } else {
        format!("Tags for {} patches", state.patches.len())
    };
    let (_, close) = modal(ctx, &p, &title, 520.0, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            ui.set_min_height(26.0);
            if shown.is_empty() {
                ui.label(style::muted("No tags yet.", &p));
            }
            for (tag, n) in &shown {
                let partial = *n < sound_count;
                egui::Frame::new()
                    .fill(p.surface_2)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(13)
                    .inner_margin(Margin {
                        left: 10,
                        right: 4,
                        top: 2,
                        bottom: 2,
                    })
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label(table_text(tag));
                        if partial {
                            ui.label(
                                style::muted(format!("{n}/{sound_count}"), &p).size(style::TINY),
                            )
                            .on_hover_text(format!("{n} of {sound_count} have this tag"));
                            if ui
                                .add(egui::Button::new(style::muted("+", &p)).frame(false))
                                .on_hover_text("Give all of them this tag")
                                .clicked()
                            {
                                add = Some(tag.clone());
                            }
                        }
                        if ui
                            .add(egui::Button::new(style::muted("×", &p)).frame(false))
                            .on_hover_text("Remove this tag")
                            .clicked()
                        {
                            remove = Some(tag.clone());
                        }
                    });
            }
        });
        let response = ui.add(
            egui::TextEdit::singleline(&mut state.input)
                .hint_text("Type a tag and press Enter, e.g. Pad")
                .char_limit(40)
                .desired_width(f32::INFINITY),
        );
        style::focus_ring(ui, &response, &p);
        if state.focus {
            response.request_focus();
            state.focus = false;
        }
        if state.input.ends_with(',') {
            let typed = state.input.trim_end_matches(',').to_string();
            if typed.trim().is_empty() {
                state.input.clear();
            } else {
                add = Some(typed);
            }
        }
        if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            if state.input.trim().is_empty() {
                save = true;
            } else {
                add = Some(state.input.clone());
            }
        }
        if !suggestions.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
                for tag in &suggestions {
                    let pill =
                        egui::Button::new(style::muted(format!("+ {tag}"), &p).size(style::SMALL))
                            .fill(p.surface_2)
                            .corner_radius(12);
                    if ui.add(pill).on_hover_text(format!("Add “{tag}”")).clicked() {
                        add = Some(tag.clone());
                    }
                }
            });
        }
        paragraph(
            ui,
            "Tags belong to the sound, not the slot or the name: they stay with a patch when it's moved, renamed or saved to a file, and patches that sound the same share them. Search for a tag with #tag.",
            style::SMALL,
            p.muted,
        );
        buttons(
            ui,
            |_| {},
            |ui| {
                if ui
                    .add(button("Save", true, &p))
                    .on_hover_text("Save the tags (Enter in an empty field)")
                    .clicked()
                {
                    save = true;
                }
                cancel = ui
                    .button("Cancel")
                    .on_hover_text("Close without changing anything (Esc)")
                    .clicked();
            },
        );
    });
    if let Some(tag) = add {
        state.add(&tag);
    }
    if let Some(tag) = remove {
        state.remove(&tag, &counts);
    }
    if save {
        if !state.input.trim().is_empty() {
            let typed = state.input.clone();
            state.add(&typed);
        }
        let (added, removed) = (state.added.clone(), state.removed.clone());
        let patches = state.patches.clone();
        app.save_tags(&patches, added, removed);
        return false;
    }
    !(cancel || close)
}

// ───────────────────────────── Appearance ─────────────────────────────

struct Entry {
    id: String,
    name: String,
    group: &'static str,
    file: Option<usize>,
    fav: bool,
}

/// Every theme, favourites first in their own group; the rest keep their places.
fn entries(app: &App) -> Vec<Entry> {
    let favs = &app.settings.theme_favourites;
    let all: Vec<Entry> = themes::BUILT_IN
        .iter()
        .map(|(id, name)| Entry {
            id: id.to_string(),
            name: if *id == "system" {
                app.system_theme_name()
            } else {
                name.to_string()
            },
            group: "Themes",
            file: None,
            fav: false,
        })
        .chain(app.file_themes.iter().enumerate().map(|(i, t)| Entry {
            id: t.id.clone(),
            name: t.name.clone(),
            group: if t.credit.is_some() {
                "More themes"
            } else {
                "Your themes"
            },
            file: Some(i),
            fav: false,
        }))
        .collect();
    let (mut favourite, rest): (Vec<Entry>, Vec<Entry>) =
        all.into_iter().partition(|t| favs.contains(&t.id));
    for t in &mut favourite {
        t.fav = true;
        t.group = "Favourites";
    }
    favourite.extend(rest);
    favourite
}

fn appearance_preferences(ui: &mut Ui, app: &mut App, state: &mut AppearanceState) {
    let p = app.palette;
    let list = entries(app);
    let save_open = state.save_name.is_some();
    let mut pick: Option<String> = None;
    let mut toggle_fav: Option<String> = None;

    // ↑ ↓ or a click changes the theme at once; F or * makes it a favourite.
    if !save_open {
        let i = list.iter().position(|t| t.id == state.at);
        let page = 11isize;
        let to = ui.input_mut(|input| {
            let mut take = |key| input.consume_key(egui::Modifiers::NONE, key);
            if take(Key::ArrowDown) {
                Some(i.map_or(0, |i| i as isize + 1))
            } else if take(Key::ArrowUp) {
                Some(i.map_or(0, |i| i as isize - 1))
            } else if take(Key::Home) {
                Some(0)
            } else if take(Key::End) {
                Some(list.len() as isize - 1)
            } else if take(Key::PageDown) {
                Some(i.map_or(0, |i| i as isize + page))
            } else if take(Key::PageUp) {
                Some(i.map_or(0, |i| i as isize - page))
            } else {
                None
            }
        });
        if let Some(to) = to {
            pick = Some(
                list[to.clamp(0, list.len() as isize - 1) as usize]
                    .id
                    .clone(),
            );
        }
        if i.is_some() && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, Key::F)) {
            toggle_fav = Some(state.at.clone());
        }
    }

    ui.label(RichText::new("Theme").font(style::bold(style::TABLE)));
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 14.0;
        // The list of themes.
        ui.allocate_ui_with_layout(
            Vec2::new(250.0, 280.0),
            Layout::top_down(Align::Min),
            |ui| {
                egui::Frame::new()
                    .fill(p.bg)
                    .stroke(Stroke::new(1.0, p.accent))
                    .corner_radius(6)
                    .inner_margin(4)
                    .show(ui, |ui| {
                        ui.set_min_size(Vec2::new(240.0, 270.0));
                        egui::ScrollArea::vertical()
                            .id_salt("themes")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let mut previous: Option<&str> = None;
                                for t in &list {
                                    let shows_group = previous != Some(t.group)
                                        && (t.group != "Themes" || list[0].fav);
                                    if shows_group {
                                        ui.add_space(8.0);
                                        ui.horizontal(|ui| {
                                            ui.add_space(8.0);
                                            ui.label(
                                                style::muted(t.group.to_uppercase(), &p)
                                                    .size(style::TINY),
                                            );
                                        });
                                        ui.add_space(2.0);
                                    }
                                    previous = Some(t.group);
                                    let file = t.file.map(|i| &app.file_themes[i]);
                                    let bad = file.is_some_and(|f| f.error.is_some());
                                    let picked = t.id == state.at;
                                    let (rect, response) = ui.allocate_exact_size(
                                        Vec2::new(ui.available_width(), 26.0),
                                        Sense::click(),
                                    );
                                    let (fill, colour) = if picked {
                                        (p.accent, p.on_accent)
                                    } else if response.hovered() {
                                        (p.hover, if bad { p.muted } else { p.text })
                                    } else {
                                        (Color32::TRANSPARENT, if bad { p.muted } else { p.text })
                                    };
                                    ui.painter().rect_filled(rect, 4.0, fill);
                                    let label = if bad {
                                        format!("{} (can’t be used)", t.name)
                                    } else {
                                        t.name.clone()
                                    };
                                    ui.painter()
                                        .with_clip_rect(
                                            rect.shrink2(Vec2::new(24.0, 0.0))
                                                .translate(Vec2::new(-16.0, 0.0)),
                                        )
                                        .text(
                                            rect.left_center() + Vec2::new(8.0, 0.0),
                                            Align2::LEFT_CENTER,
                                            label,
                                            style::body(style::BODY),
                                            colour,
                                        );
                                    // The favourite star: hidden until hovered, solid on favourites.
                                    let star_rect = Rect::from_center_size(
                                        rect.right_center() - Vec2::new(14.0, 0.0),
                                        Vec2::splat(20.0),
                                    );
                                    let star = ui
                                        .interact(
                                            star_rect,
                                            ui.scope_id().with(("theme-star", &t.id, t.fav)),
                                            Sense::click(),
                                        )
                                        .on_hover_text(if t.fav {
                                            "Remove from favourites (F)"
                                        } else {
                                            "Add to favourites (F)"
                                        })
                                        .on_hover_cursor(CursorIcon::PointingHand);
                                    let alpha = if t.fav || star.hovered() {
                                        1.0
                                    } else if response.hovered() || picked || star.hovered() {
                                        0.55
                                    } else {
                                        0.0
                                    };
                                    let star_colour =
                                        if t.fav && !picked { p.accent } else { colour };
                                    if alpha > 0.0 {
                                        ui.painter().text(
                                            star_rect.center(),
                                            Align2::CENTER_CENTER,
                                            if t.fav { "★" } else { "☆" },
                                            style::body(style::BODY),
                                            star_colour.gamma_multiply(alpha),
                                        );
                                    }
                                    if star.clicked() {
                                        toggle_fav = Some(t.id.clone());
                                    } else if response.clicked() {
                                        pick = Some(t.id.clone());
                                    }
                                    if picked && state.scroll_to_pick {
                                        ui.scroll_to_rect(rect.expand2(Vec2::new(0.0, 24.0)), None);
                                        state.scroll_to_pick = false;
                                    }
                                }
                            });
                    });
            },
        );
        // The preview and what the theme's file says.
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            preview(ui, &p);
            let omarchy = app.omarchy_theme.as_ref().filter(|_| state.at == "system");
            if let Some(file) = list
                .iter()
                .find(|t| t.id == state.at)
                .and_then(|t| t.file)
                .map(|i| &app.file_themes[i])
                .or(omarchy)
            {
                let source = file
                    .credit
                    .clone()
                    .filter(|c| !c.is_empty())
                    .unwrap_or_else(|| file.file.clone());
                ui.add(egui::Label::new(style::muted(source, &p).size(style::SMALL)).wrap());
                match &file.error {
                    Some(e) if file.id == "system" => style::problem(
                        ui,
                        format!(
                            "Can’t follow Omarchy’s theme: {e}. System is light or dark instead."
                        ),
                        &p,
                    ),
                    Some(e) => style::problem(ui, e, &p),
                    None => {
                        for note in &file.notes {
                            ui.add(egui::Label::new(RichText::new(note).size(style::SMALL)).wrap());
                        }
                    }
                }
            }
            if let Some((text, error)) = &state.status {
                let text = RichText::new(text).size(style::SMALL);
                ui.add(egui::Label::new(if *error { text.color(p.danger) } else { text }).wrap());
            }
        });
    });

    match &mut state.save_name {
        None => {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if ui.button("Save current theme as…").clicked() {
                    let name = list.iter().find(|t| t.id == app.settings.theme).map_or(
                        "My theme".to_string(),
                        |t| match &app.omarchy_theme {
                            Some(o) if t.id == "system" && !o.name.is_empty() => o.name.clone(),
                            _ => t.name.trim_end_matches(" (light or dark)").to_string(),
                        },
                    );
                    state.save_name = Some(format!("{name} (mine)"));
                    state.status = None;
                }
                if ui
                    .button("Open themes folder")
                    .on_hover_text(
                        "Your own themes go here: TOML files, or kitty terminal themes (.conf). A saved change shows at once. The user guide (F1) describes the format.",
                    )
                    .clicked()
                    && let Err(e) = themes::open_themes_folder()
                {
                    state.status = Some((e, true));
                }
            });
        }
        Some(name) => {
            let mut save = false;
            let mut cancel = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label("Name");
                let response = ui.add(egui::TextEdit::singleline(name).desired_width(300.0));
                style::focus_ring(ui, &response, &p);
                if !response.has_focus()
                    && !response.lost_focus()
                    && ui.memory(|m| m.focused().is_none())
                {
                    response.request_focus();
                }
                if response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    save = true;
                }
                // Esc has already taken the focus from the field when this is reached.
                if (response.has_focus() || response.lost_focus())
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
                {
                    cancel = true;
                }
                if ui
                    .add_enabled(!name.trim().is_empty(), button("Save", true, &p))
                    .clicked()
                {
                    save = true;
                }
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
            if save && !name.trim().is_empty() {
                match themes::save_theme(name, &p) {
                    Ok((id, path)) => {
                        app.reload_themes();
                        app.set_theme(&id);
                        state.at = id;
                        state.scroll_to_pick = true;
                        state.status = Some((
                            format!(
                                "Saved as {}. Edit it, and the colours change as you save.",
                                path.display()
                            ),
                            false,
                        ));
                        state.save_name = None;
                    }
                    Err(e) => state.status = Some((e, true)),
                }
            } else if cancel {
                state.save_name = None;
            }
        }
    }
    style::note(
        ui,
        "↑ ↓ or a click changes the theme at once; F or ☆ makes it a favourite, at the top of the list.",
        &p,
    );

    ui.label(RichText::new("Font").font(style::bold(style::TABLE)));
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        let desktop = app.uses_desktop_font();
        // On Omarchy, the desktop's font is one more choice, after the others.
        let omarchy = app.desktop_font.as_ref().map(|f| match f {
            Ok(f) => Ok(f.name.clone()),
            Err(e) => Err(e.clone()),
        });
        let choices = Font::ALL
            .map(|(font, name)| (Some(font), name))
            .into_iter()
            .chain(omarchy.is_some().then_some((None, "Omarchy’s font")));
        for (font, name) in choices {
            let active = match font {
                Some(font) => font == app.settings.font && !desktop,
                None => desktop,
            };
            let problem = match (font, &omarchy) {
                (None, Some(Err(e))) => Some(e.clone()),
                _ => None,
            };
            let family = match font {
                Some(font) => style::sample_family(font),
                None if problem.is_none() => style::desktop_sample_family(),
                None => egui::FontFamily::Proportional,
            };
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click());
            let fill = if response.hovered() {
                p.hover
            } else {
                p.surface
            };
            let stroke = Stroke::new(2.0, if active { p.accent } else { p.border });
            ui.painter()
                .rect(rect, 5.0, fill, stroke, StrokeKind::Inside);
            ui.painter().text(
                rect.left_center() + Vec2::new(12.0, 0.0),
                Align2::LEFT_CENTER,
                name,
                egui::FontId::new(style::BODY, family.clone()),
                p.text,
            );
            let (sample, sample_font) = match &problem {
                Some(e) => (e.as_str(), style::body(style::SMALL)),
                None => (
                    "U1:05 InstantCuemaker · 0O 1lI {} => 0123456789",
                    egui::FontId::new(style::BODY, family),
                ),
            };
            ui.painter().with_clip_rect(rect.shrink(4.0)).text(
                rect.left_center() + Vec2::new(12.0 + 150.0, 0.0),
                Align2::LEFT_CENTER,
                sample,
                sample_font,
                p.muted,
            );
            let response = match (font, &omarchy) {
                (None, Some(Ok(family))) => response.on_hover_text(format!(
                    "{family}, the desktop’s monospace font. It changes when you change the font in Omarchy’s menu."
                )),
                _ => response,
            };
            if response.clicked() && !active && problem.is_none() {
                app.update_settings(|s| match font {
                    Some(font) => {
                        s.font = font;
                        s.omarchy_font = false;
                    }
                    None => s.omarchy_font = true,
                });
            }
        }
    });
    if let Some(id) = pick {
        state.at = id.clone();
        state.status = None;
        state.scroll_to_pick = true;
        app.set_theme(&id);
    }
    if let Some(id) = toggle_fav {
        let favourite = !app.settings.theme_favourites.contains(&id);
        app.set_theme_favourite(&id, favourite);
        state.scroll_to_pick = true;
    }
}

/// A piece of a row's name in the preview.
enum Piece<'a> {
    Text(&'a str),
    /// A search match, on the highlight colour.
    Mark(&'a str),
    /// A tag pill; `filled` when it matches the search.
    Pill(&'a str, bool),
}

/// A row of the preview's table, drawn like the real one.
struct PreviewRow<'a> {
    slot: &'a str,
    favourite: bool,
    name: &'a [Piece<'a>],
    selected: bool,
    hovered: bool,
    cursor: bool,
    unread: bool,
}

/// What the theme changes, drawn in its colours: a pane with search, rows and buttons.
fn preview(ui: &mut Ui, p: &Palette) {
    let width = ui.available_width();
    egui::Frame::new()
        .fill(p.bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(6)
        .inner_margin(10)
        .show(ui, |ui| {
            ui.set_width(width - 22.0);
            ui.spacing_mut().item_spacing.y = 6.0;
            let small = style::body(style::SMALL);
            egui::Sides::new().show(
                ui,
                |ui| {
                    ui.label(RichText::new("Prophet 12").font(style::bold(style::SMALL)));
                },
                |ui| {
                    ui.label(RichText::new("● Connected").font(small.clone()).color(p.ok));
                },
            );
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0, p.accent))
                .corner_radius(5)
                .inner_margin(Margin::symmetric(8, 2))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new("dirty").font(small.clone()));
                });
            egui::Frame::new()
                .fill(p.surface)
                .stroke(Stroke::new(1.0, p.accent))
                .corner_radius(6)
                .inner_margin(1)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let w = ui.available_width();
                    let (head, _) = ui.allocate_exact_size(Vec2::new(w, 20.0), Sense::hover());
                    let painter = ui.painter();
                    painter.rect_filled(
                        head,
                        egui::CornerRadius {
                            nw: 5,
                            ne: 5,
                            sw: 0,
                            se: 0,
                        },
                        p.surface_2,
                    );
                    painter.hline(head.x_range(), head.bottom(), Stroke::new(1.0, p.border));
                    for (x, text) in [(8.0, "Slot"), (78.0, "Name")] {
                        painter.text(
                            head.left_center() + Vec2::new(x, 0.0),
                            Align2::LEFT_CENTER,
                            text,
                            style::bold(style::SMALL),
                            p.text,
                        );
                    }
                    let rows = [
                        PreviewRow {
                            slot: "U1:01",
                            favourite: true,
                            name: &[Piece::Text("It's a Prophet")],
                            selected: false,
                            hovered: false,
                            cursor: false,
                            unread: false,
                        },
                        PreviewRow {
                            slot: "U1:02",
                            favourite: false,
                            name: &[
                                Piece::Text("Big "),
                                Piece::Mark("Dirt"),
                                Piece::Text("y Choir"),
                            ],
                            selected: true,
                            hovered: false,
                            cursor: false,
                            unread: false,
                        },
                        PreviewRow {
                            slot: "U1:03",
                            favourite: false,
                            name: &[Piece::Text("Dirty Bass"), Piece::Pill("bass", false)],
                            selected: true,
                            hovered: false,
                            cursor: true,
                            unread: false,
                        },
                        PreviewRow {
                            slot: "U1:04",
                            favourite: false,
                            name: &[Piece::Text("TinAttackLead"), Piece::Pill("dirty", true)],
                            selected: false,
                            hovered: true,
                            cursor: false,
                            unread: false,
                        },
                        PreviewRow {
                            slot: "U1:05",
                            favourite: false,
                            name: &[Piece::Text("InstantCuemaker")],
                            selected: false,
                            hovered: false,
                            cursor: false,
                            unread: false,
                        },
                        PreviewRow {
                            slot: "U1:06",
                            favourite: false,
                            name: &[Piece::Text("(not read)")],
                            selected: false,
                            hovered: false,
                            cursor: false,
                            unread: true,
                        },
                    ];
                    for row in rows {
                        preview_row(ui, p, w, &row);
                    }
                });
            egui::Sides::new().show(
                ui,
                |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        RichText::new("✓ 2 patches verified")
                            .font(small.clone())
                            .color(p.ok),
                    );
                    ui.label(
                        RichText::new("1 slot differs")
                            .font(small.clone())
                            .color(p.danger),
                    );
                },
                |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let chip = |ui: &mut Ui, text: &str, primary: bool| {
                        let (fill, stroke, colour) = if primary {
                            (p.accent, p.accent, p.on_accent)
                        } else {
                            (p.surface, p.border, p.text)
                        };
                        egui::Frame::new()
                            .fill(fill)
                            .stroke(Stroke::new(1.0, stroke))
                            .corner_radius(5)
                            .inner_margin(Margin::symmetric(10, 1))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(text)
                                        .font(style::body(style::SMALL))
                                        .color(colour),
                                )
                            });
                    };
                    chip(ui, "Write", true);
                    chip(ui, "Read", false);
                },
            );
        });
}

fn preview_row(ui: &mut Ui, p: &Palette, width: f32, row: &PreviewRow) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 20.0), Sense::hover());
    let painter = ui.painter();
    let colour = if row.selected {
        p.on_accent
    } else if row.unread {
        p.muted
    } else {
        p.text
    };
    if row.selected {
        painter.rect_filled(rect, 0.0, p.accent);
    } else if row.hovered {
        painter.rect_filled(rect, 0.0, p.hover);
    }
    if row.cursor {
        painter.rect_stroke(rect, 0.0, Stroke::new(2.0, p.on_accent), StrokeKind::Inside);
    }
    let y = rect.center().y;
    painter.text(
        Pos2::new(rect.left() + 8.0, y),
        Align2::LEFT_CENTER,
        row.slot,
        style::mono(style::SMALL),
        colour,
    );
    let (star, star_colour) = if row.favourite {
        ("★", if row.selected { colour } else { p.accent })
    } else {
        ("☆", colour.gamma_multiply(0.6))
    };
    painter.text(
        Pos2::new(rect.left() + 58.0, y),
        Align2::LEFT_CENTER,
        star,
        style::body(style::SMALL),
        star_colour,
    );
    let mut x = rect.left() + 78.0;
    for piece in row.name {
        match piece {
            Piece::Text(text) | Piece::Mark(text) => {
                let galley =
                    painter.layout_no_wrap(text.to_string(), style::body(style::SMALL), colour);
                let size = galley.size();
                if matches!(piece, Piece::Mark(_)) {
                    let mark = Rect::from_min_size(Pos2::new(x, y - size.y / 2.0), size);
                    let fill = if row.selected {
                        Color32::from_white_alpha(77)
                    } else {
                        p.highlight
                    };
                    painter.rect_filled(mark, 2.0, fill);
                }
                painter.galley(Pos2::new(x, y - size.y / 2.0), galley, colour);
                x += size.x;
            }
            Piece::Pill(tag, filled) => {
                x += 6.0;
                let galley =
                    painter.layout_no_wrap(tag.to_string(), style::body(style::TINY), colour);
                let pill = Rect::from_min_size(
                    Pos2::new(x, y - 7.0),
                    Vec2::new(galley.size().x + 12.0, 14.0),
                );
                let (fill, stroke) = if row.selected {
                    (Color32::TRANSPARENT, colour)
                } else if *filled {
                    (p.highlight, p.border)
                } else {
                    (p.surface_2, p.border)
                };
                painter.rect(
                    pill,
                    7.0,
                    fill,
                    Stroke::new(1.0, stroke),
                    StrokeKind::Inside,
                );
                painter.galley(pill.center() - galley.size() / 2.0, galley, colour);
                x = pill.right();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mark's colours follow the background: every built-in theme agrees with its own
    /// light or dark flag, and the Nord colours fall on the right sides.
    #[test]
    fn mark_follows_background() {
        for (id, _) in themes::BUILT_IN {
            for dark in [false, true] {
                let p = Palette::built_in(id, dark).unwrap();
                assert_eq!(is_dark(p.bg), p.dark, "{id}");
            }
        }
        assert!(is_dark(Color32::from_rgb(0x2E, 0x34, 0x40)));
        assert!(!is_dark(Color32::from_rgb(0xEC, 0xEF, 0xF4)));
    }
}
