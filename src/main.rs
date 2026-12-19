#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app_update;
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
mod user_path;
mod video;

use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        ICON_BIG, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, LoadImageW, SendMessageW, WM_SETICON,
    },
};

// Instructs RivaTuner Statistics Server (RTSS) not to inject or draw an FPS overlay.
#[allow(non_upper_case_globals)]
#[unsafe(no_mangle)]
pub static RTSSHooksCompatibility: u32 = 0;

fn set_taskbar_icon(context: &eframe::CreationContext<'_>) {
    let Ok(handle) = context.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(window) = handle.as_raw() else {
        return;
    };
    // Resource 1 is the shared application icon compiled from packaging/app.rc.
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        if !module.is_null() {
            let icon = LoadImageW(
                module,
                std::ptr::without_provenance(1),
                IMAGE_ICON,
                0,
                0,
                LR_DEFAULTSIZE | LR_SHARED,
            );
            if !icon.is_null() {
                SendMessageW(window.hwnd.get() as _, WM_SETICON, ICON_BIG as _, icon as _);
            }
        }
    }
}

fn main() -> eframe::Result {
    app_update::cleanup_after_launch();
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
        Box::new(move |cc| {
            set_taskbar_icon(cc);
            Ok(Box::new(ui::App::new(cc, &ui_icon)))
        }),
    )
}
