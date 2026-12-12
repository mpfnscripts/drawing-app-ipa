//! Free Paint Studio — a free painting app with brushes, layers, selections,
//! adjustments, symmetry and animation.

mod actions;
mod app;
mod brush;
mod dialogs;
mod doc;
mod filters;
mod icons;
mod io;
mod menus;
mod panels;
mod platform;
mod tools;
mod ui;
#[cfg(test)]
mod selftest;

use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let mut shot: Option<PathBuf> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--screenshot" && i + 1 < args.len() {
            shot = Some(PathBuf::from(&args[i + 1]));
            i += 1;
        }
        i += 1;
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Free Paint Studio")
        .with_inner_size([1600.0, 960.0])
        .with_min_inner_size([900.0, 600.0]);
    if shot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    // keep drawing while unfocused (needed for --screenshot)
    // (iOS never returns from the event loop, so this must stay off there)
    options.run_and_return = !cfg!(target_os = "ios");

    #[cfg(target_os = "macos")]
    if shot.is_some() {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|builder| {
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        "Free Paint Studio",
        options,
        Box::new(move |cc| Ok(Box::new(app::PaintApp::new(cc, shot)))),
    )
}
