use std::{
    env,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use crate::process::{Job, hidden};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ytdlp,
    Ffmpeg,
    Ffprobe,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Ytdlp, Self::Ffmpeg, Self::Ffprobe];

    pub fn name(self) -> &'static str {
        match self {
            Self::Ytdlp => "yt-dlp",
            Self::Ffmpeg => "FFmpeg",
            Self::Ffprobe => "FFprobe",
        }
    }

    pub fn executable(self) -> &'static str {
        match self {
            Self::Ytdlp => "yt-dlp.exe",
            Self::Ffmpeg => "ffmpeg.exe",
            Self::Ffprobe => "ffprobe.exe",
        }
    }
}

#[derive(Clone, Default, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Overrides {
    ytdlp: Option<PathBuf>,
    ffmpeg: Option<PathBuf>,
    ffprobe: Option<PathBuf>,
}

impl Overrides {
    pub fn get(&self, kind: Kind) -> Option<&Path> {
        match kind {
            Kind::Ytdlp => self.ytdlp.as_deref(),
            Kind::Ffmpeg => self.ffmpeg.as_deref(),
            Kind::Ffprobe => self.ffprobe.as_deref(),
        }
    }

    pub fn set(&mut self, kind: Kind, path: Option<PathBuf>) {
        *match kind {
            Kind::Ytdlp => &mut self.ytdlp,
            Kind::Ffmpeg => &mut self.ffmpeg,
            Kind::Ffprobe => &mut self.ffprobe,
        } = path;
    }
}

#[derive(Clone)]
pub struct Tool {
    pub path: PathBuf,
    pub version: String,
    pub source: &'static str,
}

#[derive(Clone, Default)]
pub struct Tools {
    pub rows: [Option<Tool>; 3],
    pub issues: [String; 3],
    pub runtime: Option<(&'static str, Tool)>,
}

fn locations() -> Vec<(&'static str, PathBuf)> {
    let install_dir = env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_owned));
    let mut locations = Vec::new();
    if let Some(dir) = install_dir {
        locations.push(("App tools folder", dir.join("tools")));
        locations.push(("App folder", dir));
    }
    for (var, dirs) in [
        (
            "LOCALAPPDATA",
            &[
                "Microsoft/WinGet/Links",
                "Microsoft/WindowsApps",
                "Programs/yt-dlp",
                "Programs/ffmpeg/bin",
            ][..],
        ),
        (
            "USERPROFILE",
            &[
                "scoop/shims",
                "scoop/apps/ffmpeg/current/bin",
                "scoop/apps/yt-dlp/current",
                ".local/bin",
            ],
        ),
        ("ProgramData", &["chocolatey/bin"]),
        ("ProgramFiles", &["ffmpeg/bin", "yt-dlp", "nodejs"]),
        (
            "SystemDrive",
            &[
                "/ffmpeg/bin",
                "/tools/ffmpeg/bin",
                "/tools/yt-dlp",
                "/msys64/ucrt64/bin",
                "/msys64/mingw64/bin",
            ],
        ),
    ] {
        if let Some(base) = env::var_os(var) {
            locations.extend(dirs.iter().map(|dir| {
                (
                    "Common install folder",
                    PathBuf::from(&base).join(dir.trim_start_matches('/')),
                )
            }));
        }
    }
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let packages = PathBuf::from(local).join("Microsoft/WinGet/Packages");
        for entry in std::fs::read_dir(packages).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if ["ffmpeg", "yt-dlp", "deno"]
                .iter()
                .any(|tool| name.contains(tool))
            {
                let path = entry.path();
                locations.push(("WinGet package", path.clone()));
                locations.push(("WinGet package", path.join("bin")));
                for subdir in std::fs::read_dir(path).into_iter().flatten().flatten() {
                    locations.push(("WinGet package", subdir.path().join("bin")));
                }
            }
        }
    }
    locations
}

fn configured_path() -> impl Iterator<Item = PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr};
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegGetValueW,
    };
    let keys = [
        (
            HKEY_LOCAL_MACHINE,
            windows_sys::w!("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment"),
        ),
        (HKEY_CURRENT_USER, windows_sys::w!("Environment")),
    ];
    let mut folders = Vec::new();
    for (key, subkey) in keys {
        let mut buffer = vec![0u16; 32768];
        let mut size = (buffer.len() * size_of::<u16>()) as u32;
        // The registry API expands environment strings into this writable UTF-16 buffer.
        let status = unsafe {
            RegGetValueW(
                key,
                subkey,
                windows_sys::w!("Path"),
                RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
                ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status == 0 && size >= 2 {
            let units = (size as usize / size_of::<u16>()).saturating_sub(1);
            let value = OsString::from_wide(&buffer[..units]);
            folders.extend(env::split_paths(&value).filter(|dir| dir.is_absolute()));
        }
    }
    folders.into_iter()
}

fn path_dirs() -> Vec<PathBuf> {
    env::var_os("PATH")
        .map(|value| {
            env::split_paths(&value)
                .filter(|dir| dir.is_absolute())
                .collect()
        })
        .unwrap_or_default()
}

fn probe(path: &Path, argument: &str, prefix: &str) -> Result<String, String> {
    let mut command = hidden(path);
    command
        .arg(argument)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let job = Job::new().map_err(|error| error.to_string())?;
    let mut child = job.spawn(&mut command).map_err(|error| error.to_string())?;
    let stdout = child.stdout.take().expect("piped stdout");
    let output = thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.take(64 * 1024).read_to_end(&mut bytes);
        bytes
    });
    let deadline = Instant::now() + Duration::from_secs(8);
    let success = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(35)),
            _ => {
                job.terminate();
                let _ = child.wait();
                break false;
            }
        }
    };
    drop(job);
    let output = output.join().unwrap_or_default();
    let line = String::from_utf8_lossy(&output);
    let line = line.lines().next().unwrap_or_default().trim();
    let valid = if prefix.is_empty() {
        line.bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_digit())
            && line.contains('.')
    } else {
        line.starts_with(prefix)
    };
    if success && valid {
        Ok(line
            .split(" Copyright")
            .next()
            .unwrap_or(line)
            .chars()
            .take(110)
            .collect())
    } else {
        Err("The executable failed its version check. Choose a working build.".into())
    }
}

fn find(
    choices: Vec<(&'static str, PathBuf)>,
    argument: &str,
    prefix: &str,
) -> (Option<Tool>, String) {
    let mut issue = "Executable not found. Locate it or install the tool.".to_owned();
    let mut seen = std::collections::HashSet::new();
    for (source, path) in choices {
        if !path.is_file() || !seen.insert(path.to_string_lossy().to_lowercase()) {
            continue;
        }
        match probe(&path, argument, prefix) {
            Ok(version) => {
                return (
                    Some(Tool {
                        path,
                        version,
                        source,
                    }),
                    String::new(),
                );
            }
            Err(error) => issue = error,
        }
    }
    (None, issue)
}

impl Tools {
    pub fn detect(settings: &Overrides) -> Self {
        let path = path_dirs();
        let configured: Vec<_> = configured_path().collect();
        let extra = locations();
        let candidates = |name: &str| -> Vec<_> {
            path.iter()
                .map(|dir| ("On PATH", dir.join(name)))
                .chain(
                    configured
                        .iter()
                        .map(|dir| ("Windows PATH", dir.join(name))),
                )
                .chain(extra.iter().map(|(source, dir)| (*source, dir.join(name))))
                .collect()
        };
        let mut tools = Self::default();
        for (index, kind) in Kind::ALL.into_iter().enumerate() {
            let mut choices = candidates(kind.executable());
            if let Some(file) = settings.get(kind) {
                choices = vec![("Selected file", file.to_owned())];
            } else if kind == Kind::Ffprobe
                && let Some(dir) = tools.get(Kind::Ffmpeg).and_then(|tool| tool.path.parent())
            {
                choices.insert(
                    0,
                    (
                        if path.contains(&dir.to_owned()) {
                            "On PATH"
                        } else {
                            "Beside FFmpeg"
                        },
                        dir.join(kind.executable()),
                    ),
                );
            }
            let (argument, prefix) = match kind {
                Kind::Ytdlp => ("--version", ""),
                Kind::Ffmpeg => ("-version", "ffmpeg version "),
                Kind::Ffprobe => ("-version", "ffprobe version "),
            };
            (tools.rows[index], tools.issues[index]) = find(choices, argument, prefix);
        }
        for (runtime, file, prefix) in [("deno", "deno.exe", "deno "), ("node", "node.exe", "v")] {
            if let (Some(tool), _) = find(candidates(file), "--version", prefix) {
                tools.runtime = Some((runtime, tool));
                break;
            }
        }
        tools
    }

    pub fn get(&self, kind: Kind) -> Option<&Tool> {
        self.rows[match kind {
            Kind::Ytdlp => 0,
            Kind::Ffmpeg => 1,
            Kind::Ffprobe => 2,
        }]
        .as_ref()
    }

    pub fn ready(&self) -> bool {
        self.rows.iter().all(Option::is_some)
    }

    pub fn downloader(&self) -> Command {
        let ytdlp = self.get(Kind::Ytdlp).expect("verified yt-dlp");
        let mut cmd = hidden(&ytdlp.path);
        cmd.args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--encoding",
            "utf-8",
            "--socket-timeout",
            "20",
        ]);
        let ffmpeg = self.get(Kind::Ffmpeg).expect("verified FFmpeg");
        let ffprobe = self.get(Kind::Ffprobe).expect("verified FFprobe");
        if ffmpeg.path.parent() == ffprobe.path.parent()
            && ffmpeg
                .path
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("ffmpeg.exe"))
            && ffprobe
                .path
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("ffprobe.exe"))
            && let Some(dir) = ffmpeg.path.parent()
        {
            cmd.arg("--ffmpeg-location").arg(dir);
        } else {
            let dirs = [ffmpeg.path.parent(), ffprobe.path.parent()]
                .into_iter()
                .flatten()
                .map(Path::to_owned);
            if let Ok(path) = env::join_paths(dirs.chain(path_dirs()).chain(configured_path())) {
                cmd.env("PATH", path);
            }
        }
        if let Some((runtime, tool)) = &self.runtime {
            cmd.arg("--js-runtimes")
                .arg(format!("{runtime}:{}", tool.path.display()));
        }
        cmd
    }
}
