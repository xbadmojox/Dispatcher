#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod control;
mod icon;
mod language;
mod metrics;
mod model;
mod monitor;
mod startup;
mod ui;
mod updates;
mod windows;

use eframe::egui;
use language::{DICTIONARY, Localization};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args_os().skip(1).eq([metrics::ARG]) {
        return Ok(metrics::start()?);
    }
    control::run_helper();
    #[cfg(not(feature = "screenshots"))]
    let Some(_instance) = windows::single_instance()? else {
        return Ok(());
    };
    let path = std::env::current_exe()
        .expect("current_exe")
        .with_file_name(DICTIONARY);
    let preference = std::env::var_os("LOCALAPPDATA").map(|dir| {
        std::path::PathBuf::from(dir)
            .join("Dispecher")
            .join("language.txt")
    });
    let locale = match Localization::load(&path, preference, &windows::ui_language()) {
        Ok(locale) => locale,
        Err(error) => {
            use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
            let message = windows::wide(format!("{}\n\n{error}", path.display()));
            unsafe {
                MessageBoxW(
                    std::ptr::null_mut(),
                    message.as_ptr(),
                    windows::wide("Dispatcher").as_ptr(),
                    MB_ICONERROR,
                );
            }
            std::process::exit(1);
        }
    };
    #[cfg(feature = "screenshots")]
    let locale = {
        let mut locale = locale;
        let id = if std::env::args().any(|a| a == "--english") {
            "en"
        } else {
            "ru"
        };
        locale.current = locale
            .languages
            .iter()
            .position(|l| l.id == id)
            .unwrap_or_default();
        locale
    };
    #[cfg(not(feature = "screenshots"))]
    let size = [1240., 760.];
    #[cfg(feature = "screenshots")]
    let size = if std::env::args().any(|a| a == "--minimum") {
        [850., 510.]
    } else if std::env::args().any(|a| a == "--narrow") {
        [960., 600.]
    } else {
        [1280., 800.]
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(&locale.text().title)
            .with_icon(ui::app_icon())
            .with_decorations(false)
            .with_inner_size(size)
            .with_min_inner_size([850., 510.]),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Dispatcher",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(&cc.egui_ctx, locale)))),
    )?;
    Ok(())
}
