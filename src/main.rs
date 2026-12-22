#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod model;
mod monitor;
mod ui;
mod windows;

use eframe::egui;

fn main() -> eframe::Result {
    #[cfg(not(feature = "screenshots"))]
    let size = [1240., 760.];
    #[cfg(feature = "screenshots")]
    let size = if std::env::args().any(|a| a == "--narrow") {
        [960., 600.]
    } else {
        [1280., 800.]
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Диспетчер задач — Dispecher")
            .with_icon(ui::app_icon())
            .with_decorations(false)
            .with_inner_size(size)
            .with_min_inner_size([850., 510.]),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Dispecher",
        options,
        Box::new(|cc| Ok(Box::new(ui::App::new(&cc.egui_ctx)))),
    )
}
