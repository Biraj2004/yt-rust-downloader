#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod dialog;
mod download;
mod managed;
mod placement;
mod process;
mod request;
mod settings;
mod storage;
mod tools;
mod ui;
mod video;

use eframe::egui;

// Instructs RivaTuner Statistics Server (RTSS) not to inject or draw an FPS overlay.
#[allow(non_upper_case_globals)]
#[unsafe(no_mangle)]
pub static RTSSHooksCompatibility: u32 = 0;

fn main() -> eframe::Result {
    // The shell uses the same identity as the Start menu shortcut.
    unsafe {
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(windows_sys::w!(
            "Biraj2004.YTRustDownloader"
        ));
    }
    let bitmap = image::load_from_memory(include_bytes!("../docs/assets/icon.png"))
        .expect("valid embedded app icon")
        .into_rgba8();
    let (width, height) = bitmap.dimensions();
    let ui_icon = egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        bitmap.as_raw(),
    );
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(placement::DEFAULT_SIZE)
            .with_icon(egui::IconData {
                rgba: bitmap.into_raw(),
                width,
                height,
            }),
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        ..Default::default()
    };
    eframe::run_native(
        "YT Rust Downloader",
        options,
        Box::new(move |cc| Ok(Box::new(ui::App::new(cc, &ui_icon)))),
    )
}
