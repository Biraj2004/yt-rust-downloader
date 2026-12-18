use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
};

use serde::{Deserialize, Serialize};

use crate::{
    request::Naming,
    tools::Overrides,
    video::{Quality, Video},
};

#[derive(Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub destination: PathBuf,
    pub naming: Naming,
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
            naming: Naming::default(),
            quality: Quality::default(),
            video: None,
            window: None,
            tools: Overrides::default(),
        }
    }
}

impl Settings {
    fn path() -> Option<PathBuf> {
        env::var_os("LOCALAPPDATA")
            .map(|base| PathBuf::from(base).join("YT Rust Downloader/settings.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|path| fs::read(path).ok())
            .and_then(|data| serde_json::from_slice(&data).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> io::Result<()> {
        let path = Self::path().ok_or_else(|| io::Error::other("Local AppData is unavailable."))?;
        let dir = path.parent().expect("settings parent");
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.flush()?;
        file.persist(path)?;
        Ok(())
    }
}
