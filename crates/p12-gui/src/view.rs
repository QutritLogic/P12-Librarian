//! The main window: menu bar, the header with the MIDI ports, the Prophet 12
//! and File panes with the splitter between them, and the status bar. Also the
//! keyboard, the right-click menu and drag and drop.

use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Align2, CursorIcon, Id, Key, Layout, Margin, Modifiers, Order, Pos2, Rect,
    RichText, Sense, Stroke, Ui, UiBuilder, Vec2,
    text::{LayoutJob, TextFormat},
};

use crate::app::{App, ContextMenu, Drag, OFFLINE, Page, Pane, show_window};
use crate::backend::Patch;
use crate::control;
use crate::dialogs::{Dialog, MenuItem};
use crate::keyboard;
use crate::led;
use crate::plan::{self, ALL_BANKS};
use crate::settings;
use crate::style::{self, add_button, add_primary, button};
use crate::table::{self, DropTarget, DropZone, Move, Row, TableEvent, TableView};

const SYNTH_SEARCH: &str = "synth-search";
const FILE_SEARCH: &str = "file-search";
/// The width of the right-click menu, enough for its longest item and shortcut.
const MENU_WIDTH: f32 = 260.0;

fn search_id(pane: Pane) -> Id {
    Id::unique(match pane {
        Pane::Synth => SYNTH_SEARCH,
        Pane::File => FILE_SEARCH,
    })
}

fn need_one(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "\n\nSelect exactly one patch first."
    }
}

fn need_some(n: usize) -> &'static str {
    if n > 0 {
        ""
    } else {
        "\n\nSelect one or more patches first."
    }
}

impl eframe::App for App {
    /// Runs before `ui`, and without it while the window is hidden (minimised,
    /// or on another workspace): quitting must wait for a write then too.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        keyboard::lift_unfocused(ctx, self);
        self.finish_job(ctx);
        self.follow_sound(ctx);
        self.close_request(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.tick(&ctx);
        // Before the shortcuts, which don't get the keys that play.
        keyboard::computer_keys(&ctx, self);
        if self.dialog.is_none() && self.context_menu.is_none() {
            self.keys(&ctx);
        }
        self.zoom_keys(&ctx);

        let p = self.palette;
        let zen = self.zen.is_some();
        if !zen {
            egui::Panel::top("menu")
                .frame(
                    egui::Frame::new()
                        .fill(p.surface)
                        .inner_margin(Margin::symmetric(8, 2)),
                )
                .show(ui, |ui| self.menu_bar(ui));
        }
        // Zen mode keeps it only for what mustn't be missed.
        let status = !zen
            || self.writing
            || self
                .status
                .as_ref()
                .is_some_and(|s| s.error || s.undo.is_some());
        if status {
            egui::Panel::bottom("status")
                .frame(
                    egui::Frame::new()
                        .fill(p.surface)
                        .inner_margin(Margin::symmetric(16, 8)),
                )
                .show(ui, |ui| self.status_bar(ui));
        }
        keyboard::panel(ui, self);
        if self.recovered.first().is_some_and(|r| !r.announce) {
            egui::Panel::bottom("recovered")
                .frame(
                    egui::Frame::new()
                        .fill(p.surface_2)
                        .inner_margin(Margin::symmetric(16, 8)),
                )
                .show(ui, |ui| self.recovered_bar(ui));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(16))
            .show(ui, |ui| match self.page {
                Page::Patches => self.panes(ui),
                Page::Controls => self.controls_page(ui),
            });

        self.context_menu(&ctx);
        self.drag_overlay(&ctx);
        if let Some(mut dialog) = self.dialog.take() {
            let keep = dialog.show(&ctx, self);
            if keep && self.dialog.is_none() {
                self.dialog = Some(dialog);
            }
        }
    }
}

impl App {
    /// Closing the window, or File → Quit: wait for a write to the synth to
    /// finish, and ask first if the list has unsaved changes.
    fn close_request(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        // Stopping now would leave the slots half written.
        if self.writing {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.close_when_done = true;
            return;
        }
        if self.may_close {
            return;
        }
        if self.file_dirty && !self.dialog.as_ref().is_some_and(Dialog::blocks_menu) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            show_window(ctx);
            if self.dialog.is_none() {
                self.unless_unsaved(crate::dialogs::Pending::Quit);
            }
        }
    }

    // ───────────────────────────── Menu bar ─────────────────────────────

    fn menu_bar(&mut self, ui: &mut Ui) {
        let mut chosen = None;
        let item = |ui: &mut Ui,
                    text: &str,
                    shortcut: &str,
                    action: MenuItem,
                    chosen: &mut Option<MenuItem>| {
            let mut b = egui::Button::new(text);
            if !shortcut.is_empty() {
                b = b.shortcut_text(shortcut);
            }
            if ui.add(b).clicked() {
                *chosen = Some(action);
            }
        };
        let blocked = self.must_accept;
        ui.add_enabled_ui(!blocked, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    ui.set_min_width(280.0);
                    item(ui, "New list", "Ctrl+N", MenuItem::NewList, &mut chosen);
                    item(ui, "Open .syx file…", "Ctrl+O", MenuItem::Open, &mut chosen);
                    ui.menu_button("Open recent", |ui| {
                        if self.settings.recent_files.is_empty() {
                            ui.add_enabled(false, egui::Button::new("No recent files"));
                        } else {
                            for path in &self.settings.recent_files {
                                if ui.button(settings::recent_label(path)).clicked() {
                                    chosen = Some(MenuItem::OpenRecent(path.clone()));
                                }
                            }
                            ui.separator();
                            item(ui, "Clear list", "", MenuItem::ClearRecent, &mut chosen);
                        }
                    });
                    item(
                        ui,
                        "Add .syx file to the list…",
                        "",
                        MenuItem::AddFile,
                        &mut chosen,
                    );
                    item(ui, "Save list", "Ctrl+S", MenuItem::Save, &mut chosen);
                    item(
                        ui,
                        "Save list as…",
                        "Ctrl+Shift+S",
                        MenuItem::SaveAs,
                        &mut chosen,
                    );
                    ui.separator();
                    item(
                        ui,
                        "Back up all User banks…",
                        "Ctrl+B",
                        MenuItem::Backup,
                        &mut chosen,
                    );
                    item(
                        ui,
                        "Restore points…",
                        "",
                        MenuItem::RestorePoints,
                        &mut chosen,
                    );
                    item(
                        ui,
                        "Export bank sheet…",
                        "",
                        MenuItem::BankSheet,
                        &mut chosen,
                    );
                    ui.separator();
                    item(
                        ui,
                        "Preferences…",
                        "Ctrl+,",
                        MenuItem::Preferences,
                        &mut chosen,
                    );
                    ui.separator();
                    item(ui, "Quit", "Ctrl+Q", MenuItem::Quit, &mut chosen);
                });
                ui.menu_button("View", |ui| {
                    ui.set_min_width(220.0);
                    item(ui, "Zen mode", "F11", MenuItem::Zen, &mut chosen);
                    let button = egui::Button::new("Read again").shortcut_text("F5");
                    let tip = "Read the sound and the Global settings from the synth again now";
                    if style::add_button(ui, self.connected, button, tip).clicked() {
                        chosen = Some(MenuItem::ReadAgain);
                    }
                    ui.separator();
                    item(ui, "Zoom in", "Ctrl +", MenuItem::ZoomIn, &mut chosen);
                    item(ui, "Zoom out", "Ctrl −", MenuItem::ZoomOut, &mut chosen);
                    item(
                        ui,
                        "Actual size",
                        "Ctrl 0",
                        MenuItem::ZoomReset,
                        &mut chosen,
                    );
                    ui.separator();
                    item(ui, "Keyboard", "Ctrl+K", MenuItem::Keyboard, &mut chosen);
                    item(
                        ui,
                        "Appearance…",
                        "Ctrl+Shift+A",
                        MenuItem::Appearance,
                        &mut chosen,
                    );
                });
                ui.menu_button("Help", |ui| {
                    ui.set_min_width(220.0);
                    item(
                        ui,
                        "User guide (PDF)",
                        "F1",
                        MenuItem::UserGuide,
                        &mut chosen,
                    );
                    item(ui, "Disclaimer", "", MenuItem::Disclaimer, &mut chosen);
                    item(ui, "Licences", "", MenuItem::Licences, &mut chosen);
                    ui.separator();
                    item(ui, "About P12 Studio", "", MenuItem::About, &mut chosen);
                });
                ui.add_space(24.0);
                let p = self.palette;
                for (page, name, tip) in [
                    (Page::Patches, "Patches", "The patch lists (Ctrl+1)"),
                    (
                        Page::Controls,
                        "Controls",
                        "The synth's parameters (Ctrl+2)",
                    ),
                ] {
                    let on = self.page == page;
                    let text = RichText::new(name).color(if on { p.on_accent } else { p.text });
                    if ui
                        .add(style::toggle(text, on, &p))
                        .on_hover_text(tip)
                        .clicked()
                    {
                        self.show_page(page);
                    }
                }
                ui.add_space(16.0);
                let on = self.settings.keyboard_shown;
                // Closed, this is all that says why notes are still sounding.
                let name = if !on && self.backend.holding() {
                    "Keyboard (Hold)"
                } else {
                    "Keyboard"
                };
                let text = RichText::new(name).color(if on { p.on_accent } else { p.text });
                let tip =
                    "Keys to play the synth with, and a MIDI keyboard passed through (Ctrl+K)";
                if ui
                    .add(style::toggle(text, on, &p))
                    .on_hover_text(tip)
                    .clicked()
                {
                    chosen = Some(MenuItem::Keyboard);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    self.connection_status(ui);
                });
            });
        });
        if let Some(action) = chosen {
            self.menu_action(action);
        }
    }

    // ───────────────────────────── Connection ─────────────────────────────

    /// At the right of the menu bar: the patch last auditioned, and a display lit
    /// while connected, which opens what there is to know and do about it.
    fn connection_status(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let busy = self.busy.is_some();
        let connected = self.connected;
        ui.spacing_mut().item_spacing.x = 14.0;
        let (colour, state, tip) = if connected {
            let state = format!("{}, OS {}", self.model(), self.os_version);
            let tip = format!("Connected: {state}. Click for the MIDI ports and Disconnect.");
            (p.text, state, tip)
        } else {
            let tip = "Not connected. Click for the MIDI ports and Connect.".to_string();
            (p.muted, "Not connected".to_string(), tip)
        };
        let space = egui::Atom::custom(egui::IdSalt::new("display"), led::SIZE);
        let button = egui::Button::new(space).frame(false);
        let menu = egui::containers::menu::MenuButton::from_button(button);
        let (display, _) = menu.ui(ui, |ui| {
            ui.set_width(340.0);
            ui.label(RichText::new(state).color(colour));
            let more = if connected {
                "The synth's Global screen shows the full OS version."
            } else {
                "A Prophet 12 connects by itself when it is plugged in or switched on."
            };
            ui.add(egui::Label::new(style::muted(more, &p).size(style::SMALL)).wrap());
            ui.separator();
            let inputs = self.ports.inputs.clone();
            port_menu(ui, "In", &inputs, &mut self.input, IN_TIP, busy);
            let outputs = self.ports.outputs.clone();
            port_menu(ui, "Out", &outputs, &mut self.output, OUT_TIP, busy);
            ui.separator();
            if add_button(ui, !busy, egui::Button::new("Rescan MIDI ports"), RESCAN_TIP).clicked() {
                self.refresh_ports();
            }
            if connected {
                let tip = "Close the MIDI connection. The app then won't connect by itself until you click Connect.";
                if add_button(ui, !busy, egui::Button::new("Disconnect"), tip).clicked() {
                    self.disconnect();
                }
            } else {
                let ready = self.input.is_some() && self.output.is_some();
                let tip = if ready {
                    "Open the selected ports and check that a Prophet 12 answers"
                } else {
                    "Choose an input and an output port first"
                };
                if add_primary(ui, !busy && ready, "Connect", &p, tip).clicked() {
                    self.connect(false);
                }
            }
        });
        led::show(ui, display.rect, connected);
        display.widget_info(|| {
            let state = if connected {
                "Connected"
            } else {
                "Not connected"
            };
            egui::WidgetInfo::labeled(egui::Role::Button, true, state)
        });
        display.on_hover_text(tip);
        if let Some(name) = self.auditioned.as_ref().filter(|_| connected) {
            ui.label(RichText::new(format!("▶ {name}")).color(p.text))
                .on_hover_text(
                    "In the synth's edit buffer, loaded by Audition. Nothing was stored.",
                );
        }
    }

    // ───────────────────────────── Status bar ─────────────────────────────

    /// Offers the copy of a sound that was replaced unsaved.
    fn recovered_bar(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let Some(recovered) = self.recovered.first() else {
            return;
        };
        let text = format!(
            "Your changes to \"{}\" weren't saved.",
            recovered.program.name()
        );
        let ready = self.connected && self.busy.is_none();
        let tip = match self.return_slot(recovered) {
            Some(slot) => {
                format!("Select {slot} on the synth and load the copy. Nothing is stored.")
            }
            None => "Load a copy into the synth's edit buffer. Nothing is stored.".to_string(),
        };
        let mut back = false;
        let mut dismiss = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new(text).color(p.text));
            ui.add_space(8.0);
            back = add_primary(ui, ready, "Bring it back", &p, &tip).clicked();
            dismiss = ui
                .button("Dismiss")
                .on_hover_text("A copy stays in Recovered sounds, in the backup folder")
                .clicked();
        });
        if back {
            self.bring_back();
        }
        if dismiss {
            self.recovered.remove(0);
        }
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        let p = self.palette;
        ui.set_min_height(24.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let small = |t: &str| RichText::new(t).size(13.0);
            if let Some(busy) = self.busy.clone() {
                let progress = self.backend.progress();
                if let Some(progress) = &progress {
                    let fraction = progress.done as f32 / progress.total.max(1) as f32;
                    ui.add(
                        egui::ProgressBar::new(fraction)
                            .desired_width(240.0)
                            .desired_height(10.0)
                            .fill(p.accent),
                    );
                    ui.add_sized(
                        [56.0, 18.0],
                        egui::Label::new(
                            style::muted(format!("{}/{}", progress.done, progress.total), &p)
                                .size(13.0),
                        ),
                    );
                }
                let mut label = progress.map_or(format!("{busy}…"), |pr| pr.label);
                if self.close_when_done {
                    label = format!("Closing when this is finished. {label}");
                }
                let cancel_width = if self.cancellable { 80.0 } else { 0.0 };
                let width = (ui.available_width() - cancel_width).max(40.0);
                left_label(ui, width, small(&label));
                if self.cancellable
                    && ui
                        .button("Cancel")
                        .on_hover_text("Stop reading. Programs read so far are kept.")
                        .clicked()
                {
                    self.backend.cancel();
                }
            } else if let Some(status) = &self.status {
                let text = RichText::new(&status.text)
                    .size(13.0)
                    .color(if status.error { p.danger } else { p.text });
                let undo = status.undo.clone();
                let full = status.text.clone();
                let undo_width = if undo.is_some() { 70.0 } else { 0.0 };
                let width = (ui.available_width() - undo_width).max(40.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(width, 18.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_width(width);
                        // An error is shown whole: it may say where a backup is.
                        let label = egui::Label::new(text);
                        let label = if status.error {
                            label.wrap()
                        } else {
                            label.truncate()
                        };
                        ui.add(label).on_hover_text(full);
                    },
                );
                if let Some(path) = undo {
                    let tip = if self.connected {
                        format!("Write back the previous contents (Ctrl+Z). Saved in {path}")
                    } else {
                        "Connect to the Prophet 12 first".into()
                    };
                    if add_button(ui, self.connected, button("Undo", false, &p), &tip).clicked() {
                        self.undo();
                    }
                }
            } else if !self.connected {
                let text = "Not connected. Click P12 at the top right for the MIDI ports.";
                ui.add(egui::Label::new(style::muted(text, &p).size(13.0)).truncate());
            }
        });
    }

    // ───────────────────────────── Controls ─────────────────────────────

    pub fn show_page(&mut self, page: Page) {
        // Zen mode is for editing; the lists need the menu bar.
        if page == Page::Patches {
            self.set_zen(false);
        }
        // The sound may have changed without the synth saying so.
        if page == Page::Controls && self.page != page {
            self.controls.read_again();
        }
        self.page = page;
    }

    /// The sound on the Controls page: its slot, name, how the layers are
    /// played and the tags of what is stored there. On one row, cut short if
    /// need be.
    fn patch_info(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let Some(name) = &self.controls.name else {
            return;
        };
        let blocked = self.select_blocked();
        let ready = self.busy.is_none() && blocked.is_none();
        let mut step = None;
        let mut show = false;
        let mut initialize = false;
        let can_initialize = self.connected && self.busy.is_none();
        ui.scope(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            // First in the row, so they stay put as the names change.
            ui.spacing_mut().item_spacing.x = 4.0;
            for (arrow, by) in [("◀", -1), ("▶", 1)] {
                let tip = blocked.map_or_else(
                    || format!("Select {} on the synth", self.step_target(by)),
                    str::to_string,
                );
                if style::add_button(ui, ready, egui::Button::new(arrow), &tip).clicked() {
                    step = Some(by);
                }
            }
            ui.spacing_mut().item_spacing.x = 16.0;
            // Audition leaves the synth on the program selected before it.
            let slot = self
                .synth_selected()
                .filter(|_| self.auditioned.is_none() && self.brought_back.is_none());
            let slot = slot.map(|location| location.to_string());
            if let Some(slot) = &slot {
                ui.label(style::muted(slot, &p))
                    .on_hover_text("The program selected on the synth");
            } else if self.brought_back.is_some() {
                ui.label(style::muted("Brought back", &p))
                    .on_hover_text("Loaded from the copy of your unsaved changes");
            } else if self.auditioned.is_some() {
                ui.label(style::muted("Auditioned", &p))
                    .on_hover_text("Loaded by Audition. Nothing was stored.");
            }
            let colour = if self.controls.is_stale() {
                p.muted
            } else {
                p.text
            };
            let title = RichText::new(name).font(style::bold(20.0)).color(colour);
            let title = egui::Label::new(title)
                .selectable(false)
                .sense(egui::Sense::click());
            let title = ui
                .add(title)
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text("Show the patch lists. Right-click to start a new sound.");
            show = title.clicked();
            // Always the same room, so that what is after it stays put.
            ui.spacing_mut().item_spacing.x = 8.0;
            let (mark, response) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
            if self.controls.unsaved() {
                ui.painter().circle_filled(mark.center(), 4.0, p.accent);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Label, true, "Unsaved changes")
                });
                response.on_hover_text(
                    "Not saved: this sound is only in the synth's edit buffer. Save to slot… stores it.",
                );
            }
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.x = 16.0;
            title.context_menu(|ui| {
                if style::add_button(
                    ui,
                    can_initialize,
                    egui::Button::new("Initialize"),
                    if can_initialize {
                        "Start a new sound from the Basic Patch. Nothing is stored."
                    } else {
                        "Connect to the Prophet 12 first"
                    },
                )
                .clicked()
                {
                    initialize = true;
                    ui.close();
                }
            });
            if let Some(mode) = self.controls.split_mode() {
                ui.label(RichText::new(mode).color(p.accent));
            }
            // Only while the slot still holds a sound of this name.
            let stored = slot
                .and_then(|slot| self.synth_patches.get(&slot))
                .filter(|patch| &patch.name == name);
            if let Some(patch) = stored {
                if self.is_favourite(patch) {
                    ui.label(RichText::new("★").color(p.accent));
                }
                let tags = self.tags_of(patch);
                if !tags.is_empty() {
                    ui.label(style::muted(tags.join(", "), &p));
                }
            }
        });
        if let Some(by) = step {
            self.step_program(by);
        }
        if initialize {
            self.initialize_sound();
        }
        if show {
            // An auditioned sound is in no slot.
            if let Some(location) = self.synth_selected().filter(|_| self.auditioned.is_none()) {
                self.show_in_list(location);
            }
            self.show_page(Page::Patches);
        }
    }

    /// The sound at the left, and at the right what is done with it.
    fn sound_row(&mut self, ui: &mut Ui) {
        const HEIGHT: f32 = 28.0;
        let size = Vec2::new(ui.available_width(), HEIGHT);
        let (row, _) = ui.allocate_exact_size(size, Sense::hover());
        // First, as the sound has what room these leave.
        let mut right = ui.new_child(
            UiBuilder::new()
                .max_rect(row)
                .layout(Layout::right_to_left(Align::Center)),
        );
        self.sound_buttons(&mut right);
        let left = row.with_max_x(right.min_rect().left() - 16.0);
        let mut left = ui.new_child(
            UiBuilder::new()
                .max_rect(left)
                .layout(Layout::left_to_right(Align::Center)),
        );
        self.patch_info(&mut left);
    }

    /// Saves and undoes, from the right; in zen mode, after the P12 display
    /// and the way out.
    fn sound_buttons(&mut self, ui: &mut Ui) {
        let p = self.palette;
        if self.zen.is_some() {
            if ui
                .button("×")
                .on_hover_text("Leave zen mode (F11)")
                .clicked()
            {
                self.set_zen(false);
            }
            ui.scope(|ui| self.connection_status(ui));
        }
        let comparing = self.controls.comparing();
        let ready = self.connected && !self.controls.is_stale() && !comparing;
        for (text, redo, tip) in [
            ("Redo", true, "Do it again (Ctrl+Shift+Z)"),
            (
                "Undo",
                false,
                "Take back the last change on this page (Ctrl+Z)",
            ),
        ] {
            let can = if redo {
                self.controls.can_redo()
            } else {
                self.controls.can_undo()
            };
            if style::add_button(ui, ready && can, egui::Button::new(text), tip).clicked() {
                self.controls.ask_step(redo);
            }
        }
        if self.controls.section != control::Section::Global {
            let ready = self.connected && self.busy.is_none() && self.controls.name.is_some();
            let can = comparing || (ready && self.controls.can_compare());
            let on_synth = self.controls.compared_on_synth();
            let tip = if on_synth {
                "Compare is on on the synth. Turn it off there to get your changes back.\n\
                 If the saved sound was loaded again instead, click to go on with it; a copy of \
                 yours is kept in Recovered sounds."
            } else if comparing {
                "You hear the sound without your changes. Click to get them back."
            } else if can || !self.controls.unsaved() {
                "Hear the sound without the changes made since it was loaded or saved"
            } else {
                "The app doesn't know how this sound was without its changes"
            };
            let compare = style::toggle(RichText::new("Compare"), comparing, &p);
            if style::add_button(ui, self.connected && can, compare, tip).clicked() {
                if on_synth {
                    self.drop_edited();
                } else if comparing {
                    self.end_compare();
                } else {
                    self.start_compare();
                }
            }
            let tip = "Store the sound being edited in a User slot, after a backup. Until \
                       then, changes here are only in the synth's edit buffer.";
            let ready = ready && !on_synth;
            let save = style::button("Save to slot…", ready && self.controls.unsaved(), &p);
            if style::add_button(ui, ready, save, tip).clicked() {
                self.start_save_sound(None);
            }
        }
    }

    /// The synth's parameters, with what keeps them from working said above.
    fn controls_page(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let setup = self.backend.midi_setup();
        let note = if !self.connected {
            Some((
                "Connect to the Prophet 12 to change its parameters.",
                p.muted,
            ))
        } else if !setup.receives_nrpn {
            Some((
                "The synth ignores these: set MIDI Param Receive to NRPN in its Global menu.",
                p.danger,
            ))
        } else if !setup.sends_nrpn {
            Some((
                "Knobs turned on the synth won't show here: set MIDI Param Send to NRPN in its Global menu.",
                p.danger,
            ))
        } else {
            None
        };
        self.sound_row(ui);
        if let Some((text, colour)) = note {
            ui.label(RichText::new(text).color(colour));
        }
        let ready = self.connected && setup.receives_nrpn;
        self.controls.cables = self.settings.cables;
        let sent = control::show(ui, &mut self.controls, &p, ready);
        self.send(sent);
        if let Some(said) = self.controls.take_said() {
            self.info(said);
        }
        if self.controls.cables != self.settings.cables {
            let cables = self.controls.cables;
            self.update_settings(|s| s.cables = cables);
        }
    }

    // ───────────────────────────── Panes ─────────────────────────────

    fn panes(&mut self, ui: &mut Ui) {
        let rect = ui.available_rect_before_wrap();
        const GAP: f32 = 16.0;
        let width = rect.width() - GAP;
        let left_width = (width * self.settings.split as f32).round();
        let left = Rect::from_min_size(rect.min, Vec2::new(left_width, rect.height()));
        let gap = Rect::from_min_size(
            Pos2::new(left.right(), rect.top()),
            Vec2::new(GAP, rect.height()),
        );
        let right = Rect::from_min_max(Pos2::new(gap.right(), rect.top()), rect.max);

        let l = self.lookups();
        let synth_rows = self.synth_rows(&l);
        let file_rows = self.file_rows(&l);
        ui.scope_builder(UiBuilder::new().max_rect(left), |ui| {
            self.synth_pane(ui, &l, &synth_rows)
        });
        self.splitter(ui, gap, rect);
        ui.scope_builder(UiBuilder::new().max_rect(right), |ui| {
            self.file_pane(ui, &l, &file_rows)
        });
        ui.allocate_rect(rect, Sense::hover());

        // A drag let go: drop it where the pointer is.
        if self.drag.is_some() && ui.input(|i| i.pointer.any_released()) {
            self.drag = None;
            self.tab_hover = None;
        }
    }

    /// The splitter between the panes. Saved when let go, so dragging doesn't write the settings file.
    fn splitter(&mut self, ui: &mut Ui, gap: Rect, whole: Rect) {
        let p = self.palette;
        let response = ui
            .interact(gap, Id::unique("splitter"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeColumn)
            .on_hover_text("Drag to resize the panes. Double-click for equal widths.");
        if response.hovered() || response.dragged() {
            let line = Rect::from_center_size(gap.center(), Vec2::new(2.0, gap.height()));
            ui.painter().rect_filled(line, 1.0, p.accent);
        }
        if response.dragged()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let width = whole.width() - gap.width();
            self.settings.split = (((pos.x - whole.left()) / width) as f64).clamp(0.25, 0.75);
        }
        if response.drag_stopped() {
            self.update_settings(|_| {});
        }
        if response.double_clicked() {
            self.update_settings(|s| s.split = 0.5);
        }
    }

    /// A pane's heading and its buttons on the right.
    fn section_head(
        ui: &mut Ui,
        id: &str,
        title: impl FnOnce(&mut Ui),
        actions: impl FnOnce(&mut Ui),
    ) {
        two_sides(
            ui,
            id,
            |ui| {
                ui.set_min_height(28.0);
                title(ui);
            },
            |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                actions(ui);
            },
        );
    }

    /// The ★ filter and search box at the right of a pane's toolbar.
    fn find(&mut self, ui: &mut Ui, pane: Pane, tip: &str, fav_tip: &str) {
        let p = self.palette;
        let id = search_id(pane);
        let text = match pane {
            Pane::Synth => &mut self.synth_search,
            Pane::File => &mut self.file_search,
        };
        // Room for the ×, which an empty box doesn't have: its hint needs it.
        let clear_room = if text.is_empty() { 10 } else { 26 };
        // Right to left: the search box, then the star.
        let edit = egui::TextEdit::singleline(text)
            .id(id)
            .hint_text("Search names…")
            .desired_width(180.0 - 10.0 - 26.0)
            .margin(Margin {
                left: 10,
                right: clear_room,
                top: 4,
                bottom: 4,
            });
        let response = ui.add(edit).on_hover_text(tip);
        style::focus_ring(ui, &response, &p);
        if !text.is_empty() {
            let clear = Rect::from_center_size(
                response.rect.right_center() - Vec2::new(13.0, 0.0),
                Vec2::new(22.0, 22.0),
            );
            let r = ui
                .interact(clear, id.with("clear"), Sense::click())
                .on_hover_text("Clear the search (Esc)")
                .on_hover_cursor(CursorIcon::PointingHand);
            ui.painter().text(
                clear.center(),
                Align2::CENTER_CENTER,
                "×",
                style::body(16.0),
                if r.hovered() { p.text } else { p.muted },
            );
            if r.clicked() {
                text.clear();
                response.request_focus();
            }
        }
        if response.has_focus() {
            let (esc, down) = ui.input_mut(|i| {
                (
                    !text.is_empty() && i.consume_key(Modifiers::NONE, Key::Escape),
                    i.consume_key(Modifiers::NONE, Key::ArrowDown),
                )
            });
            if esc {
                text.clear();
            }
            if down {
                // From a search box straight into its results.
                response.surrender_focus();
                self.active_pane = pane;
                let rows = self.rows(pane);
                self.table_mut(pane).move_cursor(&rows, Move::First, false);
                return self.after_move();
            }
        }
        let fav_only = match pane {
            Pane::Synth => &mut self.synth_fav_only,
            Pane::File => &mut self.file_fav_only,
        };
        let star = style::toggle(
            RichText::new("★").color(if *fav_only { p.on_accent } else { p.muted }),
            *fav_only,
            &p,
        )
        .min_size(Vec2::new(34.0, 0.0));
        if ui.add(star).on_hover_text(fav_tip).clicked() {
            *fav_only = !*fav_only;
        }
    }

    fn synth_pane(&mut self, ui: &mut Ui, l: &crate::app::Lookups, rows: &[Row]) {
        let p = self.palette;
        let busy = self.busy.is_some();
        let offline = if self.connected { "" } else { OFFLINE };
        let ready = self.connected && !busy;
        let selected = self.selected_synth(rows);
        let query = self.synth_query();
        let searching = self.synth_searching();
        ui.spacing_mut().item_spacing.y = 8.0;

        egui::Panel::top("synth-head").frame(egui::Frame::NONE).show_separator_line(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            Self::section_head(
                ui,
                "synth-head",
                |ui| {
                    ui.label(RichText::new("Prophet 12").font(style::bold(style::BODY)));
                },
                |ui| {
                    if add_button(ui, ready, button("Back up all…", false, &p), &format!("Read all User banks and save them to one .syx file (Ctrl+B){offline}")).clicked() {
                        self.back_up_all();
                    }
                    if add_button(ui, ready, button("Read all User banks", false, &p), &format!("Read all 396 programs in User banks U1–U4{offline}")).clicked() {
                        self.read_all_user();
                    }
                    let bank = self.bank;
                    if add_button(ui, ready, button(format!("Read {bank}"), false, &p), &format!("Read all 99 programs in bank {bank} from the synth{offline}")).clicked() {
                        self.read_bank();
                    }
                },
            );
            split_row(ui, "synth-tools", |ui, right| {
                if !right {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for bank in ALL_BANKS {
                        if !plan::is_user_slot(bank) && bank.ends_with('1') {
                            ui.add_space(4.0);
                        }
                        self.bank_tab(ui, l, &query, bank, searching);
                    }
                } else {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    self.find(
                        ui,
                        Pane::Synth,
                        "Show matching patches from every bank that has been read (Ctrl+F). Several words must all match; #pad finds patches tagged Pad.",
                        "Show only favourites, from every bank that has been read",
                    );
                }
            });
            ui.add_space(0.0);
        });
        egui::Panel::bottom("synth-foot").frame(egui::Frame::NONE).show_separator_line(false).show(ui, |ui| {
            ui.add_space(8.0);
            let found = if searching { format!("{} found, ", rows.len()) } else { String::new() };
            footer_row(ui, "synth-foot", format!("{found}{} selected", selected.len()), &p, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let n = selected.len();
                    if add_button(ui, !busy && n > 0, button("Save selected…", false, &p), &format!("Save the selected patches into one .syx file. Right-click for Save as separate files.{}", need_some(n))).clicked() {
                        self.save_selected(&selected);
                    }
                    let blocked = self.rename_blocked(Pane::Synth, &selected);
                    let tip = rename_tip("Rename the selected patches on the synth (F2). Right-click for Cleanify names.", blocked);
                    if add_button(ui, !busy && blocked.is_none(), button("Rename…", false, &p), &tip).clicked() {
                        self.start_rename(Pane::Synth);
                    }
                    if add_button(ui, ready && n == 1, button("Audition", false, &p), &format!("Play the selected patch from the synth's edit buffer without storing it. Replaces unsaved edits on the synth.{offline}{}", need_one(n))).clicked() {
                        self.audition(selected.first().cloned());
                    }
            });
        });
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let read = self.synth_patches.len();
            let empty = if read == 0 {
                "Read a bank to search it.".to_string()
            } else {
                let not_all = if read < 792 {
                    format!(" Only the {read} patches read so far are searched.")
                } else {
                    String::new()
                };
                format!(
                    "{}{not_all}",
                    no_match(&self.synth_search, self.synth_fav_only)
                )
            };
            let dragging = self.drag.as_ref().map(|d| table::Dragging {
                count: d.ids.len(),
                from_here: d.from == Pane::Synth,
            });
            let mut state = std::mem::take(&mut self.synth_table);
            let can_drop = |row: &Row, zone: DropZone| self.can_drop_on_synth(row, zone);
            let on_synth = self.synth_selected().filter(|_| self.connected);
            let on_synth = on_synth.map(|location| location.to_string());
            let out = table::show(
                ui,
                &mut state,
                TableView {
                    id: "synth",
                    rows,
                    on_synth: on_synth.as_deref(),
                    active: self.active_pane == Pane::Synth,
                    show_compare: self.comparing,
                    query: &query,
                    empty_text: &empty,
                    dragging,
                    can_drop: &can_drop,
                    drop_at_end: false,
                    palette: &p,
                },
            );
            self.synth_table = state;
            self.table_events(Pane::Synth, rows, out.events);
            self.handle_drop(ui, Pane::Synth, rows, out.drop_target);
        });
    }

    fn bank_tab(
        &mut self,
        ui: &mut Ui,
        l: &crate::app::Lookups,
        query: &crate::plan::Query,
        bank: &'static str,
        searching: bool,
    ) {
        let p = self.palette;
        let active = !searching && self.bank == bank;
        let user = plan::is_user_slot(bank);
        let read = self.read_count(bank);
        let count = if searching {
            self.match_count(l, query, bank)
        } else {
            read
        };
        // Factory banks are read-only: in italics, dimmer, and set a little apart.
        let colour = match (active, user) {
            (true, _) => p.on_accent,
            (false, true) => p.text,
            (false, false) => p.muted,
        };
        let mut job = LayoutJob::default();
        let mut format = TextFormat::simple(style::mono(style::BODY), colour);
        format.italics = !user;
        job.append(bank, 0.0, format);
        if count > 0 {
            job.append(
                &count.to_string(),
                5.0,
                TextFormat::simple(style::mono(11.0), colour.gamma_multiply(0.7)),
            );
        }
        let mut b = egui::Button::new(job);
        if active {
            b = b.fill(p.accent).stroke(Stroke::new(1.0, p.accent));
        }
        let kind = if user {
            format!("User bank {}", &bank[1..])
        } else {
            format!("Factory bank {}, read-only", &bank[1..])
        };
        let tip = if searching {
            format!("{kind}: {count} matching. Click to clear the search and open the bank.")
        } else if read > 0 {
            format!("{kind} ({read} of 99 read)")
        } else {
            kind
        };
        let response = ui.add(b).on_hover_text(tip);
        if response.clicked() {
            self.open_bank(bank);
        }
        // Holding a dragged patch over a bank tab opens that bank, so patches can be dropped in another bank.
        if self.drag.is_some()
            && !searching
            && self.bank != bank
            && ui.rect_contains_pointer(response.rect)
        {
            match self.tab_hover {
                Some((b, since)) if b == bank => {
                    if since.elapsed() >= Duration::from_millis(500) {
                        self.bank = bank;
                        self.tab_hover = None;
                    } else {
                        ui.ctx().request_repaint_after(Duration::from_millis(100));
                    }
                }
                _ => self.tab_hover = Some((bank, Instant::now())),
            }
        } else if self.tab_hover.is_some_and(|(b, _)| b == bank) {
            self.tab_hover = None;
        }
    }

    fn file_pane(&mut self, ui: &mut Ui, l: &crate::app::Lookups, rows: &[Row]) {
        let p = self.palette;
        let busy = self.busy.is_some();
        let offline = if self.connected { "" } else { OFFLINE };
        let selected = self.selected_file(rows);
        let query = self.file_query();
        let filtering = self.file_filtering();
        ui.spacing_mut().item_spacing.y = 8.0;

        egui::Panel::top("file-head").frame(egui::Frame::NONE).show_separator_line(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            let name = self.file_name();
            let file_dirty = self.file_dirty;
            let dirty = if file_dirty { " *" } else { "" };
            Self::section_head(
                ui,
                "file-head",
                |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.label(RichText::new("File").font(style::bold(style::BODY)));
                    match &name {
                        Some(name) => {
                            ui.label(style::muted(format!(" — {name}{dirty}"), &p).font(style::bold(style::BODY)));
                        }
                        None if file_dirty => {
                            ui.label(style::muted(" — new list *", &p).font(style::bold(style::BODY)));
                        }
                        None => {}
                    }
                },
                |ui| {
                    let tip = if self.file_dirty {
                        "Save the list, with your changes (Ctrl+S). File menu: Save list as…"
                    } else {
                        "Save the list (Ctrl+S). File menu: Save list as…"
                    };
                    if add_button(ui, !busy && !self.file_patches.is_empty(), button("Save", false, &p), tip).clicked() {
                        self.save_list();
                    }
                    if add_button(ui, !busy, button("Open .syx…", false, &p), "Open a .syx file to see, audition and write its patches (Ctrl+O)").clicked() {
                        self.unless_unsaved(crate::dialogs::Pending::Open);
                    }
                },
            );
            split_row(ui, "file-tools", |ui, right| {
                if right {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    self.find(
                        ui,
                        Pane::File,
                        "Show only matching patches in this file (Ctrl+F). Several words must all match; #pad finds patches tagged Pad.",
                        "Show only favourites in this file",
                    );
                    return;
                }
                let can_compare = !self.file_patches.is_empty() && !self.synth_patches.is_empty();
                let compare = style::toggle(RichText::new("Compare"), self.comparing, &p);
                let tip = "Show how the synth and this list differ, matched by sound (also finds renamed copies). Search is:same, is:differs, is:missing or is:dup to filter.";
                let response = ui
                    .scope(|ui| {
                        ui.spacing_mut().button_padding = Vec2::new(8.0, 2.0);
                        ui.add_enabled(can_compare, compare)
                    })
                    .inner
                    .on_hover_text(tip)
                    .on_disabled_hover_text(tip);
                if response.clicked() {
                    self.comparing = !self.comparing;
                }
                let summary = if self.comparing && can_compare {
                    self.compare_summary(l)
                } else if !self.file_patches.is_empty() {
                    plan::count(self.file_patches.len(), "patch", "patches")
                } else {
                    String::new()
                };
                ui.label(style::muted(summary, &p));
            });
            // As in the other pane, so that the lists start at the same height.
            ui.add_space(0.0);
        });
        egui::Panel::bottom("file-foot").frame(egui::Frame::NONE).show_separator_line(false).show(ui, |ui| {
            ui.add_space(8.0);
            let found = if filtering { format!("{} found, ", rows.len()) } else { String::new() };
            footer_row(ui, "file-foot", format!("{found}{} selected", selected.len()), &p, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let n = selected.len();
                    let ready = self.connected && !busy;
                    if add_primary(ui, ready && n > 0, "Write to synth…", &p, &format!("Choose slots and write the selected patches to the synth. You confirm before anything is written.{offline}{}", need_some(n))).clicked() {
                        self.start_write(selected.clone(), None);
                    }
                    if add_button(ui, !busy && n > 0, button("Save selected…", false, &p), &format!("Save the selected patches into a new .syx file{}", need_some(n))).clicked() {
                        self.save_selected(&selected);
                    }
                    let blocked = self.rename_blocked(Pane::File, &selected);
                    let tip = rename_tip("Rename the selected patches in this list (F2). Right-click for Cleanify names.", blocked);
                    if add_button(ui, !busy && blocked.is_none(), button("Rename…", false, &p), &tip).clicked() {
                        self.start_rename(Pane::File);
                    }
                    if add_button(ui, ready && n == 1, button("Audition", false, &p), &format!("Play the selected patch from the synth's edit buffer without storing it. Replaces unsaved edits on the synth.{offline}{}", need_one(n))).clicked() {
                        self.audition(selected.first().cloned());
                    }
            });
        });
        egui::CentralPanel::no_frame().show(ui, |ui| {
            let empty = if self.file_patches.is_empty() {
                "Open a .syx file, or drag patches here from the Prophet 12 pane to start a new list.".to_string()
            } else {
                no_match(&self.file_search, self.file_fav_only)
            };
            let dragging = self.drag.as_ref().map(|d| table::Dragging {
                count: d.ids.len(),
                from_here: d.from == Pane::File,
            });
            let mut state = std::mem::take(&mut self.file_table);
            let can_drop = |_: &Row, zone: DropZone| zone == DropZone::Row && !filtering;
            let out = table::show(
                ui,
                &mut state,
                TableView {
                    id: "file",
                    rows,
                    on_synth: None,
                    active: self.active_pane == Pane::File,
                    show_compare: self.comparing && !self.synth_patches.is_empty(),
                    query: &query,
                    empty_text: &empty,
                    dragging,
                    can_drop: &can_drop,
                    drop_at_end: !filtering,
                    palette: &p,
                },
            );
            self.file_table = state;
            self.table_events(Pane::File, rows, out.events);
            self.handle_drop(ui, Pane::File, rows, out.drop_target);
        });
    }

    fn patch_of(&self, pane: Pane, row: &Row) -> Option<Patch> {
        match pane {
            Pane::Synth => self.synth_patches.get(&row.location).cloned(),
            Pane::File => self
                .file_patches
                .iter()
                .find(|p| Some(p.id) == row.id)
                .cloned(),
        }
    }

    fn table_events(&mut self, pane: Pane, rows: &[Row], events: Vec<TableEvent>) {
        for event in events {
            match event {
                TableEvent::Focus => self.active_pane = pane,
                TableEvent::ToggleFavourite(i) => {
                    if let Some(patch) = self.patch_of(pane, &rows[i]) {
                        self.toggle_favourite(&[patch]);
                    }
                }
                TableEvent::TagClicked(tag) => self.show_tag(pane, &tag),
                TableEvent::Pick(i) => {
                    if pane == Pane::Synth {
                        self.pick(&rows[i].location);
                    }
                }
                TableEvent::Activate(i) => {
                    let patch = self.patch_of(pane, &rows[i]);
                    if self.connected && self.busy.is_none() {
                        self.audition(patch);
                    }
                }
                TableEvent::ContextMenu(pos) => {
                    self.active_pane = pane;
                    self.context_menu = Some(ContextMenu { pane, pos });
                }
                TableEvent::DragStart(ids) => {
                    let label = match ids.as_slice() {
                        [id] => rows
                            .iter()
                            .find(|r| r.id == Some(*id))
                            .map_or_else(String::new, |r| format!("{}  {}", r.location, r.name)),
                        _ => plan::count(ids.len(), "patch", "patches"),
                    };
                    self.drag = Some(Drag {
                        ids,
                        from: pane,
                        label,
                    });
                }
            }
        }
    }

    /// A drag let go over a pane.
    fn handle_drop(&mut self, ui: &Ui, pane: Pane, rows: &[Row], target: Option<DropTarget>) {
        let Some(target) = target else { return };
        if !ui.input(|i| i.pointer.any_released()) {
            return;
        }
        let Some(drag) = self.drag.take() else { return };
        let same_table = drag.from == pane;
        let copy = ui.input(|i| i.modifiers.command || i.modifiers.ctrl);
        if self.busy.is_some() {
            return;
        }
        match (pane, target) {
            (Pane::Synth, DropTarget::Row(i, zone)) => {
                let location = rows[i].location.clone();
                self.drop_on_synth(&location, &drag.ids, zone, same_table, copy);
            }
            (Pane::File, DropTarget::Row(i, _)) => {
                self.drop_on_file(rows[i].id, drag.ids, same_table, copy)
            }
            (Pane::File, DropTarget::End) => self.drop_on_file(None, drag.ids, same_table, copy),
            (Pane::Synth, DropTarget::End) => {}
        }
    }

    /// What is dragged, next to the pointer.
    fn drag_overlay(&mut self, ctx: &egui::Context) {
        let Some(drag) = &self.drag else { return };
        let p = self.palette;
        let copy = ctx.input(|i| i.modifiers.command || i.modifiers.ctrl);
        ctx.set_cursor_icon(if copy {
            CursorIcon::Copy
        } else {
            CursorIcon::Grabbing
        });
        let Some(pos) = ctx.pointer_latest_pos() else {
            return;
        };
        egui::Area::new(Id::unique("drag-label"))
            .order(Order::Tooltip)
            .fixed_pos(pos + Vec2::new(14.0, 10.0))
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.accent)
                    .corner_radius(5)
                    .inner_margin(Margin::symmetric(10, 4))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(&drag.label)
                                .size(style::TABLE)
                                .color(p.on_accent),
                        );
                    });
            });
    }

    // ───────────────────────────── Right-click menu ─────────────────────────────

    fn context_menu(&mut self, ctx: &egui::Context) {
        let Some(menu) = &self.context_menu else {
            return;
        };
        let (pane, pos) = (menu.pane, menu.pos);
        let p = self.palette;
        let patches = self.selected_in(pane);
        let one = patches.len() == 1;
        let some = !patches.is_empty();
        let busy = self.busy.is_some();
        let rename_blocked = self.rename_blocked(pane, &patches);

        enum Act {
            Audition,
            SelectOnSynth,
            Rename,
            Cleanify,
            ReRead,
            Init,
            Renumber,
            Remove,
            Favourite,
            Tags,
            SaveSelected,
            AddToList,
            SaveSeparately,
            Write,
        }
        /// Label, shortcut, enabled, tooltip, action; None draws a line.
        type Item<'a> = Option<(String, &'a str, bool, String, Act)>;
        let mut items: Vec<Item> = vec![Some((
            "Audition".into(),
            "",
            self.connected && one,
            if !self.connected {
                "Connect to the Prophet 12 first".into()
            } else if one {
                String::new()
            } else {
                "Select exactly one patch".into()
            },
            Act::Audition,
        ))];
        if pane == Pane::Synth {
            let blocked = self.select_blocked();
            items.push(Some((
                "Select on synth".into(),
                "",
                one && !busy && blocked.is_none(),
                blocked
                    .unwrap_or(if one {
                        "Go to this program on the synth, as from its panel"
                    } else {
                        "Select exactly one patch"
                    })
                    .into(),
                Act::SelectOnSynth,
            )));
        }
        items.extend([
            None,
            Some((
                if one { "Rename…".into() } else { format!("Rename {}…", patches.len()) },
                "F2",
                rename_blocked.is_none(),
                rename_blocked.unwrap_or("").into(),
                Act::Rename,
            )),
            Some((
                "Cleanify names…".into(),
                "",
                rename_blocked.is_none(),
                rename_blocked.unwrap_or("Tidy ALL-CAPS names, e.g. “BOF COOL PAD” → “Bof Cool Pad”, “DISTPAD” → “DistPad”").into(),
                Act::Cleanify,
            )),
        ]);
        if pane == Pane::Synth {
            let init_blocked = self.init_blocked(&patches);
            items.push(Some((
                "Re-read from synth".into(),
                "R",
                self.connected && !busy,
                if self.connected {
                    "Read these slots again, e.g. after saving an edit on the synth".into()
                } else {
                    "Connect to the Prophet 12 first".into()
                },
                Act::ReRead,
            )));
            items.push(Some((
                if one {
                    "Initialize…".into()
                } else {
                    format!("Initialize {}…", patches.len())
                },
                "",
                init_blocked.is_none(),
                init_blocked
                    .unwrap_or("Replace with the Basic Patch, named “Init Patch”")
                    .into(),
                Act::Init,
            )));
        } else {
            items.push(Some((
                "Renumber…".into(),
                "",
                !self.file_patches.is_empty(),
                "Give the list (or the selected patches) consecutive User slots, e.g. to plan a bank".into(),
                Act::Renumber,
            )));
            items.push(Some((
                if one {
                    "Remove from list".into()
                } else {
                    format!("Remove {} from list", patches.len())
                },
                "Del",
                some,
                "Take them out of this list; the file on disk changes only when you save".into(),
                Act::Remove,
            )));
        }
        items.push(None);
        let all_favourite = some && patches.iter().all(|x| self.is_favourite(x));
        items.push(Some((
            if all_favourite {
                "Remove from favourites".into()
            } else {
                "Add to favourites".into()
            },
            "F",
            some,
            String::new(),
            Act::Favourite,
        )));
        items.push(Some((
            if one {
                "Tags…".into()
            } else {
                format!("Tags for {}…", patches.len())
            },
            "T",
            some,
            "Add or remove tags, to find patches with #tag in the search box".into(),
            Act::Tags,
        )));
        items.push(None);
        items.push(Some((
            "Save selected…".into(),
            "",
            true,
            String::new(),
            Act::SaveSelected,
        )));
        if pane == Pane::Synth {
            items.push(Some((
                "Add to the File list".into(),
                "",
                some,
                "Copy them into the list in the File pane, to save or compare later".into(),
                Act::AddToList,
            )));
            items.push(Some((
                "Save as separate files…".into(),
                "",
                true,
                String::new(),
                Act::SaveSeparately,
            )));
        } else {
            items.push(Some((
                "Write to synth…".into(),
                "",
                self.connected,
                if self.connected {
                    String::new()
                } else {
                    "Connect to the Prophet 12 first".into()
                },
                Act::Write,
            )));
        }

        let mut chosen = None;
        let area = egui::Area::new(Id::unique("context-menu"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(MENU_WIDTH);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for item in items {
                        let Some((label, shortcut, enabled, tip, act)) = item else {
                            ui.add_space(4.0);
                            let (rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 1.0),
                                Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                rect.shrink2(Vec2::new(6.0, 0.0)),
                                0.0,
                                p.border,
                            );
                            ui.add_space(4.0);
                            continue;
                        };
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(MENU_WIDTH, 26.0), Sense::click());
                        let hovered = response.hovered() && enabled;
                        if hovered {
                            ui.painter().rect_filled(rect, 4.0, p.accent);
                        }
                        let colour = if hovered {
                            p.on_accent
                        } else if enabled {
                            p.text
                        } else {
                            p.text.gamma_multiply(0.5)
                        };
                        ui.painter().text(
                            rect.left_center() + Vec2::new(10.0, 0.0),
                            Align2::LEFT_CENTER,
                            &label,
                            style::body(style::TABLE),
                            colour,
                        );
                        if !shortcut.is_empty() {
                            ui.painter().text(
                                rect.right_center() - Vec2::new(10.0, 0.0),
                                Align2::RIGHT_CENTER,
                                shortcut,
                                style::mono(style::TINY),
                                colour.gamma_multiply(0.7),
                            );
                        }
                        let response = if tip.is_empty() {
                            response
                        } else {
                            response.on_hover_text(&tip)
                        };
                        if response.clicked() && enabled {
                            chosen = Some(act);
                        }
                    }
                });
            });
        let clicked_outside = ctx.input(|i| i.pointer.any_pressed())
            && !ctx
                .pointer_latest_pos()
                .is_some_and(|pos| area.response.rect.contains(pos));
        let escape = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if chosen.is_some() || clicked_outside || escape {
            self.context_menu = None;
        }
        let Some(act) = chosen else { return };
        match act {
            Act::Audition => self.audition(patches.first().cloned()),
            Act::SelectOnSynth => {
                if let Some(Ok(slot)) = patches.first().map(|p| p.slot().parse()) {
                    self.select_on_synth(slot);
                }
            }
            Act::Rename => self.start_rename(pane),
            Act::Cleanify => self.start_cleanify(pane),
            Act::ReRead => self.re_read(&patches),
            Act::Init => self.start_init(&patches),
            Act::Renumber => self.start_renumber(),
            Act::Remove => self.remove_from_list(&patches),
            Act::Favourite => self.toggle_favourite(&patches),
            Act::Tags => self.dialog = Some(Dialog::tags(patches)),
            Act::SaveSelected => self.save_selected(&patches),
            Act::AddToList => self.add_to_list(patches.iter().map(|p| p.id).collect(), None),
            Act::SaveSeparately => self.save_separately(&patches),
            Act::Write => self.start_write(patches, None),
        }
    }

    // ───────────────────────────── Keyboard ─────────────────────────────

    pub fn rows(&self, pane: Pane) -> Vec<Row> {
        let l = self.lookups();
        match pane {
            Pane::Synth => self.synth_rows(&l),
            Pane::File => self.file_rows(&l),
        }
    }

    pub fn table_mut(&mut self, pane: Pane) -> &mut table::TableState {
        match pane {
            Pane::Synth => &mut self.synth_table,
            Pane::File => &mut self.file_table,
        }
    }

    /// After the cursor moved: select the patch it landed on on the synth, or
    /// audition it, if asked to.
    fn after_move(&mut self) {
        if self.settings.follow_list && self.active_pane == Pane::Synth {
            if let [patch] = self.selected_in(Pane::Synth).as_slice() {
                self.pick(patch.slot());
            }
            return;
        }
        if self.settings.audition.on_move && self.connected && self.busy.is_none() {
            let patch = self.selected_in(self.active_pane).into_iter().next();
            self.audition(patch);
        }
    }

    /// Zoom keys and Ctrl+wheel, from the key typed so they work on any keyboard layout.
    fn zoom_keys(&mut self, ctx: &egui::Context) {
        let mut direction = None;
        ctx.input_mut(|i| {
            for (key, d) in [
                (Key::Plus, 1),
                (Key::Equals, 1),
                (Key::Minus, -1),
                (Key::Num0, 0),
            ] {
                if i.consume_key(Modifiers::COMMAND, key)
                    || i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, key)
                {
                    direction = Some(d);
                }
            }
            for event in &i.events {
                if let egui::Event::MouseWheel {
                    delta, modifiers, ..
                } = event
                    && modifiers.command
                    && delta.y != 0.0
                {
                    direction = Some(if delta.y > 0.0 { 1 } else { -1 });
                }
            }
        });
        if let Some(d) = direction {
            self.zoom(d);
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        let pressed = |key: Key, mods: Modifiers| ctx.input_mut(|i| i.consume_key(mods, key));
        if pressed(Key::Num1, Modifiers::COMMAND) {
            self.show_page(Page::Patches);
        }
        if pressed(Key::Num2, Modifiers::COMMAND) {
            self.show_page(Page::Controls);
        }
        // Menu shortcuts.
        let shortcuts = [
            (Key::N, Modifiers::COMMAND, MenuItem::NewList),
            (Key::O, Modifiers::COMMAND, MenuItem::Open),
            (
                Key::S,
                Modifiers::COMMAND | Modifiers::SHIFT,
                MenuItem::SaveAs,
            ),
            (Key::S, Modifiers::COMMAND, MenuItem::Save),
            (Key::B, Modifiers::COMMAND, MenuItem::Backup),
            (Key::K, Modifiers::COMMAND, MenuItem::Keyboard),
            (Key::Comma, Modifiers::COMMAND, MenuItem::Preferences),
            (Key::Q, Modifiers::COMMAND, MenuItem::Quit),
            (
                Key::A,
                Modifiers::COMMAND | Modifiers::SHIFT,
                MenuItem::Appearance,
            ),
            (Key::F11, Modifiers::NONE, MenuItem::Zen),
            (Key::F5, Modifiers::NONE, MenuItem::ReadAgain),
            (Key::F1, Modifiers::NONE, MenuItem::UserGuide),
        ];
        for (key, mods, item) in shortcuts {
            if pressed(key, mods) {
                return self.menu_action(item);
            }
        }
        // The rest belong to the patch lists, which the Controls page hides.
        if self.page == Page::Controls {
            return;
        }
        if pressed(Key::F, Modifiers::COMMAND) {
            let id = search_id(self.active_pane);
            ctx.memory_mut(|m| m.request_focus(id));
            let text = match self.active_pane {
                Pane::Synth => &self.synth_search,
                Pane::File => &self.file_search,
            };
            if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
                let end = egui::text::CCursor::new(text.chars().count());
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::two(
                        egui::text::CCursor::new(0),
                        end,
                    )));
                state.store(ctx, id);
            }
            return;
        }
        if pressed(Key::F2, Modifiers::NONE) {
            return self.start_rename(self.active_pane);
        }
        // The rest work on the active pane's list, not while typing in a search box.
        let typing = ctx
            .memory(|m| m.focused())
            .is_some_and(|id| id == search_id(Pane::Synth) || id == search_id(Pane::File));
        if typing {
            return;
        }
        let pane = self.active_pane;
        if pressed(Key::Z, Modifiers::COMMAND) {
            return self.undo();
        }
        if pressed(Key::PageUp, Modifiers::COMMAND) {
            return self.switch_bank(-1);
        }
        if pressed(Key::PageDown, Modifiers::COMMAND) {
            return self.switch_bank(1);
        }
        let moves = [
            (Key::ArrowUp, Move::By(-1)),
            (Key::ArrowDown, Move::By(1)),
            (Key::Home, Move::First),
            (Key::End, Move::Last),
            (Key::PageUp, Move::PageUp),
            (Key::PageDown, Move::PageDown),
        ];
        for (key, by) in moves {
            // Shift first: a key without modifiers also matches it with Shift held.
            for extend in [true, false] {
                let mods = if extend {
                    Modifiers::SHIFT
                } else {
                    Modifiers::NONE
                };
                if pressed(key, mods) {
                    let rows = self.rows(pane);
                    let moved = self.table_mut(pane).move_cursor(&rows, by, extend);
                    if moved && !extend {
                        self.after_move();
                    }
                    return;
                }
            }
        }
        if pressed(Key::ArrowLeft, Modifiers::NONE) {
            self.active_pane = Pane::Synth;
        } else if pressed(Key::ArrowRight, Modifiers::NONE) {
            self.active_pane = Pane::File;
        } else if pressed(Key::A, Modifiers::COMMAND) {
            let rows = self.rows(pane);
            self.table_mut(pane).select_all(&rows);
        } else if pressed(Key::Escape, Modifiers::NONE) {
            self.table_mut(pane).clear_selection();
        } else if pressed(Key::Space, Modifiers::NONE) {
            if self.connected && self.busy.is_none() {
                let patch = self.selected_in(pane).into_iter().next();
                self.audition(patch);
            }
        } else if pane == Pane::File && pressed(Key::Enter, Modifiers::NONE) {
            if self.connected && self.busy.is_none() {
                let patches = self.selected_in(Pane::File);
                self.start_write(patches, None);
            }
        } else if pressed(Key::F, Modifiers::NONE) {
            let patches = self.selected_in(pane);
            self.toggle_favourite(&patches);
        } else if pane == Pane::Synth && pressed(Key::R, Modifiers::NONE) {
            if self.busy.is_none() {
                let patches = self.selected_in(Pane::Synth);
                self.re_read(&patches);
            }
        } else if pressed(Key::T, Modifiers::NONE) {
            let patches = self.selected_in(pane);
            if !patches.is_empty() {
                self.dialog = Some(Dialog::tags(patches));
            }
        } else if pressed(Key::Delete, Modifiers::NONE) {
            let patches = self.selected_in(pane);
            match pane {
                Pane::File => self.remove_from_list(&patches),
                Pane::Synth => self.start_init(&patches),
            }
        }
    }
}

/// The empty-list text for a search and the ★ filter.
fn no_match(search: &str, fav_only: bool) -> String {
    let query = search.trim();
    if query.is_empty() {
        "No favourites here yet. Click ☆ next to a patch, or press F, to mark one.".into()
    } else {
        format!(
            "No {} match “{query}”.",
            if fav_only { "favourites" } else { "patches" }
        )
    }
}

fn rename_tip(what: &str, blocked: Option<&str>) -> String {
    match blocked {
        Some(why) => format!("{what}\n\n{why}"),
        None => what.to_string(),
    }
}

/// A label `width` wide at the left, cut short with … where it doesn't fit.
fn left_label(ui: &mut Ui, width: f32, text: RichText) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 18.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_width(width);
            ui.add(egui::Label::new(text).truncate());
        },
    );
}

/// `text` cut to `max` characters, ending in … when cut.
fn ellipsize(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_string()
    } else {
        text.chars()
            .take(max - 1)
            .chain(std::iter::once('…'))
            .collect()
    }
}

/// A row with `part(ui, false)` at the left and `part(ui, true)` at the right edge. When the
/// two don't fit side by side (as measured the frame before), the right part goes on a line of
/// its own below, still at the right, and wraps itself if it is still too wide, as the rows
/// of earlier versions wrap.
fn split_row(ui: &mut Ui, id: &str, mut part: impl FnMut(&mut Ui, bool)) {
    let key = Id::unique(("split-row", id));
    let needed: f32 = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(0.0);
    let mut side = |ui: &mut Ui, right: bool| {
        if right {
            right_width(ui, |ui| part(ui, true))
        } else {
            part(ui, false);
            ui.min_rect().width()
        }
    };
    let (left, right) = if needed <= ui.available_width() {
        ui.horizontal(|ui| {
            let left = ui.horizontal(|ui| side(ui, false)).inner;
            let right = ui
                .with_layout(Layout::right_to_left(Align::Center), |ui| side(ui, true))
                .inner;
            (left, right)
        })
        .inner
    } else {
        let left = ui.horizontal(|ui| side(ui, false)).inner;
        let size = Vec2::new(ui.available_width(), ui.spacing().interact_size.y);
        let right = ui
            .allocate_ui_with_layout(
                size,
                Layout::right_to_left(Align::Center).with_main_wrap(true),
                |ui| side(ui, true),
            )
            .inner;
        (left, right)
    };
    ui.ctx()
        .data_mut(|d| d.insert_temp(key, left + right + 16.0));
}

/// [`split_row`] with a closure for each side.
fn two_sides(ui: &mut Ui, id: &str, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    let (mut left, mut right) = (Some(left), Some(right));
    split_row(ui, id, |ui, is_right| {
        if is_right {
            if let Some(right) = right.take() {
                right(ui);
            }
        } else if let Some(left) = left.take() {
            left(ui);
        }
    });
}

/// A pane's footer: the count at the left, which is cut short to leave room for the buttons
/// at the right; when the buttons alone don't fit, they go on a line of their own, wrapping
/// if needed.
const IN_TIP: &str = "MIDI port the app receives from (the synth's output)";
const OUT_TIP: &str = "MIDI port the app sends to (the synth's input)";
const RESCAN_TIP: &str = "Rescan MIDI ports, e.g. after plugging in the synth";

/// A MIDI port as a submenu of the connection menu: "In  name ▸", with the ports to choose from.
fn port_menu(
    ui: &mut Ui,
    label: &str,
    names: &[String],
    chosen: &mut Option<usize>,
    tip: &str,
    busy: bool,
) {
    let current = chosen
        .and_then(|i| names.get(i))
        .map_or_else(|| "—".into(), |n| ellipsize(n, 28));
    ui.add_enabled_ui(!busy, |ui| {
        ui.menu_button(format!("{label:<3}  {current}"), |ui| {
            ui.selectable_value(chosen, None, "—");
            for (i, name) in names.iter().enumerate() {
                ui.selectable_value(chosen, Some(i), name);
            }
        })
        .response
        .on_hover_text(tip);
    });
}

fn footer_row(
    ui: &mut Ui,
    id: &str,
    count: String,
    p: &crate::themes::Palette,
    right: impl FnOnce(&mut Ui),
) {
    // The count is never shortened: when it and the buttons don't fit, the buttons wrap.
    let font = egui::TextStyle::Body.resolve(ui.style());
    let count_width = ui.fonts_mut(|f| f.layout_no_wrap(count.clone(), font, p.muted).size().x)
        + ui.spacing().item_spacing.x;
    let left = |ui: &mut Ui| {
        ui.label(style::muted(count, p));
    };
    let key = Id::unique(("footer-row", id));
    let buttons: f32 = ui.ctx().data(|d| d.get_temp(key)).unwrap_or(0.0);
    let available = ui.available_width();
    let measured = if buttons + count_width <= available {
        egui::Sides::new()
            .shrink_left()
            .truncate()
            .show(ui, left, |ui| right_width(ui, right))
            .1
    } else {
        ui.horizontal(left);
        let size = Vec2::new(available, ui.spacing().interact_size.y);
        let layout = Layout::right_to_left(Align::Center).with_main_wrap(true);
        let (width, height) = ui
            .allocate_ui_with_layout(size, layout, |ui| {
                let width = right_width(ui, right);
                (width, ui.min_rect().height())
            })
            .inner;
        // Wrapped onto more lines: its width says nothing about the width it needs.
        if height > size.y * 1.5 {
            available
        } else {
            width
        }
    };
    ui.ctx().data_mut(|d| d.insert_temp(key, measured));
}

/// Adds `add` to a right-to-left `ui` and returns the width it took, from how far the cursor
/// moved: the `ui`'s own rectangle may span the whole row.
fn right_width(ui: &mut Ui, add: impl FnOnce(&mut Ui)) -> f32 {
    let start = ui.cursor().max.x;
    add(ui);
    (start - ui.cursor().max.x).max(0.0)
}
