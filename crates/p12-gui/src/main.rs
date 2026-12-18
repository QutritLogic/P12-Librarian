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
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("P12 Librarian")
        .with_app_id("p12-librarian")
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([960.0, 600.0]);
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
