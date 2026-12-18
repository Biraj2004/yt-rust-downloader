use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use tempfile::NamedTempFile;

use crate::request::{Media, valid_id};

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

fn media_id(file_name: &str, media: Media) -> Option<&str> {
    let (stem, extension) = file_name.rsplit_once('.')?;
    if !extension.eq_ignore_ascii_case(media.extension()) {
        return None;
    }
    let (_, suffix) = stem.rsplit_once(" [")?;
    suffix.strip_suffix(']').filter(|id| valid_id(id, 11, 11))
}

pub fn archive(destination: &Path, media: Media) -> io::Result<NamedTempFile> {
    let mut archive = NamedTempFile::new()?;
    for entry in fs::read_dir(destination)? {
        let entry = entry?;
        if entry.file_type()?.is_file()
            && let Some(id) = media_id(&entry.file_name().to_string_lossy(), media)
            && entry.metadata()?.len() > 0
        {
            writeln!(archive, "youtube {id}")?;
        }
    }
    archive.flush()?;
    Ok(archive)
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
        let archive = archive(root.path(), Media::Music).unwrap();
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
}
