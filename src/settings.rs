use std::{
    env, fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    request::{Media, Naming},
    tools::Overrides,
    video::{Quality, Video},
};

fn default_true() -> bool {
    true
}

#[derive(Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    // The shared path from older versions remains the fallback until each tab has its own.
    destination: PathBuf,
    music_destination: Option<PathBuf>,
    video_destination: Option<PathBuf>,
    pub naming: Naming,
    #[serde(default = "default_true")]
    pub music_metadata: bool,
    pub quality: Quality,
    pub video: Option<Video>,
    pub window: Option<crate::placement::Placement>,
    pub tools: Overrides,
}

impl Default for Settings {
    fn default() -> Self {
        let destination = crate::dialog::downloads_folder()
            .filter(|path| path.is_dir())
            .unwrap_or_default();
        Self {
            destination,
            music_destination: None,
            video_destination: None,
            naming: Naming::default(),
            music_metadata: true,
            quality: Quality::default(),
            video: None,
            window: None,
            tools: Overrides::default(),
        }
    }
}

impl Settings {
    pub fn destination(&self, media: Media) -> &Path {
        let selected = match media {
            Media::Music => &self.music_destination,
            Media::Video => &self.video_destination,
        };
        selected.as_deref().unwrap_or(&self.destination)
    }

    pub fn set_destination(&mut self, media: Media, path: PathBuf) {
        *match media {
            Media::Music => &mut self.music_destination,
            Media::Video => &mut self.video_destination,
        } = Some(path);
    }

    fn path() -> Option<PathBuf> {
        env::var_os("LOCALAPPDATA")
            .map(|base| PathBuf::from(base).join("YT Rust Downloader/settings.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|path| Self::read(&path))
            .unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let path = Self::path().ok_or_else(|| io::Error::other("Local AppData is unavailable."))?;
        self.write(&path)
    }

    fn read(path: &Path) -> Option<Self> {
        serde_json::from_slice(&fs::read(path).ok()?).ok()
    }

    fn write(&self, path: &Path) -> io::Result<()> {
        let dir = path.parent().expect("settings parent");
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.flush()?;
        file.persist(path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_folder_carries_forward_until_each_tab_selects_a_folder() {
        let profile = tempfile::tempdir().unwrap();
        let settings_file = profile.path().join("settings.json");
        let previous = profile.path().join("Previous shared folder");
        let music = profile.path().join("Music – 新");
        let video = profile.path().join("Video library");
        fs::write(
            &settings_file,
            serde_json::to_vec(&serde_json::json!({ "destination": previous })).unwrap(),
        )
        .unwrap();

        let mut settings = Settings::read(&settings_file).unwrap();
        assert_eq!(settings.destination(Media::Music), previous);
        assert_eq!(settings.destination(Media::Video), previous);

        settings.set_destination(Media::Music, music.clone());
        settings.write(&settings_file).unwrap();
        let mut settings = Settings::read(&settings_file).unwrap();
        assert_eq!(settings.destination(Media::Music), music);
        assert_eq!(settings.destination(Media::Video), previous);

        settings.set_destination(Media::Video, video.clone());
        settings.write(&settings_file).unwrap();
        let settings = Settings::read(&settings_file).unwrap();
        assert_eq!(settings.destination(Media::Music), music);
        assert_eq!(settings.destination(Media::Video), video);
        assert!(settings.music_metadata);
        assert!(Video::default().metadata);
        assert!(!Video::default().subtitles);
    }
}
