use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

use crate::{
    process::{Job, hidden},
    tools::{Kind, verify},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    Ytdlp,
    Ffmpeg,
    Deno,
}

impl Package {
    pub const ALL: [Self; 3] = [Self::Ytdlp, Self::Ffmpeg, Self::Deno];

    pub fn label(self) -> &'static str {
        match self {
            Self::Ytdlp => "yt-dlp",
            Self::Ffmpeg => "FFmpeg + FFprobe",
            Self::Deno => "Deno",
        }
    }

    fn directory(self) -> &'static str {
        match self {
            Self::Ytdlp => "yt-dlp",
            Self::Ffmpeg => "ffmpeg",
            Self::Deno => "deno",
        }
    }

    pub fn contains(self, kind: Kind) -> bool {
        match self {
            Self::Ytdlp => kind == Kind::Ytdlp,
            Self::Ffmpeg => matches!(kind, Kind::Ffmpeg | Kind::Ffprobe),
            Self::Deno => kind == Kind::Deno,
        }
    }
}

impl Kind {
    pub fn package(self) -> Package {
        Package::ALL
            .into_iter()
            .find(|package| package.contains(self))
            .expect("tool package")
    }
}

#[derive(Deserialize, Serialize)]
struct Installed {
    folder: String,
    digest: String,
}

fn base(package: Package) -> io::Result<PathBuf> {
    let local = env::var_os("LOCALAPPDATA")
        .ok_or_else(|| io::Error::other("Local AppData is unavailable."))?;
    Ok(PathBuf::from(local)
        .join("YT Rust Downloader/engines")
        .join(package.directory()))
}

fn current(base: &Path) -> Option<Installed> {
    let bytes = fs::read(base.join("current.json")).ok()?;
    let manifest: Installed = serde_json::from_slice(&bytes).ok()?;
    // A manifest can only name a directory published by this updater.
    let suffix = manifest.folder.strip_prefix("engine-")?;
    is_digest(&manifest.digest).then_some(())?;
    (!suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_alphanumeric()))
        .then_some(manifest)
}

pub fn executable(kind: Kind) -> Option<PathBuf> {
    let path = base(kind.package()).ok()?;
    let release = current(&path)?;
    let file = path.join(release.folder).join(kind.executable());
    file.is_file().then_some(file)
}

pub(crate) fn is_digest(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn system_tool(name: &str) -> io::Result<PathBuf> {
    let root =
        env::var_os("SystemRoot").ok_or_else(|| io::Error::other("SystemRoot is unavailable."))?;
    let path = PathBuf::from(root).join("System32").join(name);
    if !path.is_file() {
        return Err(io::Error::other(format!(
            "Windows {name} is missing. Install the tools manually through the Tools page."
        )));
    }
    Ok(path)
}

fn run(mut command: Command, cancel: &AtomicBool, action: &str) -> io::Result<()> {
    if cancel.load(Ordering::Relaxed) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Tool setup cancelled.",
        ));
    }
    command.stdin(Stdio::null()).stderr(Stdio::null());
    let job = Job::new()?;
    let mut child = job.spawn(&mut command)?;
    let limit = Instant::now() + Duration::from_secs(300);
    loop {
        if cancel.load(Ordering::Relaxed) || Instant::now() > limit {
            job.terminate();
            child.wait()?;
            return Err(if cancel.load(Ordering::Relaxed) {
                io::Error::new(io::ErrorKind::Interrupted, "Tool setup cancelled.")
            } else {
                io::Error::new(io::ErrorKind::TimedOut, format!("{action} timed out."))
            });
        }
        if let Some(status) = child.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(io::Error::other(format!("{action} failed ({status}).")))
            };
        }
        thread::sleep(Duration::from_millis(75));
    }
}

fn fetch(url: &str, output: &Path, max: u64, cancel: &AtomicBool) -> io::Result<()> {
    fetch_with_action(url, output, max, cancel, "Download from the tool publisher")
}

pub(crate) fn fetch_with_action(
    url: &str,
    output: &Path,
    max: u64,
    cancel: &AtomicBool,
    action: &str,
) -> io::Result<()> {
    let mut cmd = hidden(system_tool("curl.exe")?);
    cmd.args([
        "--disable",
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--max-redirs",
        "5",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--connect-timeout",
        "12",
        "--speed-limit",
        "1024",
        "--speed-time",
        "30",
        "--max-time",
        "285",
        "--user-agent",
        concat!("YT-Rust-Downloader/", env!("CARGO_PKG_VERSION")),
        "--max-filesize",
    ])
    .arg(max.to_string())
    .arg("--output")
    .arg(output)
    .arg("--")
    .arg(url)
    .stdout(Stdio::null());
    run(cmd, cancel, action)?;
    if fs::metadata(output)?.len() > max {
        return Err(io::Error::other(
            "The publisher response exceeded its size limit.",
        ));
    }
    Ok(())
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    digest: Option<String>,
}

fn github_asset(
    repo: &str,
    asset_name: impl FnOnce(&str) -> String,
    scratch: &Path,
    cancel: &AtomicBool,
) -> io::Result<(String, String)> {
    let metadata = scratch.join("release.json");
    fetch(
        &format!("https://api.github.com/repos/{repo}/releases/latest"),
        &metadata,
        2 * 1024 * 1024,
        cancel,
    )?;
    let release: Release = serde_json::from_slice(&fs::read(metadata)?)?;
    if release.tag_name.is_empty()
        || !release
            .tag_name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-_".contains(&byte))
    {
        return Err(io::Error::other(
            "The publisher returned an unexpected release tag.",
        ));
    }
    let name = asset_name(&release.tag_name);
    let digest = release
        .assets
        .into_iter()
        .find(|asset| asset.name == name)
        .and_then(|asset| asset.digest)
        .and_then(|digest| digest.strip_prefix("sha256:").map(str::to_owned))
        .filter(|digest| is_digest(digest))
        .ok_or_else(|| {
            io::Error::other("The publisher did not provide a SHA-256 for the Windows x64 file.")
        })?;
    Ok((
        format!(
            "https://github.com/{repo}/releases/download/{}/{name}",
            release.tag_name
        ),
        digest.to_ascii_lowercase(),
    ))
}

fn ffmpeg_asset(scratch: &Path, cancel: &AtomicBool) -> io::Result<(String, String)> {
    const ZIP: &str = "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip";
    let checksum = scratch.join("ffmpeg.sha256");
    fetch(&format!("{ZIP}.sha256"), &checksum, 4096, cancel)?;
    let text = fs::read_to_string(checksum)?;
    let digest = text
        .split_whitespace()
        .next()
        .filter(|hash| is_digest(hash))
        .ok_or_else(|| io::Error::other("The FFmpeg publisher returned an unreadable SHA-256."))?;
    Ok((ZIP.to_owned(), digest.to_ascii_lowercase()))
}

pub(crate) fn verify_digest(
    input: &Path,
    expected: &str,
    scratch: &Path,
    cancel: &AtomicBool,
) -> io::Result<()> {
    let report = scratch.join("digest.txt");
    let mut cmd = hidden(system_tool("certutil.exe")?);
    cmd.arg("-hashfile")
        .arg(input)
        .arg("SHA256")
        .stdout(fs::File::create(&report)?);
    run(cmd, cancel, "Calculate SHA-256")?;
    let bytes = fs::read(report)?;
    let text = String::from_utf8_lossy(&bytes);
    if !text.lines().any(|line| {
        line.split_whitespace()
            .collect::<String>()
            .eq_ignore_ascii_case(expected)
    }) {
        return Err(io::Error::other("The download failed its SHA-256 check."));
    }
    Ok(())
}

fn archive_entry<'a>(listing: &'a str, file: &str, package: Package) -> io::Result<&'a str> {
    let mut matches = listing.lines().filter(|entry| {
        if package == Package::Deno { return *entry == file; }
        let parts: Vec<_> = entry.split('/').collect();
        matches!(parts.as_slice(), [prefix, "bin", name] if *name == file && prefix.starts_with("ffmpeg-")
            && prefix.bytes().all(|byte| byte.is_ascii_alphanumeric() || b".-_".contains(&byte)))
    });
    match (matches.next(), matches.next()) {
        (Some(entry), None) => Ok(entry),
        _ => Err(io::Error::other(format!(
            "The publisher archive has an unexpected {file} path."
        ))),
    }
}

fn unpack(
    package: Package,
    input: &Path,
    stage: &Path,
    scratch: &Path,
    cancel: &AtomicBool,
) -> io::Result<()> {
    let list = scratch.join("archive.txt");
    let tar = system_tool("tar.exe")?;
    let mut command = hidden(&tar);
    command
        .arg("-tf")
        .arg(input)
        .stdout(fs::File::create(&list)?);
    run(command, cancel, "Read publisher archive")?;
    let listing = fs::read_to_string(list)?;
    for kind in Kind::ALL.into_iter().filter(|kind| package.contains(*kind)) {
        let name = kind.executable();
        let entry = archive_entry(&listing, name, package)?;
        let mut command = hidden(&tar);
        command
            .arg("-xOf")
            .arg(input)
            .arg("--")
            .arg(entry)
            .stdout(fs::File::create(stage.join(name))?);
        run(command, cancel, "Extract the selected executable")?;
    }
    Ok(())
}

pub fn update(package: Package, cancel: &AtomicBool) -> io::Result<String> {
    let directory = base(package)?;
    fs::create_dir_all(&directory)?;
    let _lock = crate::storage::lock_directory(&directory)?;
    let scratch = tempfile::tempdir_in(&directory)?;
    let (url, mut digest) = match package {
        Package::Ytdlp => github_asset(
            "yt-dlp/yt-dlp",
            |_| "yt-dlp.exe".into(),
            scratch.path(),
            cancel,
        )?,
        Package::Ffmpeg => github_asset(
            "GyanD/codexffmpeg",
            |tag| format!("ffmpeg-{tag}-essentials_build.zip"),
            scratch.path(),
            cancel,
        )
        .or_else(|error| {
            if cancel.load(Ordering::Relaxed) {
                Err(error)
            } else {
                ffmpeg_asset(scratch.path(), cancel)
            }
        })?,
        Package::Deno => github_asset(
            "denoland/deno",
            |_| "deno-x86_64-pc-windows-msvc.zip".into(),
            scratch.path(),
            cancel,
        )?,
    };
    let kinds: Vec<_> = Kind::ALL
        .into_iter()
        .filter(|kind| package.contains(*kind))
        .collect();
    if let Some(installed) = current(&directory)
        && installed.digest == digest
        && kinds.iter().all(|kind| {
            verify(
                &directory.join(&installed.folder).join(kind.executable()),
                *kind,
            )
            .is_ok()
        })
    {
        return Ok(format!("{} is up to date.", package.label()));
    }

    let input = scratch.path().join("asset");
    let max_archive_size = 220 * 1024 * 1024;
    if let Err(error) = fetch(&url, &input, max_archive_size, cancel) {
        if package != Package::Ffmpeg
            || !url.starts_with("https://github.com/")
            || cancel.load(Ordering::Relaxed)
        {
            return Err(error);
        }
        let (fallback, fallback_digest) = ffmpeg_asset(scratch.path(), cancel)?;
        fetch(&fallback, &input, max_archive_size, cancel)?;
        digest = fallback_digest;
    }
    verify_digest(&input, &digest, scratch.path(), cancel)?;
    let stage = tempfile::Builder::new()
        .prefix("engine-")
        .tempdir_in(&directory)?;
    if package == Package::Ytdlp {
        fs::rename(input, stage.path().join("yt-dlp.exe"))?;
    } else {
        unpack(package, &input, stage.path(), scratch.path(), cancel)?;
    }
    for kind in kinds {
        verify(&stage.path().join(kind.executable()), kind).map_err(io::Error::other)?;
    }
    if cancel.load(Ordering::Relaxed) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "Tool setup cancelled.",
        ));
    }
    let folder = stage
        .path()
        .file_name()
        .expect("stage folder")
        .to_string_lossy()
        .into_owned();
    let mut manifest = tempfile::NamedTempFile::new_in(&directory)?;
    serde_json::to_writer(
        &mut manifest,
        &Installed {
            folder: folder.clone(),
            digest,
        },
    )?;
    manifest.flush()?;
    // Publish the pointer only after the complete engine passes its version checks.
    manifest.persist(directory.join("current.json"))?;
    let _ = stage.keep();
    // Clean up older superseded engine directories on a best-effort basis.
    if let Ok(entries) = fs::read_dir(&directory) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(text) = name.to_str() else {
                continue;
            };
            if text.starts_with("engine-")
                && text != folder
                && entry.file_type().is_ok_and(|t| t.is_dir())
            {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }
    Ok(format!("{} is ready.", package.label()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_extracts_one_exact_publisher_entry() {
        assert_eq!(
            archive_entry(
                "ffmpeg-9.1-essentials_build/bin/ffprobe.exe\n",
                "ffprobe.exe",
                Package::Ffmpeg
            )
            .unwrap(),
            "ffmpeg-9.1-essentials_build/bin/ffprobe.exe"
        );
        assert!(archive_entry("../deno.exe\n", "deno.exe", Package::Deno).is_err());
        assert!(archive_entry("deno.exe\ndeno.exe\n", "deno.exe", Package::Deno).is_err());
    }

    #[test]
    #[ignore = "downloads verified publisher assets into the configured Local AppData"]
    fn installs_and_rechecks_managed_packages() {
        for package in Package::ALL {
            let cancel = AtomicBool::new(false);
            println!("{}", update(package, &cancel).unwrap());
            assert!(update(package, &cancel).unwrap().contains("up to date"));
        }
    }
}
