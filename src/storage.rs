use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use tempfile::NamedTempFile;

use crate::request::valid_id;

const ARCHIVE_INDEX: &str = ".yt-rust-archive";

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

#[derive(Default)]
pub struct ArchiveIndex {
    path: PathBuf,
    entries: BTreeMap<String, String>,
}

impl ArchiveIndex {
    pub fn load(destination: &Path) -> Self {
        let path = destination.join(ARCHIVE_INDEX);
        let entries = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<BTreeMap<String, String>>(&bytes).ok())
            .map(|raw| {
                raw.into_iter()
                    .filter(|(name, id)| !name.is_empty() && valid_id(id, 11, 11))
                    .collect()
            })
            .unwrap_or_default();
        Self { path, entries }
    }

    pub fn record(&mut self, id: &str, file: &Path) -> io::Result<()> {
        if !valid_id(id, 11, 11) {
            return Ok(());
        }
        let Some(name) = file.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            return Ok(());
        };
        if self.entries.get(&name).map(String::as_str) == Some(id) {
            return Ok(());
        }
        self.entries.insert(name, id.to_owned());
        self.save()
    }

    fn save(&self) -> io::Result<()> {
        let Some(dir) = self.path.parent() else {
            return Ok(());
        };
        let mut file = NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut file, &self.entries)?;
        file.flush()?;
        file.persist(&self.path)?;
        Ok(())
    }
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
    let mut index = ArchiveIndex::load(destination);
    let mut archive = NamedTempFile::new()?;
    let mut present = HashSet::new();
    for entry in fs::read_dir(destination)? {
        let entry = entry?;
        if entry.file_type()?.is_file() && entry.metadata()?.len() > 0 {
            let file_name = entry.file_name().to_string_lossy().into_owned();
            let matches_format = Path::new(&file_name)
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case(format));
            if matches_format
                && let Some(id) = index
                    .entries
                    .get(&file_name)
                    .map(String::as_str)
                    .filter(|id| valid_id(id, 11, 11))
                    .or_else(|| media_id(&file_name, format))
            {
                writeln!(archive, "youtube {id}")?;
            }
            present.insert(file_name);
        }
    }
    let before = index.entries.len();
    index.entries.retain(|name, _| present.contains(name));
    if index.entries.len() != before {
        let _ = index.save();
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
    fn archive_index_tracks_clean_filenames_across_formats_and_deletions() {
        let root = tempfile::tempdir().unwrap();
        let mp3 = root.path().join("Night Train - Test Artist.mp3");
        let mkv = root.path().join("Night Train.mkv");
        let empty = root.path().join("Empty Track.mp3");
        fs::write(&mp3, "audio").unwrap();
        fs::write(&mkv, "video").unwrap();
        fs::write(&empty, "").unwrap();

        let mut index = ArchiveIndex::load(root.path());
        index.record("abcdefghijk", &mp3).unwrap();
        index.record("abcdefghijk", &mkv).unwrap();
        index.record("lmnopqrstuv", &empty).unwrap();

        let mp3_archive = fs::read_to_string(archive(root.path(), "mp3").unwrap().path()).unwrap();
        assert_eq!(
            mp3_archive.lines().collect::<Vec<_>>(),
            vec!["youtube abcdefghijk"]
        );

        let mkv_archive = fs::read_to_string(archive(root.path(), "mkv").unwrap().path()).unwrap();
        assert_eq!(
            mkv_archive.lines().collect::<Vec<_>>(),
            vec!["youtube abcdefghijk"]
        );

        fs::remove_file(&mp3).unwrap();
        let mp3_after_delete =
            fs::read_to_string(archive(root.path(), "mp3").unwrap().path()).unwrap();
        assert!(mp3_after_delete.is_empty());

        let mkv_still_present =
            fs::read_to_string(archive(root.path(), "mkv").unwrap().path()).unwrap();
        assert_eq!(
            mkv_still_present.lines().collect::<Vec<_>>(),
            vec!["youtube abcdefghijk"]
        );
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
