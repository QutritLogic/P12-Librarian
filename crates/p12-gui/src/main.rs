//! P12 Librarian, the egui version: a patch librarian for the Sequential
//! Prophet 12, with the same design as the Tauri app.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backend;
mod dialogs;
mod paths;
mod plan;
mod settings;
mod sheet;
mod style;
mod table;
mod tags;
mod themes;
mod view;

use eframe::egui;

fn main() -> eframe::Result {
    let icon = image::load_from_memory(dialogs::ICON).ok().map(|image| {
        let image = image.to_rgba8();
        egui::IconData {
            width: image.width(),
            height: image.height(),
            rgba: image.into_raw(),
        }
    });
    // The window is made before the zoom is set, so its sizes are scaled here; eframe keeps it
    // within the screen.
    let zoom = settings::load().zoom as f32;
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("P12 Librarian")
        .with_app_id("p12-librarian")
        .with_inner_size(app::WINDOW_SIZE * zoom)
        .with_min_inner_size(app::MIN_WINDOW_SIZE * zoom);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "P12 Librarian",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
