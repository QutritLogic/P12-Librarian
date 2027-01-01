//! P12 Studio: an editor and patch librarian for the Sequential Prophet 12, drawn with egui.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod backend;
mod control;
mod dialogs;
mod files;
mod find;
mod keyboard;
mod led;
mod paths;
mod plan;
mod play;
mod settings;
mod sheet;
mod style;
mod table;
mod tags;
mod themes;
mod view;

use eframe::egui;

fn main() -> eframe::Result {
    let started = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let result = run(eframe::Renderer::Glow, &started);
    // Windows without OpenGL 2 (Remote Desktop, virtual machines): open again with wgpu, which
    // uses Direct3D 12. Only if the window never opened, not for an error after using the app.
    #[cfg(windows)]
    if result.is_err() && !started.load(std::sync::atomic::Ordering::Relaxed) {
        return run(eframe::Renderer::Wgpu, &started);
    }
    result
}

/// Opens the window with `renderer`; `started` is set once the app is made.
fn run(
    renderer: eframe::Renderer,
    started: &std::sync::Arc<std::sync::atomic::AtomicBool>,
) -> eframe::Result {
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
        .with_title("P12 Studio")
        .with_app_id("p12-studio")
        .with_inner_size(app::WINDOW_SIZE * zoom)
        .with_min_inner_size(app::MIN_WINDOW_SIZE * zoom);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer,
        ..Default::default()
    };
    let started = std::sync::Arc::clone(started);
    eframe::run_native(
        "P12 Studio",
        options,
        Box::new(move |cc| {
            started.store(true, std::sync::atomic::Ordering::Relaxed);
            Ok(Box::new(app::App::new(cc)))
        }),
    )
}
