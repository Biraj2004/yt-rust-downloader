use super::*;
use std::{env, ffi::OsString, os::windows::ffi::OsStrExt, process::Command, ptr};

use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_ALL_ACCESS, REG_OPTION_NON_VOLATILE,
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegOverridePredefKey,
};

fn click_setup_and_add(ctx: &Context, app: &mut App) {
    let render = |app: &mut App, events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                pos2(0.0, 0.0),
                vec2(1008.0, 560.0),
            )),
            events,
            ..Default::default()
        };
        ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.tools_page(ctx, ui));
        })
    };
    let output = render(app, Vec::new());
    let button = output
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Set up and add to Windows PATH" => {
                Some(shape.shape.visual_bounding_rect().center())
            }
            _ => None,
        })
        .expect("one-click setup action is visible");
    for pressed in [true, false] {
        render(
            app,
            vec![
                egui::Event::PointerMoved(button),
                egui::Event::PointerButton {
                    pos: button,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                },
            ],
        );
    }
    assert!(app.updater.is_some(), "click started setup");
}

struct ProfileRegistry {
    name: Vec<u16>,
    root: HKEY,
}

impl Drop for ProfileRegistry {
    fn drop(&mut self) {
        // Restore the predefined handles before removing the test key.
        unsafe {
            RegOverridePredefKey(HKEY_LOCAL_MACHINE, ptr::null_mut());
            RegOverridePredefKey(HKEY_CURRENT_USER, ptr::null_mut());
            RegCloseKey(self.root);
            RegDeleteTreeW(HKEY_CURRENT_USER, self.name.as_ptr());
        }
    }
}

#[test]
#[ignore = "requires an isolated environment and downloads the Windows tools"]
fn fresh_path_action_smoke() {
    use crate::tools::configured_path;

    let profile = PathBuf::from(env::var_os("LOCALAPPDATA").unwrap());
    assert_eq!(profile.file_name().unwrap(), "Path Smoke Profile");
    assert!(!profile.join("YT Rust Downloader").exists());
    let scratch = tempfile::tempdir().unwrap();
    let key_name = format!(
        "Software\\YT Rust Downloader smoke {}",
        scratch.path().file_name().unwrap().to_string_lossy()
    );
    let mut registry = ProfileRegistry {
        name: OsString::from(key_name).encode_wide().chain([0]).collect(),
        root: ptr::null_mut(),
    };
    unsafe {
        assert_eq!(
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                registry.name.as_ptr(),
                0,
                ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_ALL_ACCESS,
                ptr::null(),
                &mut registry.root,
                ptr::null_mut(),
            ),
            0
        );
        assert_eq!(RegOverridePredefKey(HKEY_LOCAL_MACHINE, registry.root), 0);
        assert_eq!(RegOverridePredefKey(HKEY_CURRENT_USER, registry.root), 0);
    }
    assert_eq!(configured_path().count(), 0);
    let system = PathBuf::from(env::var_os("SystemRoot").unwrap()).join("System32");
    let terminal = |line: &str, path: &std::ffi::OsStr| {
        Command::new(system.join("cmd.exe"))
            .args(["/D", "/C", line])
            .current_dir(&profile)
            .env("PATH", path)
            .output()
            .unwrap()
    };
    for name in ["yt-dlp", "ffmpeg", "ffprobe", "deno"] {
        let output = terminal(&format!("where {name}"), system.as_os_str());
        assert!(
            !output.status.success(),
            "{name} was present before install"
        );
    }

    let ctx = Context::default();
    let mut app = dummy_app(&ctx);
    app.tools = Tools::detect(&app.settings.tools);
    for kind in Kind::ALL {
        if let Some(tool) = app.tools.get(kind) {
            panic!(
                "{} detected before install from {}: {:?}",
                kind.name(),
                tool.source,
                tool.path,
            );
        }
    }
    assert!(app.tools.runtime.is_none());
    click_setup_and_add(&ctx, &mut app);
    let started = Instant::now();
    while app.updater.is_some() || app.scan.is_some() {
        assert!(
            started.elapsed() < Duration::from_secs(220),
            "Tool setup timed out"
        );
        app.poll(&ctx);
        thread::sleep(Duration::from_millis(50));
    }
    println!("{}", app.tools_message);
    assert!(!app.tools_error, "{}", app.tools_message);
    assert!(app.tools.ready());

    let expected = app.tools.command_line_dirs().unwrap();
    let saved: Vec<_> = configured_path().collect();
    assert_eq!(saved.len(), 2);
    assert_eq!(saved.as_slice(), expected.as_slice());
    let shell_path = env::join_paths(std::iter::once(system.clone()).chain(saved)).unwrap();
    for (name, version) in [
        ("yt-dlp", "--version"),
        ("ffmpeg", "-version"),
        ("ffprobe", "-version"),
    ] {
        let output = terminal(&format!("where {name} && {name} {version}"), &shell_path);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let output = String::from_utf8_lossy(&output.stdout);
        let mut lines = output.lines();
        let found = Path::new(lines.next().unwrap());
        let expected_folder = &expected[usize::from(name != "yt-dlp")];
        assert!(user_path::same_dir(
            found.parent().unwrap(),
            expected_folder
        ));
        println!(
            "{name} resolved to {found:?}, version: {}",
            lines.next().unwrap()
        );
    }
}
