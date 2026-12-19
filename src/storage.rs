use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use tempfile::NamedTempFile;

use crate::request::valid_id;

const ARCHIVE_INDEX: &str = ".yt-rust-archive";
const PLAYLIST_ID: &str = ".yt-rust-playlist";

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
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let marker = entry.path().join(PLAYLIST_ID);
        let matches = match fs::read_to_string(&marker) {
            Ok(value) => value.trim() == id,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                entry.file_name().to_string_lossy().ends_with(&suffix)
            }
            Err(error) => return Err(error),
        };
        if matches {
            if found.is_some() {
                return Err(io::Error::other(format!(
                    "More than one folder belongs to playlist {id}. Move the duplicate folder before retrying."
                )));
            }
            found = Some(entry.path());
        }
    }
    Ok(found)
}

pub fn mark_playlist(directory: &Path, id: &str) -> io::Result<()> {
    if !valid_id(id, 2, 100) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid playlist ID.",
        ));
    }
    let marker = directory.join(PLAYLIST_ID);
    match fs::read_to_string(&marker) {
        Ok(value) if value.trim() == id => return Ok(()),
        Ok(_) => {
            return Err(io::Error::other(
                "This folder belongs to a different playlist.",
            ));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut temp = NamedTempFile::new_in(directory)?;
    writeln!(temp, "{id}")?;
    temp.flush()?;
    temp.persist_noclobber(marker)
        .map_err(|error| error.error)?;
    Ok(())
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
    let base = short_title.trim_end_matches([' ', '.']);
    let stem = base
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && matches!(stem.as_bytes()[3], b'1'..=b'9'));
    let base = if reserved {
        format!("_{base}")
    } else {
        base.to_owned()
    };
    for number in 1..=10_000 {
        let name = if number == 1 {
            base.clone()
        } else {
            format!("{base} ({number})")
        };
        let folder = root.join(name);
        match fs::create_dir(&folder) {
            Ok(()) => {
                if let Err(error) = mark_playlist(&folder, id) {
                    let _ = fs::remove_dir(&folder);
                    return Err(error);
                }
                return Ok(folder);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other(
        "Too many folders share this playlist name.",
    ))
}

/// Remove only the app's working directory after a successful download.
pub fn clean_work_directory(destination: &Path) -> io::Result<()> {
    let work = destination.join(".yt-rust-work");
    match fs::symlink_metadata(&work) {
        Ok(metadata) if metadata.file_type().is_dir() => fs::remove_dir_all(work),
        Ok(_) => Err(io::Error::other(
            "The working path is not a regular directory.",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[derive(Default)]
pub struct ArchiveIndex {
    path: PathBuf,
    entries: BTreeMap<String, String>,
}

impl ArchiveIndex {
    pub fn load(destination: &Path) -> io::Result<Self> {
        let path = destination.join(ARCHIVE_INDEX);
        let entries: BTreeMap<String, String> = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Cannot read {ARCHIVE_INDEX}: {error}"),
                )
            })?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => BTreeMap::new(),
            Err(error) => return Err(error),
        };
        if entries
            .iter()
            .any(|(name, id)| name.is_empty() || !valid_id(id, 11, 11))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Invalid entry in {ARCHIVE_INDEX}."),
            ));
        }
        Ok(Self { path, entries })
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
        let previous = self.entries.insert(name.clone(), id.to_owned());
        if let Err(error) = self.save() {
            if let Some(value) = previous {
                self.entries.insert(name, value);
            } else {
                self.entries.remove(&name);
            }
            return Err(error);
        }
        Ok(())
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

/// Publish a completed staged file under a clean, non-overwriting name.
pub fn publish_staged(
    destination: &Path,
    staged: &Path,
    id: &str,
    index: &mut ArchiveIndex,
) -> io::Result<PathBuf> {
    if !valid_id(id, 11, 11) || staged.parent() != Some(destination.join(".yt-rust-work").as_path())
    {
        return Err(io::Error::other("Unexpected staged media path or ID."));
    }
    let metadata = fs::symlink_metadata(staged)?;
    if !metadata.file_type().is_file() || metadata.len() == 0 {
        return Err(io::Error::other(
            "The completed media file is empty or unavailable.",
        ));
    }
    let stem = staged
        .file_stem()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_suffix(&format!(" [{id}]")))
        .filter(|s| !s.is_empty())
        .ok_or_else(|| io::Error::other("The staged media name is invalid."))?;
    let extension = staged
        .extension()
        .and_then(|s| s.to_str())
        .ok_or_else(|| io::Error::other("The staged media extension is missing."))?;
    for number in 1..=10_000 {
        let name = if number == 1 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem} ({number}).{extension}")
        };
        let target = destination.join(name);
        match fs::hard_link(staged, &target) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(_) => {
                // Some removable filesystems do not support hard links.
                let mut output = match fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&target)
                {
                    Ok(file) => file,
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(error),
                };
                let copied = (|| -> io::Result<()> {
                    io::copy(&mut fs::File::open(staged)?, &mut output)?;
                    output.flush()
                })();
                drop(output);
                if let Err(error) = copied {
                    let _ = fs::remove_file(&target);
                    return Err(error);
                }
            }
        }
        if let Err(error) = index.record(id, &target) {
            let _ = fs::remove_file(&target);
            return Err(error);
        }
        let _ = fs::remove_file(staged);
        return Ok(target);
    }
    Err(io::Error::other("Too many media files share this title."))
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
    let mut index = ArchiveIndex::load(destination)?;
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
        assert_eq!(original.file_name().unwrap(), "Morning mix 夜");
        let renamed = root.path().join("New title");
        fs::rename(original, &renamed).unwrap();
        assert_eq!(
            playlist_folder(root.path(), "PL_123").unwrap(),
            Some(renamed)
        );
        create_playlist_folder(root.path(), "Duplicate", "PL_123").unwrap();
        assert!(playlist_folder(root.path(), "PL_123").is_err());
    }

    #[test]
    fn folder_collisions_and_legacy_playlists_are_safe() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("Mix")).unwrap();
        let folder = create_playlist_folder(root.path(), "Mix", "PL_new").unwrap();
        assert_eq!(folder.file_name().unwrap(), "Mix (2)");
        assert_eq!(
            playlist_folder(root.path(), "PL_new").unwrap(),
            Some(folder)
        );
        let legacy = root.path().join("Old mix [PL_old]");
        fs::create_dir(&legacy).unwrap();
        assert_eq!(
            playlist_folder(root.path(), "PL_old").unwrap(),
            Some(legacy.clone())
        );
        mark_playlist(&legacy, "PL_old").unwrap();
        let renamed = root.path().join("Old mix");
        fs::rename(legacy, &renamed).unwrap();
        assert_eq!(
            playlist_folder(root.path(), "PL_old").unwrap(),
            Some(renamed)
        );
        let reserved = create_playlist_folder(root.path(), "CON.txt", "PL_reserved").unwrap();
        assert_eq!(reserved.file_name().unwrap(), "_CON.txt");
    }

    #[test]
    fn cleanup_removes_work_only_and_preserves_media_and_indexes() {
        let root = tempfile::tempdir().unwrap();
        let work = root.path().join(".yt-rust-work");
        fs::create_dir(&work).unwrap();
        fs::write(work.join("partial.part"), "partial").unwrap();
        fs::write(root.path().join("song.mp3"), "media").unwrap();
        mark_playlist(root.path(), "PL_test").unwrap();
        clean_work_directory(root.path()).unwrap();
        assert!(!work.exists());
        assert!(root.path().join("song.mp3").exists());
        assert!(root.path().join(PLAYLIST_ID).exists());
        clean_work_directory(root.path()).unwrap();
    }

    #[test]
    fn publishing_preserves_existing_files_and_rolls_back_index_failures() {
        let root = tempfile::tempdir().unwrap();
        let work = root.path().join(".yt-rust-work");
        fs::create_dir(&work).unwrap();
        let staged = work.join("Song [abcdefghijk].mp3");
        fs::write(&staged, "new audio").unwrap();
        fs::write(root.path().join("Song.mp3"), "original audio").unwrap();
        let mut index = ArchiveIndex::load(root.path()).unwrap();
        let target = publish_staged(root.path(), &staged, "abcdefghijk", &mut index).unwrap();
        assert_eq!(target, root.path().join("Song (2).mp3"));
        assert_eq!(
            fs::read(root.path().join("Song.mp3")).unwrap(),
            b"original audio"
        );
        assert_eq!(fs::read(&target).unwrap(), b"new audio");
        assert!(!staged.exists());
        let staged = work.join("Other [lmnopqrstuv].mp3");
        fs::write(&staged, "audio").unwrap();
        let mut broken = ArchiveIndex {
            path: root.path().join("missing/index"),
            ..Default::default()
        };
        assert!(publish_staged(root.path(), &staged, "lmnopqrstuv", &mut broken).is_err());
        assert!(staged.exists());
        assert!(!root.path().join("Other.mp3").exists());
        assert!(broken.entries.is_empty());
    }

    #[test]
    fn invalid_archive_is_reported_and_preserved() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(ARCHIVE_INDEX);
        fs::write(&path, "{broken").unwrap();
        assert!(ArchiveIndex::load(root.path()).is_err());
        assert!(archive(root.path(), "mp3").is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "{broken");
    }

    #[test]
    fn refresh_after_deletion_and_growth_only_skips_existing_items() {
        let root = tempfile::tempdir().unwrap();
        let folder = create_playlist_folder(root.path(), "Mix", "PL_mix").unwrap();
        let work = folder.join(".yt-rust-work");
        fs::create_dir(&work).unwrap();
        let mut index = ArchiveIndex::load(&folder).unwrap();
        for n in 0..10 {
            let id = format!("Song{n:07}");
            let staged = work.join(format!("Track {n} [{id}].mp3"));
            fs::write(&staged, "audio").unwrap();
            publish_staged(&folder, &staged, &id, &mut index).unwrap();
        }
        for n in 0..3 {
            fs::remove_file(folder.join(format!("Track {n}.mp3"))).unwrap();
        }
        assert_eq!(
            playlist_folder(root.path(), "PL_mix").unwrap(),
            Some(folder.clone())
        );
        let skip = fs::read_to_string(archive(&folder, "mp3").unwrap().path()).unwrap();
        assert_eq!(skip.lines().count(), 7);
        let pending = (0..13)
            .filter(|n| {
                !skip
                    .lines()
                    .any(|line| line == format!("youtube Song{n:07}"))
            })
            .count();
        assert_eq!(pending, 6);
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

        let mut index = ArchiveIndex::load(root.path()).unwrap();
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
