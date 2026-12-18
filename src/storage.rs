use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use tempfile::NamedTempFile;

use crate::request::valid_id;

pub fn lock_directory(directory: &Path) -> io::Result<fs::File> {
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(directory.join(".yt-rust-downloader.lock"))?;
    lock.try_lock()
        .map_err(|error| io::Error::other(format!("Cannot lock this destination: {error}")))?;
    Ok(lock)
}

pub fn playlist_folder(root: &Path, id: &str) -> io::Result<Option<PathBuf>> {
    let suffix = format!(" [{id}]");
    let mut found = None;
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() && entry.file_name().to_string_lossy().ends_with(&suffix) {
            if found.is_some() {
                return Err(io::Error::other(format!(
                    "More than one folder ends with {suffix}. Rename the extra folder before retrying."
                )));
            }
            found = Some(entry.path());
        }
    }
    Ok(found)
}

pub fn create_playlist_folder(root: &Path, title: &str, id: &str) -> io::Result<PathBuf> {
    let title: String = title
        .chars()
        .map(|ch| {
            if ch.is_control() || "\\/:*?\"<>|".contains(ch) {
                ' '
            } else {
                ch
            }
        })
        .collect();
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let title = title.trim_matches('.');
    let title = if title.is_empty() { "Playlist" } else { title };
    let short_title: String = title.chars().take(70).collect();
    let folder = root.join(format!(
        "{} [{id}]",
        short_title.trim_end_matches([' ', '.'])
    ));
    fs::create_dir(&folder)?;
    Ok(folder)
}

fn media_id<'a>(file_name: &'a str, format: &str) -> Option<&'a str> {
    let (stem, extension) = file_name.rsplit_once('.')?;
    if !extension.eq_ignore_ascii_case(format) {
        return None;
    }
    let (_, suffix) = stem.rsplit_once(" [")?;
    suffix.strip_suffix(']').filter(|id| valid_id(id, 11, 11))
}

pub fn archive(destination: &Path, format: &str) -> io::Result<NamedTempFile> {
    let mut archive = NamedTempFile::new()?;
    for entry in fs::read_dir(destination)? {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && let Some(id) = media_id(&entry.file_name().to_string_lossy(), format)
            && entry.metadata()?.len() > 0
        {
            writeln!(archive, "youtube {id}")?;
        }
    }
    archive.flush()?;
    Ok(archive)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FolderStats {
    pub files: usize,
    pub bytes: u64,
}

/// Fast non-recursive count and size of saved media files in `destination`.
pub fn folder_stats(destination: &Path) -> FolderStats {
    let Ok(entries) = fs::read_dir(destination) else {
        return FolderStats::default();
    };
    let mut stats = FolderStats::default();
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if !kind.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(ext) = Path::new(&name).extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if (ext.eq_ignore_ascii_case("mp3")
            || ext.eq_ignore_ascii_case("mkv")
            || ext.eq_ignore_ascii_case("mp4"))
            && let Ok(meta) = entry.metadata()
            && meta.len() > 0
        {
            stats.files += 1;
            stats.bytes = stats.bytes.saturating_add(meta.len());
        }
    }
    stats
}

pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.0} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_destination_is_exclusive_until_the_lock_is_released() {
        let root = tempfile::tempdir().unwrap();
        let first = lock_directory(root.path()).unwrap();
        assert!(lock_directory(root.path()).is_err());
        drop(first);
        assert!(lock_directory(root.path()).is_ok());
    }

    #[test]
    fn playlist_renames_reuse_existing_folder_and_titles_are_sanitized() {
        let root = tempfile::tempdir().unwrap();
        let original = create_playlist_folder(root.path(), "Morning: mix / 夜", "PL_123").unwrap();
        assert_eq!(original.file_name().unwrap(), "Morning mix 夜 [PL_123]");
        let renamed = root.path().join("New title [PL_123]");
        fs::rename(original, &renamed).unwrap();
        assert_eq!(
            playlist_folder(root.path(), "PL_123").unwrap(),
            Some(renamed)
        );
        create_playlist_folder(root.path(), "Duplicate", "PL_123").unwrap();
        assert!(playlist_folder(root.path(), "PL_123").is_err());
    }

    #[test]
    fn playlist_growth_rebuilds_archive_from_only_completed_matching_files() {
        let root = tempfile::tempdir().unwrap();
        for n in 0..100 {
            fs::write(root.path().join(format!("Song [Song{n:07}].mp3")), "media").unwrap();
        }
        fs::write(
            root.path().join("Partial [Song0000100].mp3.part"),
            "partial",
        )
        .unwrap();
        fs::write(root.path().join("Movie [Song0000101].mkv"), "video").unwrap();
        fs::write(root.path().join("Empty [Song0000102].mp3"), "").unwrap();
        fs::remove_file(root.path().join("Song [Song0000000].mp3")).unwrap();
        let archive = archive(root.path(), "mp3").unwrap();
        let recorded = fs::read_to_string(archive.path()).unwrap();
        assert_eq!(recorded.lines().count(), 99);
        assert!(!recorded.contains("Song0000000"));
        let pending = (0..150)
            .filter(|n| {
                !recorded
                    .lines()
                    .any(|line| line == format!("youtube Song{n:07}"))
            })
            .count();
        assert_eq!(pending, 51);
    }

    #[test]
    fn folder_stats_and_byte_formatting_report_exact_non_empty_media_totals() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("track [12345678901].mp3"), vec![1u8; 1500]).unwrap();
        fs::write(root.path().join("clip [12345678902].mp4"), vec![2u8; 2500]).unwrap();
        fs::write(root.path().join("empty [12345678903].mkv"), []).unwrap();
        fs::write(root.path().join("notes.txt"), "ignored").unwrap();
        let stats = folder_stats(root.path());
        assert_eq!(stats.files, 2);
        assert_eq!(stats.bytes, 4000);
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KiB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MiB");
    }
}
