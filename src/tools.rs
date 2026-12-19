use std::{
    env,
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use crate::{
    managed,
    process::{Job, hidden},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ytdlp,
    Ffmpeg,
    Ffprobe,
    Deno,
}

impl Kind {
    pub const REQUIRED: [Self; 3] = [Self::Ytdlp, Self::Ffmpeg, Self::Ffprobe];
    pub const ALL: [Self; 4] = [Self::Ytdlp, Self::Ffmpeg, Self::Ffprobe, Self::Deno];

    fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ytdlp => "yt-dlp",
            Self::Ffmpeg => "FFmpeg",
            Self::Ffprobe => "FFprobe",
            Self::Deno => "Deno",
        }
    }

    pub fn executable(self) -> &'static str {
        match self {
            Self::Ytdlp => "yt-dlp.exe",
            Self::Ffmpeg => "ffmpeg.exe",
            Self::Ffprobe => "ffprobe.exe",
            Self::Deno => "deno.exe",
        }
    }
}

#[derive(Clone, Default, serde::Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Overrides {
    ytdlp: Option<PathBuf>,
    ffmpeg: Option<PathBuf>,
    ffprobe: Option<PathBuf>,
    deno: Option<PathBuf>,
    managed: [bool; 4],
}

impl Overrides {
    pub fn get(&self, kind: Kind) -> Option<&Path> {
        match kind {
            Kind::Ytdlp => self.ytdlp.as_deref(),
            Kind::Ffmpeg => self.ffmpeg.as_deref(),
            Kind::Ffprobe => self.ffprobe.as_deref(),
            Kind::Deno => self.deno.as_deref(),
        }
    }

    pub fn set(&mut self, kind: Kind, path: Option<PathBuf>) {
        if path.is_some() {
            for sibling in Kind::ALL
                .into_iter()
                .filter(|tool| kind.package().contains(*tool))
            {
                self.managed[sibling.index()] = false;
            }
        } else {
            self.managed[kind.index()] = false;
        }
        *match kind {
            Kind::Ytdlp => &mut self.ytdlp,
            Kind::Ffmpeg => &mut self.ffmpeg,
            Kind::Ffprobe => &mut self.ffprobe,
            Kind::Deno => &mut self.deno,
        } = path;
    }
    pub fn prefer_managed(&mut self, package: managed::Package) {
        for kind in Kind::ALL.into_iter().filter(|kind| package.contains(*kind)) {
            self.set(kind, None);
            self.managed[kind.index()] = true;
        }
    }

    pub fn auto(&mut self, package: managed::Package) {
        for kind in Kind::ALL.into_iter().filter(|kind| package.contains(*kind)) {
            self.set(kind, None);
        }
    }

    pub fn has_override(&self, package: managed::Package) -> bool {
        Kind::ALL.into_iter().any(|kind| {
            package.contains(kind) && (self.get(kind).is_some() || self.managed[kind.index()])
        })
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
    pub rows: [Option<Tool>; 4],
    pub issues: [String; 4],
    pub runtime: Option<(&'static str, Tool)>,
}

fn locations() -> Vec<(&'static str, PathBuf)> {
    let install_dir = env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_owned));
    let mut locations = Vec::new();
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        let ffmpeg = PathBuf::from(&local).join("FFmpeg");
        let mut versions: Vec<_> = std::fs::read_dir(ffmpeg)
            .into_iter()
            .flatten()
            .flatten()
            .collect();
        versions.sort_unstable_by_key(|entry| {
            std::cmp::Reverse(
                entry
                    .metadata()
                    .and_then(|metadata| metadata.modified())
                    .ok(),
            )
        });
        locations.extend(
            versions
                .into_iter()
                .map(|entry| ("User FFmpeg install", entry.path().join("bin"))),
        );
    }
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
                "FFmpeg/bin",
                "Python/bin",
                "Microsoft/WinGet/Links",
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

pub(crate) fn configured_path() -> impl Iterator<Item = PathBuf> {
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

pub fn verify(path: &Path, kind: Kind) -> Result<String, String> {
    let (arg, prefix) = match kind {
        Kind::Ytdlp => ("--version", ""),
        Kind::Ffmpeg => ("-version", "ffmpeg version "),
        Kind::Ffprobe => ("-version", "ffprobe version "),
        Kind::Deno => ("--version", "deno "),
    };
    let version = probe(path, arg, prefix)?;
    if kind == Kind::Deno
        && !supported_version(version.split_whitespace().nth(1).unwrap_or(""), (2, 3))
    {
        return Err("This Deno version is too old for current YouTube extraction.".into());
    }
    Ok(version)
}

fn supported_version(text: &str, minimum: (u32, u32)) -> bool {
    let mut parts = text.trim_start_matches('v').split('.');
    let pair = parts
        .next()
        .and_then(|major| major.parse().ok())
        .zip(parts.next().and_then(|minor| minor.parse().ok()));
    pair.is_some_and(|pair| pair >= minimum)
}

fn windows_candidates(
    configured: &[PathBuf],
    inherited: &[PathBuf],
    name: &str,
) -> impl Iterator<Item = (&'static str, PathBuf)> {
    configured
        .iter()
        .map(move |dir| ("Windows PATH", dir.join(name)))
        .chain(
            inherited
                .iter()
                .map(move |dir| ("Process PATH", dir.join(name))),
        )
}

fn version_order(version: &str) -> Option<(bool, [u32; 4])> {
    let token = version
        .strip_prefix("ffmpeg version ")
        .or_else(|| version.strip_prefix("ffprobe version "))
        .or_else(|| version.strip_prefix("deno "))
        .unwrap_or(version)
        .split_whitespace()
        .next()?
        .trim_start_matches(['v', 'n']);
    let date = token.as_bytes().get(4) == Some(&b'-');
    let delimiter = if date { '-' } else { '.' };
    let mut parts = token.split(delimiter);
    let mut numbers = [0; 4];
    for (index, part) in numbers.iter_mut().enumerate() {
        let Some(value) = parts.next() else {
            if index < 2 {
                return None;
            }
            break;
        };
        let digits: String = value.chars().take_while(char::is_ascii_digit).collect();
        match digits.parse() {
            Ok(number) => *part = number,
            Err(_) if index >= 2 => break,
            Err(_) => return None,
        }
    }
    Some((date, numbers))
}

fn is_newer(candidate: &str, selected: &str) -> bool {
    match (version_order(candidate), version_order(selected)) {
        (Some((family, candidate)), Some((selected_family, selected))) => {
            family == selected_family && candidate > selected
        }
        _ => false,
    }
}

fn find(
    choices: Vec<(&'static str, PathBuf)>,
    preferred_count: usize,
    probe_version: impl Fn(&Path) -> Result<String, String>,
) -> (Option<Tool>, String) {
    let mut issue = "Executable not found. Locate it or install the tool.".to_owned();
    let mut seen = std::collections::HashSet::new();
    let mut best: Option<Tool> = None;
    for (index, (source, path)) in choices.into_iter().enumerate() {
        if best.as_ref().is_some_and(|tool| tool.source != source) {
            break;
        }
        if !path.is_file() || !seen.insert(path.to_string_lossy().to_lowercase()) {
            continue;
        }
        match probe_version(&path) {
            Ok(version) => {
                let candidate = Tool {
                    path,
                    version,
                    source,
                };
                // Windows PATH ties preserve PATH order. Other locations remain fallbacks.
                if index < preferred_count || !matches!(source, "Windows PATH" | "Process PATH") {
                    return (Some(candidate), String::new());
                }
                if best
                    .as_ref()
                    .is_none_or(|current| is_newer(&candidate.version, &current.version))
                {
                    best = Some(candidate);
                }
            }
            Err(error) => issue = error,
        }
    }
    if best.is_some() {
        issue.clear();
    }
    (best, issue)
}

impl Tools {
    pub fn command_line_dirs(&self) -> std::io::Result<[PathBuf; 2]> {
        use std::io::{Error, ErrorKind};

        let folder = |kind: Kind| {
            self.get(kind)
                .and_then(|tool| tool.path.parent())
                .filter(|path| path.is_absolute())
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::NotFound,
                        format!("Set up {} first.", kind.name()),
                    )
                })
        };
        let ytdlp = folder(Kind::Ytdlp)?;
        let ffmpeg = folder(Kind::Ffmpeg)?;
        if !crate::user_path::same_dir(ffmpeg, folder(Kind::Ffprobe)?) {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "FFmpeg and FFprobe must share a folder to add them together. Use the managed FFmpeg copy or locate a matching pair.",
            ));
        }
        Ok([ytdlp.to_owned(), ffmpeg.to_owned()])
    }

    pub fn detect(settings: &Overrides) -> Self {
        let path = path_dirs();
        let configured: Vec<_> = configured_path().collect();
        let extra = locations();
        let candidates = |name: &str| -> Vec<_> {
            windows_candidates(&configured, &path, name)
                .chain(extra.iter().map(|(source, dir)| (*source, dir.join(name))))
                .collect()
        };
        let mut tools = Self::default();
        for kind in Kind::ALL {
            let index = kind.index();
            let mut choices = candidates(kind.executable());
            let mut preferred_count = 0;
            let local = managed::executable(kind);
            if let Some(dir) = (kind == Kind::Ffprobe)
                .then(|| tools.get(Kind::Ffmpeg))
                .flatten()
                .and_then(|tool| tool.path.parent())
            {
                let source = if configured.contains(&dir.to_owned()) {
                    "Windows PATH"
                } else if path.contains(&dir.to_owned()) {
                    "Process PATH"
                } else if tools
                    .get(Kind::Ffmpeg)
                    .is_some_and(|tool| tool.source == "App managed")
                {
                    "App managed"
                } else {
                    "Beside FFmpeg"
                };
                choices.insert(0, (source, dir.join(kind.executable())));
                preferred_count += 1;
            }
            if let Some(local) = local {
                if settings.managed[index] {
                    choices.insert(0, ("App managed", local));
                    preferred_count += 1;
                } else {
                    choices.push(("App managed", local));
                }
            }
            if let Some(file) = settings.get(kind) {
                choices.insert(0, ("Selected file", file.to_owned()));
                preferred_count += 1;
            }
            (tools.rows[index], tools.issues[index]) =
                find(choices, preferred_count, |path| verify(path, kind));
        }
        tools.runtime = tools.get(Kind::Deno).cloned().map(|tool| ("deno", tool));
        if tools.runtime.is_none() {
            let (node, _) = find(candidates("node.exe"), 0, |path| {
                let version = probe(path, "--version", "v")?;
                if !supported_version(&version, (22, 0)) {
                    return Err(
                        "This Node.js version is too old for current YouTube extraction.".into(),
                    );
                }
                Ok(version)
            });
            tools.runtime = node.map(|tool| ("node", tool));
        }
        tools
    }

    pub fn get(&self, kind: Kind) -> Option<&Tool> {
        self.rows[kind.index()].as_ref()
    }

    pub fn issue(&self, kind: Kind) -> &str {
        &self.issues[kind.index()]
    }

    pub fn ready(&self) -> bool {
        Kind::REQUIRED
            .into_iter()
            .all(|kind| self.get(kind).is_some())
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
            if let Ok(path) = env::join_paths(dirs.chain(configured_path()).chain(path_dirs())) {
                cmd.env("PATH", path);
            }
        }
        if let Some((runtime, tool)) = &self.runtime {
            cmd.arg("--no-js-runtimes")
                .arg("--js-runtimes")
                .arg(format!("{runtime}:{}", tool.path.display()));
        }
        cmd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_comparable_path_tool_wins_without_promoting_fallbacks() {
        let root = tempfile::tempdir().unwrap();
        let names = ["old.exe", "updated.exe", "stale.exe"];
        for name in names {
            std::fs::write(root.path().join(name), []).unwrap();
        }
        let choices = vec![
            ("Windows PATH", root.path().join(names[0])),
            ("Windows PATH", root.path().join(names[1])),
            ("Process PATH", root.path().join(names[2])),
        ];
        let (tool, _) = find(choices, 0, |path| {
            match path.file_name().unwrap().to_str().unwrap() {
                "old.exe" => Ok("ffmpeg version 8.9.0-full_build".into()),
                "updated.exe" => Ok("ffmpeg version 8.10.0-full_build".into()),
                _ => panic!("inherited PATH must not be probed when Windows PATH is valid"),
            }
        });
        assert_eq!(tool.unwrap().path, root.path().join(names[1]));
        assert!(is_newer("2026.12.12", "2026.9.8"));
        assert!(!is_newer("ffmpeg version N-123", "ffmpeg version 8.1.1"));
    }

    #[test]
    fn refreshed_windows_path_wins_over_stale_inherited_directory() {
        let current = vec![PathBuf::from(r"C:\New Tools"), PathBuf::from(r"C:\Other")];
        let inherited = vec![PathBuf::from(r"C:\Old Tools")];
        let paths: Vec<_> = windows_candidates(&current, &inherited, "yt-dlp.exe").collect();
        assert_eq!(paths[0], ("Windows PATH", current[0].join("yt-dlp.exe")));
        assert_eq!(paths[2], ("Process PATH", inherited[0].join("yt-dlp.exe")));
        assert!(supported_version("v22.1.0", (22, 0)));
        assert!(!supported_version("v21.99.1", (22, 0)));
    }
}
