use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
    thread,
    time::Duration,
};

use serde::Deserialize;

use crate::managed;

const REPO: &str = "Biraj2004/yt-rust-downloader";
const RELEASES_API: &str =
    "https://api.github.com/repos/Biraj2004/yt-rust-downloader/releases/latest";
const RELEASE_PAGE_PREFIX: &str = "https://github.com/Biraj2004/yt-rust-downloader/releases/";
const DOWNLOAD_URL_PREFIX: &str =
    "https://github.com/Biraj2004/yt-rust-downloader/releases/download/";
const MAX_RELEASE_BYTES: u64 = 64 * 1024 * 1024;
const REPLACE_OLD_FLAG: &str = "--replace-old";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallKind {
    Installed,
    Portable,
}

impl InstallKind {
    pub fn detect() -> Self {
        let installed = env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("unins000.exe").is_file()))
            .unwrap_or(false);
        if installed {
            Self::Installed
        } else {
            Self::Portable
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Installed => "Installed",
            Self::Portable => "Portable",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Version(u64, u64, u64);

impl Version {
    fn current() -> Option<Self> {
        Self::parse(env!("CARGO_PKG_VERSION"))
    }

    fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim().strip_prefix(['v', 'V']).unwrap_or(raw.trim());
        let mut parts = trimmed.split('.');
        let major = parse_part(parts.next()?)?;
        let minor = parse_part(parts.next()?)?;
        let patch = parse_part(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self(major, minor, patch))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

fn parse_part(part: &str) -> Option<u64> {
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
    pub sha256: Option<String>,
    pub sha256_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub release_url: String,
    pub setup: Option<ReleaseAsset>,
    pub portable: Option<ReleaseAsset>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckStatus {
    UpToDate,
    Available(Box<ReleaseInfo>),
}

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    html_url: String,
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

fn parse_release(bytes: &[u8], current: Version) -> io::Result<CheckStatus> {
    let release: ApiRelease = serde_json::from_slice(bytes)?;
    let Some(latest) = Version::parse(&release.tag_name) else {
        return Err(io::Error::other(
            "GitHub returned an unrecognized release version.",
        ));
    };
    if latest <= current {
        return Ok(CheckStatus::UpToDate);
    }
    if !release.html_url.starts_with(RELEASE_PAGE_PREFIX) {
        return Err(io::Error::other(
            "GitHub returned an unexpected release URL.",
        ));
    }
    let version = latest.to_string();
    let setup_name = format!("yt-rust-downloader-{version}-windows-x64-setup.exe");
    let portable_name = format!("yt-rust-downloader-{version}-windows-x64.exe");

    let find_asset = |expected: &str| -> Option<ReleaseAsset> {
        let asset = release.assets.iter().find(|item| item.name == expected)?;
        if !asset.browser_download_url.starts_with(DOWNLOAD_URL_PREFIX) {
            return None;
        }
        let sha256 = asset
            .digest
            .as_deref()
            .and_then(|digest| digest.strip_prefix("sha256:"))
            .filter(|digest| managed::is_digest(digest))
            .map(str::to_ascii_lowercase);
        let sha256_name = format!("{expected}.sha256");
        let sha256_url = release
            .assets
            .iter()
            .find(|item| item.name == sha256_name)
            .map(|item| item.browser_download_url.clone())
            .filter(|url| url.starts_with(DOWNLOAD_URL_PREFIX));
        Some(ReleaseAsset {
            name: asset.name.clone(),
            url: asset.browser_download_url.clone(),
            sha256,
            sha256_url,
        })
    };

    Ok(CheckStatus::Available(Box::new(ReleaseInfo {
        version,
        tag: release.tag_name,
        release_url: release.html_url,
        setup: find_asset(&setup_name),
        portable: find_asset(&portable_name),
    })))
}

pub fn check_latest(cancel: &AtomicBool) -> io::Result<CheckStatus> {
    let current =
        Version::current().ok_or_else(|| io::Error::other("Invalid embedded app version."))?;
    let scratch = tempfile::tempdir()?;
    let metadata = scratch.path().join("release.json");
    managed::fetch_with_action(
        RELEASES_API,
        &metadata,
        2 * 1024 * 1024,
        cancel,
        "Check GitHub for updates",
    )?;
    parse_release(&fs::read(metadata)?, current)
}

fn resolve_digest(asset: &ReleaseAsset, scratch: &Path, cancel: &AtomicBool) -> io::Result<String> {
    if let Some(digest) = &asset.sha256 {
        return Ok(digest.clone());
    }
    let Some(url) = &asset.sha256_url else {
        return Err(io::Error::other(format!(
            "Release {REPO} did not include a SHA-256 checksum for {}.",
            asset.name
        )));
    };
    let checksum = scratch.join("update.sha256");
    managed::fetch_with_action(url, &checksum, 4096, cancel, "Download update checksum")?;
    let text = fs::read_to_string(checksum)?;
    text.split_whitespace()
        .next()
        .filter(|hash| managed::is_digest(hash))
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| io::Error::other("The release checksum file was unreadable."))
}

fn update_staging_root() -> io::Result<PathBuf> {
    let local = env::var_os("LOCALAPPDATA")
        .ok_or_else(|| io::Error::other("Local AppData is unavailable."))?;
    Ok(PathBuf::from(local).join("YT Rust Downloader/update"))
}

enum PortableTarget {
    Versioned(PathBuf),
    InPlace { target: PathBuf, backup: PathBuf },
}

fn portable_plan(current: &Path, new_version: &str) -> io::Result<PortableTarget> {
    let dir = current
        .parent()
        .ok_or_else(|| io::Error::other("Cannot locate the application folder."))?;
    let name = current
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("yt-rust-downloader-") && lower.ends_with("-windows-x64.exe") {
        let candidate = dir.join(format!("yt-rust-downloader-{new_version}-windows-x64.exe"));
        if candidate != current {
            return Ok(PortableTarget::Versioned(candidate));
        }
    }
    let backup = dir.join(format!("{name}.old"));
    Ok(PortableTarget::InPlace {
        target: current.to_owned(),
        backup,
    })
}

pub fn apply_update(info: &ReleaseInfo, cancel: &AtomicBool) -> io::Result<()> {
    match InstallKind::detect() {
        InstallKind::Installed => {
            let asset = info.setup.as_ref().ok_or_else(|| {
                io::Error::other(format!(
                    "Release {} does not include a Windows installer.",
                    info.tag
                ))
            })?;
            let root = update_staging_root()?;
            fs::create_dir_all(&root)?;
            let staging = tempfile::tempdir_in(&root)?;
            let digest = resolve_digest(asset, staging.path(), cancel)?;
            let installer = staging.path().join(&asset.name);
            managed::fetch_with_action(
                &asset.url,
                &installer,
                MAX_RELEASE_BYTES,
                cancel,
                "Download Windows installer",
            )?;
            managed::verify_digest(&installer, &digest, staging.path(), cancel)?;
            Command::new(&installer)
                .args(["/SILENT", "/SP-", "/CLOSEAPPLICATIONS", "/NORESTART"])
                .spawn()?;
            let _ = staging.keep();
            Ok(())
        }
        InstallKind::Portable => {
            let asset = info.portable.as_ref().ok_or_else(|| {
                io::Error::other(format!(
                    "Release {} does not include a portable Windows executable.",
                    info.tag
                ))
            })?;
            let current = env::current_exe()?;
            let dir = current
                .parent()
                .ok_or_else(|| io::Error::other("Cannot locate the application folder."))?;
            let staging = tempfile::tempdir_in(dir).map_err(|error| {
                io::Error::other(format!(
                    "This folder is not writable ({error}). Download the update from GitHub or run the installer."
                ))
            })?;
            let digest = resolve_digest(asset, staging.path(), cancel)?;
            let downloaded = staging.path().join(&asset.name);
            managed::fetch_with_action(
                &asset.url,
                &downloaded,
                MAX_RELEASE_BYTES,
                cancel,
                "Download portable executable",
            )?;
            managed::verify_digest(&downloaded, &digest, staging.path(), cancel)?;

            let launched = match portable_plan(&current, &info.version)? {
                PortableTarget::Versioned(target) => {
                    fs::rename(&downloaded, &target)?;
                    target
                }
                PortableTarget::InPlace { target, backup } => {
                    let _ = fs::remove_file(&backup);
                    fs::rename(&target, &backup)?;
                    if let Err(error) = fs::rename(&downloaded, &target) {
                        let _ = fs::rename(&backup, &target);
                        return Err(error);
                    }
                    // Replace-old must delete the renamed backup, not the new target.
                    Command::new(&target)
                        .arg(REPLACE_OLD_FLAG)
                        .arg(&backup)
                        .spawn()?;
                    return Ok(());
                }
            };
            Command::new(&launched)
                .arg(REPLACE_OLD_FLAG)
                .arg(&current)
                .spawn()?;
            Ok(())
        }
    }
}

fn is_replaceable_old_binary(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if !meta.file_type().is_file() {
        return false;
    }
    let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
        return false;
    };
    let lower = name.to_ascii_lowercase();
    let allowed_ext = lower.ends_with(".exe") || lower.ends_with(".old");
    allowed_ext && lower.starts_with("yt-rust-downloader")
}

pub fn cleanup_after_launch() {
    let mut args = env::args_os().skip(1);
    let mut old_binary = None;
    while let Some(arg) = args.next() {
        if arg == REPLACE_OLD_FLAG {
            old_binary = args.next().map(PathBuf::from);
            break;
        }
    }
    let update_dir = update_staging_root().ok();
    if old_binary.is_none() && update_dir.as_ref().is_none_or(|dir| !dir.exists()) {
        return;
    }
    thread::spawn(move || {
        if let Some(old) = old_binary
            && is_replaceable_old_binary(&old)
        {
            for _ in 0..30 {
                if fs::remove_file(&old).is_ok() || !old.exists() {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
        if let Some(dir) = update_dir
            && dir.exists()
        {
            let _ = fs::remove_dir_all(dir);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_parses_and_compares_semantically() {
        assert_eq!(Version::parse("1.0.4"), Some(Version(1, 0, 4)));
        assert_eq!(Version::parse("v1.0.10"), Some(Version(1, 0, 10)));
        assert!(Version::parse("v1.0.10").unwrap() > Version::parse("1.0.9").unwrap());
        assert_eq!(Version::parse("v1.0.5-beta"), None);
        assert_eq!(Version::parse("1.0"), None);
    }

    #[test]
    fn selects_matching_setup_and_portable_assets_with_valid_urls_and_digests() {
        let digest = "a".repeat(64);
        let payload = serde_json::json!({
            "tag_name": "v1.0.5",
            "html_url": "https://github.com/Biraj2004/yt-rust-downloader/releases/tag/v1.0.5",
            "assets": [
                {
                    "name": "yt-rust-downloader-1.0.5-windows-x64-setup.exe",
                    "browser_download_url": "https://github.com/Biraj2004/yt-rust-downloader/releases/download/v1.0.5/yt-rust-downloader-1.0.5-windows-x64-setup.exe",
                    "digest": format!("sha256:{digest}")
                },
                {
                    "name": "yt-rust-downloader-1.0.5-windows-x64.exe",
                    "browser_download_url": "https://github.com/Biraj2004/yt-rust-downloader/releases/download/v1.0.5/yt-rust-downloader-1.0.5-windows-x64.exe",
                    "digest": null
                },
                {
                    "name": "yt-rust-downloader-1.0.5-windows-x64.exe.sha256",
                    "browser_download_url": "https://github.com/Biraj2004/yt-rust-downloader/releases/download/v1.0.5/yt-rust-downloader-1.0.5-windows-x64.exe.sha256",
                    "digest": null
                }
            ]
        });
        let status =
            parse_release(&serde_json::to_vec(&payload).unwrap(), Version(1, 0, 4)).unwrap();
        let CheckStatus::Available(info) = status else {
            panic!("expected update");
        };
        assert_eq!(info.version, "1.0.5");
        assert_eq!(
            info.setup.as_ref().unwrap().sha256.as_deref(),
            Some(digest.as_str())
        );
        assert!(info.portable.as_ref().unwrap().sha256_url.is_some());

        assert_eq!(
            parse_release(&serde_json::to_vec(&payload).unwrap(), Version(1, 0, 5)).unwrap(),
            CheckStatus::UpToDate
        );
    }

    #[test]
    fn portable_target_path_updates_versioned_name_and_preserves_custom_name() {
        let dir = Path::new(r"C:\Apps");
        match portable_plan(
            &dir.join("yt-rust-downloader-1.0.4-windows-x64.exe"),
            "1.0.5",
        )
        .unwrap()
        {
            PortableTarget::Versioned(path) => {
                assert_eq!(path, dir.join("yt-rust-downloader-1.0.5-windows-x64.exe"));
            }
            PortableTarget::InPlace { .. } => panic!("expected versioned target"),
        }
        match portable_plan(&dir.join("yt-rust-downloader.exe"), "1.0.5").unwrap() {
            PortableTarget::InPlace { target, backup } => {
                assert_eq!(target, dir.join("yt-rust-downloader.exe"));
                assert_eq!(backup, dir.join("yt-rust-downloader.exe.old"));
            }
            PortableTarget::Versioned(_) => panic!("expected in-place target"),
        }
    }

    #[test]
    fn cleanup_guard_only_allows_downloader_binaries() {
        let dir = tempfile::tempdir().unwrap();
        let ok = dir.path().join("yt-rust-downloader-1.0.4-windows-x64.exe");
        let bad_name = dir.path().join("explorer.exe");
        let bad_ext = dir.path().join("yt-rust-downloader.txt");
        fs::write(&ok, "bin").unwrap();
        fs::write(&bad_name, "bin").unwrap();
        fs::write(&bad_ext, "txt").unwrap();
        assert!(is_replaceable_old_binary(&ok));
        assert!(!is_replaceable_old_binary(&bad_name));
        assert!(!is_replaceable_old_binary(&bad_ext));
    }
}
