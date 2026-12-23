use std::{
    collections::{BTreeMap, HashMap, HashSet},
    env, fs,
    io::{self, BufWriter, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::{Path, PathBuf},
};

use tempfile::NamedTempFile;
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, GetFileInformationByHandle,
};

use crate::request::valid_id;

const LEGACY_ARCHIVE_INDEX: &str = ".yt-rust-archive";
const LEGACY_PLAYLIST_ID: &str = ".yt-rust-playlist";
const LEGACY_LOCK_FILE: &str = ".yt-rust-downloader.lock";
const LEGACY_WORK_DIR: &str = ".yt-rust-work";
const REGISTRY_FILE: &str = "registry.log";
const REGISTRY_HEADER: &str = "YTRD_REG\t1";

/// Returns the per-user state root on the C: drive (`%LOCALAPPDATA%\YT Rust Downloader`),
/// falling back to a per-user temp directory only if `LOCALAPPDATA` is unavailable.
pub fn state_root() -> io::Result<PathBuf> {
    if let Some(local) = env::var_os("LOCALAPPDATA") {
        return Ok(PathBuf::from(local).join("YT Rust Downloader"));
    }
    Err(io::Error::other("Local AppData is unavailable."))
}

fn lock_root() -> PathBuf {
    state_root().unwrap_or_else(|_| env::temp_dir().join("yt-rust-downloader-state"))
}

fn normalize_path_key(path: &Path) -> String {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    crate::dialog::clean_path(&resolved)
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

fn clean_canonical(path: &Path) -> PathBuf {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    PathBuf::from(crate::dialog::clean_path(&resolved))
}

/// Deterministic 128-bit FNV-1a scope key so lock and work paths are short and collision-free.
fn scope_key(path: &Path) -> String {
    const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    let normalized = normalize_path_key(path);
    let mut hash = OFFSET;
    for byte in normalized.as_bytes() {
        hash ^= u128::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{hash:032x}")
}

fn directory_file_id(path: &Path) -> Option<String> {
    let file = fs::OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .ok()?;
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) };
    if ok == 0 {
        return None;
    }
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    if info.dwVolumeSerialNumber == 0 && index == 0 {
        return None;
    }
    Some(format!("{:08x}:{index:016x}", info.dwVolumeSerialNumber))
}

pub fn lock_directory(directory: &Path) -> io::Result<fs::File> {
    lock_directory_in(&lock_root(), directory)
}

pub fn lock_directory_in(state_root: &Path, directory: &Path) -> io::Result<fs::File> {
    // Respect and clean up any legacy lock file left by older versions without leaving new clutter.
    let legacy_lock = directory.join(LEGACY_LOCK_FILE);
    if legacy_lock.exists() {
        let legacy = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&legacy_lock)?;
        legacy
            .try_lock()
            .map_err(|error| io::Error::other(format!("Cannot lock this destination: {error}")))?;
        drop(legacy);
        let _ = fs::remove_file(&legacy_lock);
    }

    let locks = state_root.join("locks");
    fs::create_dir_all(&locks)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(locks.join(format!("{}.lock", scope_key(directory))))?;
    lock.try_lock()
        .map_err(|error| io::Error::other(format!("Cannot lock this destination: {error}")))?;
    Ok(lock)
}

/// Remove only the app's working directory for `destination` after a successful download.
pub fn clean_work_directory_in(state_root: &Path, destination: &Path) -> io::Result<()> {
    remove_dir_checked(&work_directory_in(state_root, destination))?;
    let legacy = destination.join(LEGACY_WORK_DIR);
    if legacy.exists() {
        let _ = remove_dir_checked(&legacy);
    }
    Ok(())
}

pub fn work_directory_in(state_root: &Path, destination: &Path) -> PathBuf {
    state_root.join("work").join(scope_key(destination))
}

pub fn remove_empty_work_directory_in(state_root: &Path, destination: &Path) {
    let _ = fs::remove_dir(work_directory_in(state_root, destination));
    let _ = fs::remove_dir(destination.join(LEGACY_WORK_DIR));
}

fn remove_dir_checked(work: &Path) -> io::Result<()> {
    match fs::symlink_metadata(work) {
        Ok(metadata) if metadata.file_type().is_dir() => fs::remove_dir_all(work),
        Ok(_) => Err(io::Error::other(
            "The working path is not a regular directory.",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn escape_field(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

fn unescape_field(value: &str) -> Option<String> {
    if !value.contains('\\') {
        return Some(value.to_owned());
    }
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next()? {
            '\\' => out.push('\\'),
            't' => out.push('\t'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            _ => return None,
        }
    }
    Some(out)
}

#[derive(Clone, Debug)]
struct ScopeEntry {
    id: u64,
    fid: Option<String>,
    path: PathBuf,
}

#[derive(Default)]
struct Registry {
    state_root: PathBuf,
    path: PathBuf,
    scopes_by_key: HashMap<String, ScopeEntry>,
    keys_by_id: HashMap<u64, String>,
    playlists: HashMap<(u64, String), u64>,
    media: HashMap<u64, BTreeMap<String, String>>,
    next_scope_id: u64,
    total_lines: usize,
    dead_lines: usize,
}

impl Registry {
    fn lock_file(state_root: &Path) -> io::Result<fs::File> {
        let locks = state_root.join("locks");
        fs::create_dir_all(&locks)?;
        let file = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(locks.join("registry.lock"))?;
        file.lock()?;
        Ok(file)
    }

    fn load_locked(state_root: &Path) -> io::Result<Self> {
        let path = state_root.join(REGISTRY_FILE);
        let mut reg = Self {
            state_root: state_root.to_owned(),
            path: path.clone(),
            next_scope_id: 1,
            ..Default::default()
        };
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(reg),
            Err(error) => return Err(error),
        };
        if bytes.is_empty() {
            return Ok(reg);
        }
        let text = std::str::from_utf8(&bytes).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Cannot read {REGISTRY_FILE}: {error}"),
            )
        })?;

        // Ignore an incomplete trailing line without a newline (crash tolerance mid-append).
        let complete = match text.rfind('\n') {
            Some(pos) => &text[..=pos],
            None => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Missing header in {REGISTRY_FILE}."),
                ));
            }
        };
        let mut lines = complete.lines();
        let Some(header) = lines.next() else {
            return Ok(reg);
        };
        if header.trim_end_matches('\r') != REGISTRY_HEADER {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Invalid header in {REGISTRY_FILE}."),
            ));
        }

        for raw in lines {
            let line = raw.trim_end_matches('\r');
            if line.is_empty() {
                continue;
            }
            reg.total_lines += 1;
            let mut parts = line.split('\t');
            let kind = parts.next().unwrap_or_default();
            match kind {
                "D" => {
                    let Some(id) = parts.next().and_then(|s| s.parse::<u64>().ok()) else {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Invalid scope ID in {REGISTRY_FILE}."),
                        ));
                    };
                    let Some(fid_raw) = parts.next() else {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Missing scope FID in {REGISTRY_FILE}."),
                        ));
                    };
                    let Some(path_raw) = parts.next().and_then(unescape_field) else {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Invalid scope path in {REGISTRY_FILE}."),
                        ));
                    };
                    if parts.next().is_some() || id == 0 || path_raw.is_empty() {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Malformed scope record in {REGISTRY_FILE}."),
                        ));
                    }
                    let fid = (fid_raw != "-").then(|| fid_raw.to_owned());
                    let path_buf = PathBuf::from(&path_raw);
                    let key = normalize_path_key(&path_buf);
                    if let Some(old_key) = reg.keys_by_id.insert(id, key.clone()) {
                        reg.dead_lines += 1;
                        if old_key != key {
                            reg.scopes_by_key.remove(&old_key);
                        }
                    }
                    reg.scopes_by_key.insert(
                        key,
                        ScopeEntry {
                            id,
                            fid,
                            path: path_buf,
                        },
                    );
                    reg.next_scope_id = reg.next_scope_id.max(id.saturating_add(1));
                }
                "P" => {
                    let Some(root_id) = parts.next().and_then(|s| s.parse::<u64>().ok()) else {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Invalid root scope ID in {REGISTRY_FILE}."),
                        ));
                    };
                    let Some(playlist_id) = parts.next() else {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Missing playlist ID in {REGISTRY_FILE}."),
                        ));
                    };
                    let Some(folder_id) = parts.next().and_then(|s| s.parse::<u64>().ok()) else {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Invalid folder scope ID in {REGISTRY_FILE}."),
                        ));
                    };
                    if parts.next().is_some() || !valid_id(playlist_id, 2, 100) {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Malformed playlist record in {REGISTRY_FILE}."),
                        ));
                    }
                    if reg
                        .playlists
                        .insert((root_id, playlist_id.to_owned()), folder_id)
                        .is_some()
                    {
                        reg.dead_lines += 1;
                    }
                }
                "+" => {
                    let Some(scope_id) = parts.next().and_then(|s| s.parse::<u64>().ok()) else {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Invalid media scope ID in {REGISTRY_FILE}."),
                        ));
                    };
                    let Some(video_id) = parts.next() else {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Missing video ID in {REGISTRY_FILE}."),
                        ));
                    };
                    let Some(filename) = parts.next().and_then(unescape_field) else {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Invalid filename in {REGISTRY_FILE}."),
                        ));
                    };
                    if parts.next().is_some() || filename.is_empty() || !valid_id(video_id, 11, 11)
                    {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Malformed media record in {REGISTRY_FILE}."),
                        ));
                    }
                    if reg
                        .media
                        .entry(scope_id)
                        .or_default()
                        .insert(filename, video_id.to_owned())
                        .is_some()
                    {
                        reg.dead_lines += 1;
                    }
                }
                "-" => {
                    let Some(scope_id) = parts.next().and_then(|s| s.parse::<u64>().ok()) else {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Invalid removal scope ID in {REGISTRY_FILE}."),
                        ));
                    };
                    let Some(filename) = parts.next().and_then(unescape_field) else {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Invalid removal filename in {REGISTRY_FILE}."),
                        ));
                    };
                    if parts.next().is_some() || filename.is_empty() {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Malformed removal record in {REGISTRY_FILE}."),
                        ));
                    }
                    if let Some(entries) = reg.media.get_mut(&scope_id)
                        && entries.remove(&filename).is_some()
                    {
                        reg.dead_lines += 2;
                    } else {
                        reg.dead_lines += 1;
                    }
                }
                _ => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Unknown record type in {REGISTRY_FILE}."),
                    ));
                }
            }
        }
        Ok(reg)
    }

    fn append_raw_lines(state_root: &Path, lines: &[String]) -> io::Result<usize> {
        if lines.is_empty() {
            return Ok(0);
        }
        fs::create_dir_all(state_root)?;
        let path = state_root.join(REGISTRY_FILE);
        let need_header = match fs::metadata(&path) {
            Ok(meta) => meta.len() == 0,
            Err(error) if error.kind() == io::ErrorKind::NotFound => true,
            Err(error) => return Err(error),
        };
        let mut file = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?;
        if need_header {
            writeln!(file, "{REGISTRY_HEADER}")?;
        }
        for line in lines {
            writeln!(file, "{line}")?;
        }
        file.flush()?;
        Ok(lines.len())
    }

    fn append_lines(&mut self, lines: &[String]) -> io::Result<()> {
        let added = Self::append_raw_lines(&self.state_root, lines)?;
        self.total_lines += added;
        if added > 0 && self.should_compact() {
            let _ = self.compact();
        }
        Ok(())
    }

    fn should_compact(&self) -> bool {
        self.dead_lines >= 256 && self.dead_lines.saturating_mul(4) >= self.total_lines
    }

    fn compact(&mut self) -> io::Result<()> {
        fs::create_dir_all(&self.state_root)?;
        let mut temp = NamedTempFile::new_in(&self.state_root)?;
        let mut writer = BufWriter::new(&mut temp);
        writeln!(writer, "{REGISTRY_HEADER}")?;
        let mut ids: Vec<u64> = self.keys_by_id.keys().copied().collect();
        ids.sort_unstable();
        let mut live_lines = 0usize;
        for id in ids {
            let Some(key) = self.keys_by_id.get(&id) else {
                continue;
            };
            let Some(scope) = self.scopes_by_key.get(key) else {
                continue;
            };
            let fid = scope.fid.as_deref().unwrap_or("-");
            let path = escape_field(&crate::dialog::clean_path(&scope.path));
            writeln!(writer, "D\t{id}\t{fid}\t{path}")?;
            live_lines += 1;
        }
        let mut playlists: Vec<_> = self.playlists.iter().collect();
        playlists.sort_by(|a, b| a.0.cmp(b.0));
        for ((root_id, playlist_id), folder_id) in playlists {
            writeln!(writer, "P\t{root_id}\t{playlist_id}\t{folder_id}")?;
            live_lines += 1;
        }
        let mut scopes: Vec<_> = self.media.iter().collect();
        scopes.sort_by_key(|(scope_id, _)| **scope_id);
        for (scope_id, files) in scopes {
            for (name, video_id) in files {
                writeln!(writer, "+\t{scope_id}\t{video_id}\t{}", escape_field(name))?;
                live_lines += 1;
            }
        }
        writer.flush()?;
        drop(writer);
        temp.persist(&self.path)?;
        self.total_lines = live_lines;
        self.dead_lines = 0;
        Ok(())
    }

    fn ensure_scope(&mut self, dir: &Path, pending: &mut Vec<String>) -> ScopeEntry {
        let clean = clean_canonical(dir);
        let key = normalize_path_key(&clean);
        let current_fid = directory_file_id(&clean);
        if let Some(existing) = self.scopes_by_key.get_mut(&key) {
            if current_fid.is_some() && existing.fid != current_fid {
                existing.fid = current_fid.clone();
                let fid = existing.fid.as_deref().unwrap_or("-");
                let escaped = escape_field(&crate::dialog::clean_path(&existing.path));
                pending.push(format!("D\t{}\t{fid}\t{escaped}", existing.id));
                self.dead_lines += 1;
            }
            return existing.clone();
        }
        let id = self.next_scope_id;
        self.next_scope_id = self.next_scope_id.saturating_add(1);
        let entry = ScopeEntry {
            id,
            fid: current_fid,
            path: clean.clone(),
        };
        let fid = entry.fid.as_deref().unwrap_or("-");
        let escaped = escape_field(&crate::dialog::clean_path(&clean));
        pending.push(format!("D\t{id}\t{fid}\t{escaped}"));
        self.keys_by_id.insert(id, key.clone());
        self.scopes_by_key.insert(key, entry.clone());
        entry
    }

    fn rebind_scope_path(
        &mut self,
        id: u64,
        new_dir: &Path,
        pending: &mut Vec<String>,
    ) -> ScopeEntry {
        let clean = clean_canonical(new_dir);
        let new_key = normalize_path_key(&clean);
        let fid = directory_file_id(&clean);
        if let Some(old_key) = self.keys_by_id.insert(id, new_key.clone()) {
            self.scopes_by_key.remove(&old_key);
        }
        let entry = ScopeEntry {
            id,
            fid,
            path: clean.clone(),
        };
        let fid_str = entry.fid.as_deref().unwrap_or("-");
        let escaped = escape_field(&crate::dialog::clean_path(&clean));
        pending.push(format!("D\t{id}\t{fid_str}\t{escaped}"));
        self.dead_lines += 1;
        self.scopes_by_key.insert(new_key, entry.clone());
        entry
    }

    fn scope_by_id(&self, id: u64) -> Option<&ScopeEntry> {
        let key = self.keys_by_id.get(&id)?;
        self.scopes_by_key.get(key)
    }
}

pub fn playlist_folder_in(state_root: &Path, root: &Path, id: &str) -> io::Result<Option<PathBuf>> {
    let _lock = Registry::lock_file(state_root)?;
    let mut reg = Registry::load_locked(state_root)?;
    let mut pending = Vec::new();
    let root_clean = clean_canonical(root);
    let root_key = normalize_path_key(&root_clean);

    let mut reg_match: Option<PathBuf> = None;
    if let Some(root_scope) = reg.scopes_by_key.get(&root_key).cloned()
        && let Some(&folder_id) = reg.playlists.get(&(root_scope.id, id.to_owned()))
        && let Some(folder_scope) = reg.scope_by_id(folder_id).cloned()
    {
        if folder_scope.path.is_dir()
            && folder_scope
                .path
                .parent()
                .is_some_and(|p| normalize_path_key(p) == root_key)
        {
            reg_match = Some(folder_scope.path);
        } else if let Some(expected_fid) = folder_scope.fid.as_deref() {
            // If the user renamed the playlist folder inside `root`, match its Windows File ID.
            for entry in fs::read_dir(&root_clean)? {
                let entry = entry?;
                if !entry.file_type()?.is_dir() {
                    continue;
                }
                if directory_file_id(&entry.path()).as_deref() == Some(expected_fid) {
                    let updated = reg.rebind_scope_path(folder_id, &entry.path(), &mut pending);
                    reg_match = Some(updated.path);
                    break;
                }
            }
        }
    }

    let suffix = format!(" [{id}]");
    let mut disk_matches: Vec<(PathBuf, bool)> = Vec::new();
    for entry in fs::read_dir(&root_clean)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let path = entry.path();
        if let Some(existing) = &reg_match
            && normalize_path_key(&path) == normalize_path_key(existing)
        {
            continue;
        }
        let marker = path.join(LEGACY_PLAYLIST_ID);
        let (matches, has_legacy_marker) = match fs::read_to_string(&marker) {
            Ok(value) => (value.trim() == id, true),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (
                entry.file_name().to_string_lossy().ends_with(&suffix),
                false,
            ),
            Err(error) => return Err(error),
        };
        if matches {
            disk_matches.push((path, has_legacy_marker));
        }
    }

    let total_matches = usize::from(reg_match.is_some()) + disk_matches.len();
    if total_matches > 1 {
        return Err(io::Error::other(format!(
            "More than one folder belongs to playlist {id}. Move the duplicate folder before retrying."
        )));
    }

    let found = if let Some(path) = reg_match {
        let legacy = path.join(LEGACY_PLAYLIST_ID);
        if legacy.is_file() {
            let _ = fs::remove_file(legacy);
        }
        Some(path)
    } else if let Some((path, has_legacy_marker)) = disk_matches.into_iter().next() {
        let root_scope = reg.ensure_scope(&root_clean, &mut pending);
        let folder_scope = reg.ensure_scope(&path, &mut pending);
        reg.playlists
            .insert((root_scope.id, id.to_owned()), folder_scope.id);
        pending.push(format!("P\t{}\t{id}\t{}", root_scope.id, folder_scope.id));
        reg.append_lines(&pending)?;
        pending.clear();
        if has_legacy_marker {
            let _ = fs::remove_file(path.join(LEGACY_PLAYLIST_ID));
        }
        Some(clean_canonical(&path))
    } else {
        None
    };

    if !pending.is_empty() {
        reg.append_lines(&pending)?;
    }
    Ok(found)
}

pub fn mark_playlist_in(state_root: &Path, directory: &Path, id: &str) -> io::Result<()> {
    if !valid_id(id, 2, 100) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Invalid playlist ID.",
        ));
    }
    let clean_dir = clean_canonical(directory);
    let legacy = clean_dir.join(LEGACY_PLAYLIST_ID);
    match fs::read_to_string(&legacy) {
        Ok(value) if value.trim() != id => {
            return Err(io::Error::other(
                "This folder belongs to a different playlist.",
            ));
        }
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    let _lock = Registry::lock_file(state_root)?;
    let mut reg = Registry::load_locked(state_root)?;
    let mut pending = Vec::new();
    let dir_key = normalize_path_key(&clean_dir);
    if let Some(existing_scope) = reg.scopes_by_key.get(&dir_key) {
        for ((_, existing_id), &folder_id) in &reg.playlists {
            if folder_id == existing_scope.id && existing_id != id {
                return Err(io::Error::other(
                    "This folder belongs to a different playlist.",
                ));
            }
        }
    }

    let parent = clean_dir.parent().unwrap_or(&clean_dir).to_path_buf();
    let root_scope = reg.ensure_scope(&parent, &mut pending);
    let folder_scope = reg.ensure_scope(&clean_dir, &mut pending);
    if reg.playlists.get(&(root_scope.id, id.to_owned())) != Some(&folder_scope.id) {
        reg.playlists
            .insert((root_scope.id, id.to_owned()), folder_scope.id);
        pending.push(format!("P\t{}\t{id}\t{}", root_scope.id, folder_scope.id));
    }
    reg.append_lines(&pending)?;
    if legacy.is_file() {
        let _ = fs::remove_file(legacy);
    }
    Ok(())
}

pub fn create_playlist_folder_in(
    state_root: &Path,
    root: &Path,
    title: &str,
    id: &str,
) -> io::Result<PathBuf> {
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
                if let Err(error) = mark_playlist_in(state_root, &folder, id) {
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

#[derive(Default)]
pub struct ArchiveIndex {
    state_root: PathBuf,
    scope_id: u64,
    entries: BTreeMap<String, String>,
}

impl ArchiveIndex {
    pub fn load_in(state_root: &Path, destination: &Path) -> io::Result<Self> {
        let clean_dest = clean_canonical(destination);
        let legacy_path = clean_dest.join(LEGACY_ARCHIVE_INDEX);
        let legacy_entries: Option<BTreeMap<String, String>> = match fs::read(&legacy_path) {
            Ok(bytes) => {
                let parsed: BTreeMap<String, String> =
                    serde_json::from_slice(&bytes).map_err(|error| {
                        io::Error::new(
                            io::ErrorKind::InvalidData,
                            format!("Cannot read {LEGACY_ARCHIVE_INDEX}: {error}"),
                        )
                    })?;
                if parsed
                    .iter()
                    .any(|(name, id)| name.is_empty() || !valid_id(id, 11, 11))
                {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("Invalid entry in {LEGACY_ARCHIVE_INDEX}."),
                    ));
                }
                Some(parsed)
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => return Err(error),
        };

        let _lock = Registry::lock_file(state_root)?;
        let mut reg = Registry::load_locked(state_root)?;
        let mut pending = Vec::new();
        let scope = reg.ensure_scope(&clean_dest, &mut pending);
        let mut entries = reg.media.get(&scope.id).cloned().unwrap_or_default();

        if let Some(legacy) = legacy_entries {
            for (name, id) in legacy {
                if entries.get(&name).map(String::as_str) != Some(id.as_str()) {
                    pending.push(format!("+\t{}\t{id}\t{}", scope.id, escape_field(&name)));
                    entries.insert(name, id);
                }
            }
        }
        if !pending.is_empty() {
            reg.append_lines(&pending)?;
        }
        if legacy_path.is_file() {
            let _ = fs::remove_file(&legacy_path);
        }

        Ok(Self {
            state_root: state_root.to_owned(),
            scope_id: scope.id,
            entries,
        })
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
        if self.scope_id == 0 {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Missing registry scope for archive index.",
            ));
        }

        let _lock = Registry::lock_file(&self.state_root)?;
        let line = format!("+\t{}\t{id}\t{}", self.scope_id, escape_field(&name));
        // True O(1) append without re-reading or re-parsing the existing registry log.
        Registry::append_raw_lines(&self.state_root, &[line])?;
        self.entries.insert(name, id.to_owned());
        Ok(())
    }

    fn remove_missing(&mut self, present: &HashSet<String>) -> io::Result<()> {
        let missing: Vec<String> = self
            .entries
            .keys()
            .filter(|name| !present.contains(*name))
            .cloned()
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        let _lock = Registry::lock_file(&self.state_root)?;
        let mut reg = Registry::load_locked(&self.state_root)?;
        let mut lines = Vec::with_capacity(missing.len());
        for name in &missing {
            lines.push(format!("-\t{}\t{}", self.scope_id, escape_field(name)));
            if let Some(map) = reg.media.get_mut(&self.scope_id) {
                map.remove(name);
            }
            reg.dead_lines += 2;
        }
        reg.append_lines(&lines)?;
        for name in missing {
            self.entries.remove(&name);
        }
        Ok(())
    }
}

/// Publish a completed staged file under a clean, non-overwriting name.
pub fn publish_staged_in(
    state_root: &Path,
    destination: &Path,
    staged: &Path,
    id: &str,
    index: &mut ArchiveIndex,
) -> io::Result<PathBuf> {
    let expected_work = work_directory_in(state_root, destination);
    if !valid_id(id, 11, 11) || staged.parent() != Some(expected_work.as_path()) {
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
                // Cross-drive destinations (e.g. C: staging -> D: media) and removable drives use buffered copy.
                let output = match fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&target)
                {
                    Ok(file) => file,
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                    Err(error) => return Err(error),
                };
                let copied = (|| -> io::Result<()> {
                    let mut reader =
                        io::BufReader::with_capacity(256 * 1024, fs::File::open(staged)?);
                    let mut writer = BufWriter::with_capacity(256 * 1024, output);
                    io::copy(&mut reader, &mut writer)?;
                    writer.flush()
                })();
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

pub fn archive_in(
    state_root: &Path,
    destination: &Path,
    format: &str,
) -> io::Result<NamedTempFile> {
    let mut index = ArchiveIndex::load_in(state_root, destination)?;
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
    let _ = index.remove_missing(&present);
    archive.flush()?;
    Ok(archive)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FolderStats {
    pub files: usize,
    pub playlists: usize,
    pub bytes: u64,
}

fn is_media_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            ext.eq_ignore_ascii_case("mp3")
                || ext.eq_ignore_ascii_case("mkv")
                || ext.eq_ignore_ascii_case("mp4")
        })
}

/// Fast bounded scan (top-level + immediate playlist folders) of saved media files in `destination`.
pub fn folder_stats(destination: &Path) -> FolderStats {
    let Ok(entries) = fs::read_dir(destination) else {
        return FolderStats::default();
    };
    let mut stats = FolderStats::default();
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let name = entry.file_name();
        if kind.is_file() {
            if is_media_extension(Path::new(&name))
                && let Ok(meta) = entry.metadata()
                && meta.len() > 0
            {
                stats.files += 1;
                stats.bytes = stats.bytes.saturating_add(meta.len());
            }
        } else if kind.is_dir() && !name.to_string_lossy().starts_with('.') {
            let Ok(sub_entries) = fs::read_dir(entry.path()) else {
                continue;
            };
            let mut has_media = false;
            for sub in sub_entries.flatten() {
                if sub.file_type().is_ok_and(|t| t.is_file())
                    && is_media_extension(Path::new(&sub.file_name()))
                    && let Ok(meta) = sub.metadata()
                    && meta.len() > 0
                {
                    stats.files += 1;
                    stats.bytes = stats.bytes.saturating_add(meta.len());
                    has_media = true;
                }
            }
            if has_media {
                stats.playlists += 1;
            }
        }
    }
    stats
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RegistryStats {
    pub folders: usize,
    pub playlists: usize,
    pub entries: usize,
    pub bytes: u64,
}

pub fn registry_stats() -> RegistryStats {
    let Ok(root) = state_root() else {
        return RegistryStats::default();
    };
    registry_stats_in(&root)
}

pub fn registry_stats_in(state_root: &Path) -> RegistryStats {
    let reg_path = state_root.join(REGISTRY_FILE);
    let Ok(meta) = fs::metadata(&reg_path) else {
        return RegistryStats::default();
    };
    let Ok(_lock) = Registry::lock_file(state_root) else {
        return RegistryStats {
            bytes: meta.len(),
            ..Default::default()
        };
    };
    let Ok(reg) = Registry::load_locked(state_root) else {
        return RegistryStats {
            bytes: meta.len(),
            ..Default::default()
        };
    };
    let entries = reg.media.values().map(BTreeMap::len).sum();
    let folders = reg.media.values().filter(|m| !m.is_empty()).count();
    RegistryStats {
        folders,
        playlists: reg.playlists.len(),
        entries,
        bytes: meta.len(),
    }
}

/// Safely prunes playlist and media entries whose folder was deleted while its parent
/// root directory is mounted and accessible (preserving entries for unplugged drives).
pub fn prune_missing_folders() -> io::Result<usize> {
    prune_missing_folders_in(&state_root()?)
}

pub fn prune_missing_folders_in(state_root: &Path) -> io::Result<usize> {
    let _lock = Registry::lock_file(state_root)?;
    let mut reg = Registry::load_locked(state_root)?;
    if reg.total_lines == 0 {
        return Ok(0);
    }

    let mut removed_entries = 0usize;
    let mut drop_playlists = Vec::new();
    let mut drop_scopes = HashSet::new();

    for (&(root_id, ref pl_id), &folder_id) in &reg.playlists {
        let Some(root_scope) = reg.scope_by_id(root_id).cloned() else {
            continue;
        };
        if !root_scope.path.is_dir() {
            // Root drive/folder is currently unavailable (e.g. unplugged drive); preserve records.
            continue;
        }
        let folder_exists = reg
            .scope_by_id(folder_id)
            .is_some_and(|folder| folder.path.is_dir());
        if !folder_exists {
            drop_playlists.push((root_id, pl_id.clone()));
            drop_scopes.insert(folder_id);
        }
    }

    // Also prune standalone media scopes whose parent directory is mounted and missing the scope.
    let scope_ids: Vec<u64> = reg.keys_by_id.keys().copied().collect();
    for scope_id in scope_ids {
        if drop_scopes.contains(&scope_id) {
            continue;
        }
        if let Some(scope) = reg.scope_by_id(scope_id)
            && !scope.path.is_dir()
            && scope.path.parent().is_some_and(Path::is_dir)
        {
            drop_scopes.insert(scope_id);
        }
    }

    for key in drop_playlists {
        if reg.playlists.remove(&key).is_some() {
            removed_entries += 1;
        }
    }
    for scope_id in drop_scopes {
        if let Some(media) = reg.media.remove(&scope_id) {
            removed_entries += media.len();
        }
        let still_referenced = reg.playlists.keys().any(|(r, _)| *r == scope_id)
            || reg.playlists.values().any(|&f| f == scope_id);
        if !still_referenced && let Some(key) = reg.keys_by_id.remove(&scope_id) {
            reg.scopes_by_key.remove(&key);
        }
    }

    if removed_entries > 0 || reg.dead_lines > 0 {
        reg.compact()?;
    }
    Ok(removed_entries)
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
        let state = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let first = lock_directory_in(state.path(), root.path()).unwrap();
        assert!(lock_directory_in(state.path(), root.path()).is_err());
        assert!(!root.path().join(LEGACY_LOCK_FILE).exists());
        drop(first);
        assert!(lock_directory_in(state.path(), root.path()).is_ok());
    }

    #[test]
    fn playlist_renames_reuse_existing_folder_without_dot_files_inside() {
        let state = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let original =
            create_playlist_folder_in(state.path(), root.path(), "Morning: mix / 夜", "PL_123")
                .unwrap();
        assert_eq!(original.file_name().unwrap(), "Morning mix 夜");
        assert!(!original.join(LEGACY_PLAYLIST_ID).exists());

        let renamed = root.path().join("New title");
        fs::rename(original, &renamed).unwrap();
        assert_eq!(
            playlist_folder_in(state.path(), root.path(), "PL_123").unwrap(),
            Some(clean_canonical(&renamed))
        );
        create_playlist_folder_in(state.path(), root.path(), "Duplicate", "PL_123").unwrap();
        // Two different folders claim the same playlist ID only if legacy/duplicate; second create rebinds,
        // while a legacy folder alongside a registered folder triggers the duplicate error:
        let legacy = root.path().join("Legacy [PL_123]");
        fs::create_dir(&legacy).unwrap();
        assert!(playlist_folder_in(state.path(), root.path(), "PL_123").is_err());
    }

    #[test]
    fn folder_collisions_and_legacy_playlists_migrate_cleanly() {
        let state = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("Mix")).unwrap();
        let folder = create_playlist_folder_in(state.path(), root.path(), "Mix", "PL_new").unwrap();
        assert_eq!(folder.file_name().unwrap(), "Mix (2)");
        assert_eq!(
            playlist_folder_in(state.path(), root.path(), "PL_new").unwrap(),
            Some(clean_canonical(&folder))
        );
        let legacy = root.path().join("Old mix [PL_old]");
        fs::create_dir(&legacy).unwrap();
        fs::write(legacy.join(LEGACY_PLAYLIST_ID), "PL_old\n").unwrap();
        assert_eq!(
            playlist_folder_in(state.path(), root.path(), "PL_old").unwrap(),
            Some(clean_canonical(&legacy))
        );
        assert!(!legacy.join(LEGACY_PLAYLIST_ID).exists());

        let renamed = root.path().join("Old mix");
        fs::rename(legacy, &renamed).unwrap();
        assert_eq!(
            playlist_folder_in(state.path(), root.path(), "PL_old").unwrap(),
            Some(clean_canonical(&renamed))
        );
        let reserved =
            create_playlist_folder_in(state.path(), root.path(), "CON.txt", "PL_reserved").unwrap();
        assert_eq!(reserved.file_name().unwrap(), "_CON.txt");
    }

    #[test]
    fn cleanup_removes_work_only_and_preserves_media_and_registry() {
        let state = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let work = work_directory_in(state.path(), root.path());
        fs::create_dir_all(&work).unwrap();
        fs::write(work.join("partial.part"), "partial").unwrap();
        fs::write(root.path().join("song.mp3"), "media").unwrap();
        mark_playlist_in(state.path(), root.path(), "PL_test").unwrap();

        clean_work_directory_in(state.path(), root.path()).unwrap();
        assert!(!work.exists());
        assert!(root.path().join("song.mp3").exists());
        assert!(!root.path().join(LEGACY_PLAYLIST_ID).exists());
        assert!(state.path().join(REGISTRY_FILE).is_file());
        clean_work_directory_in(state.path(), root.path()).unwrap();
    }

    #[test]
    fn publishing_preserves_existing_files_and_rolls_back_index_failures() {
        let state = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let work = work_directory_in(state.path(), root.path());
        fs::create_dir_all(&work).unwrap();
        let staged = work.join("Song [abcdefghijk].mp3");
        fs::write(&staged, "new audio").unwrap();
        fs::write(root.path().join("Song.mp3"), "original audio").unwrap();
        let mut index = ArchiveIndex::load_in(state.path(), root.path()).unwrap();
        let target = publish_staged_in(
            state.path(),
            root.path(),
            &staged,
            "abcdefghijk",
            &mut index,
        )
        .unwrap();
        assert_eq!(target, root.path().join("Song (2).mp3"));
        assert_eq!(
            fs::read(root.path().join("Song.mp3")).unwrap(),
            b"original audio"
        );
        assert_eq!(fs::read(&target).unwrap(), b"new audio");
        assert!(!staged.exists());
        assert!(!root.path().join(LEGACY_ARCHIVE_INDEX).exists());

        let staged = work.join("Other [lmnopqrstuv].mp3");
        fs::write(&staged, "audio").unwrap();
        let mut broken = ArchiveIndex {
            state_root: state.path().to_path_buf(),
            scope_id: 0,
            entries: BTreeMap::new(),
        };
        assert!(
            publish_staged_in(
                state.path(),
                root.path(),
                &staged,
                "lmnopqrstuv",
                &mut broken
            )
            .is_err()
        );
        assert!(staged.exists());
        assert!(!root.path().join("Other.mp3").exists());
        assert!(broken.entries.is_empty());
    }

    #[test]
    fn invalid_archive_is_reported_and_preserved() {
        let state = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(LEGACY_ARCHIVE_INDEX);
        fs::write(&path, "{broken").unwrap();
        assert!(ArchiveIndex::load_in(state.path(), root.path()).is_err());
        assert!(archive_in(state.path(), root.path(), "mp3").is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "{broken");
    }

    #[test]
    fn refresh_after_deletion_and_growth_only_skips_existing_items() {
        let state = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let folder = create_playlist_folder_in(state.path(), root.path(), "Mix", "PL_mix").unwrap();
        let work = work_directory_in(state.path(), &folder);
        fs::create_dir_all(&work).unwrap();
        let mut index = ArchiveIndex::load_in(state.path(), &folder).unwrap();
        for n in 0..10 {
            let id = format!("Song{n:07}");
            let staged = work.join(format!("Track {n} [{id}].mp3"));
            fs::write(&staged, "audio").unwrap();
            publish_staged_in(state.path(), &folder, &staged, &id, &mut index).unwrap();
        }
        // Verify playlist folder contains ONLY the 10 media files — zero hidden dot files!
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 10);

        for n in 0..3 {
            fs::remove_file(folder.join(format!("Track {n}.mp3"))).unwrap();
        }
        assert_eq!(
            playlist_folder_in(state.path(), root.path(), "PL_mix").unwrap(),
            Some(clean_canonical(&folder))
        );
        let skip =
            fs::read_to_string(archive_in(state.path(), &folder, "mp3").unwrap().path()).unwrap();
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
        let state = tempfile::tempdir().unwrap();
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
        let archive = archive_in(state.path(), root.path(), "mp3").unwrap();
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
        let state = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let mp3 = root.path().join("Night Train - Test Artist.mp3");
        let mkv = root.path().join("Night Train.mkv");
        let empty = root.path().join("Empty Track.mp3");
        fs::write(&mp3, "audio").unwrap();
        fs::write(&mkv, "video").unwrap();
        fs::write(&empty, "").unwrap();

        let mut index = ArchiveIndex::load_in(state.path(), root.path()).unwrap();
        index.record("abcdefghijk", &mp3).unwrap();
        index.record("abcdefghijk", &mkv).unwrap();
        index.record("lmnopqrstuv", &empty).unwrap();

        let mp3_archive =
            fs::read_to_string(archive_in(state.path(), root.path(), "mp3").unwrap().path())
                .unwrap();
        assert_eq!(
            mp3_archive.lines().collect::<Vec<_>>(),
            vec!["youtube abcdefghijk"]
        );

        let mkv_archive =
            fs::read_to_string(archive_in(state.path(), root.path(), "mkv").unwrap().path())
                .unwrap();
        assert_eq!(
            mkv_archive.lines().collect::<Vec<_>>(),
            vec!["youtube abcdefghijk"]
        );

        fs::remove_file(&mp3).unwrap();
        let mp3_after_delete =
            fs::read_to_string(archive_in(state.path(), root.path(), "mp3").unwrap().path())
                .unwrap();
        assert!(mp3_after_delete.is_empty());

        let mkv_still_present =
            fs::read_to_string(archive_in(state.path(), root.path(), "mkv").unwrap().path())
                .unwrap();
        assert_eq!(
            mkv_still_present.lines().collect::<Vec<_>>(),
            vec!["youtube abcdefghijk"]
        );
    }

    #[test]
    fn registry_scales_to_ten_thousand_entries_compactly_and_recovers_partial_writes() {
        let state = tempfile::tempdir().unwrap();
        let root = tempfile::tempdir().unwrap();
        let index = ArchiveIndex::load_in(state.path(), root.path()).unwrap();
        let mut lines = Vec::with_capacity(10_000);
        for i in 0..10_000usize {
            lines.push(format!(
                "+\t{}\tTrack{i:06}\tTrack {i:05} - Artist Name.mp3",
                index.scope_id
            ));
        }
        {
            let _lock = Registry::lock_file(state.path()).unwrap();
            let mut reg = Registry::load_locked(state.path()).unwrap();
            reg.append_lines(&lines).unwrap();
        }
        let reg_bytes = fs::metadata(state.path().join(REGISTRY_FILE))
            .unwrap()
            .len();
        assert!(
            reg_bytes < 600_000,
            "10k entries took {reg_bytes} bytes, expected < 600 KB"
        );
        // Simulate a truncated trailing line without newline due to abrupt crash.
        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(state.path().join(REGISTRY_FILE))
            .unwrap();
        file.write_all(b"+\t1\tTRUNCATED_ID\tHalf").unwrap();
        drop(file);

        let stats = registry_stats_in(state.path());
        assert_eq!(stats.entries, 10_000);
        assert_eq!(stats.folders, 1);
    }

    #[test]
    fn prune_missing_folders_removes_deleted_playlists_but_preserves_unmounted_roots() {
        let state = tempfile::tempdir().unwrap();
        let mounted_root = tempfile::tempdir().unwrap();
        let deleted_pl =
            create_playlist_folder_in(state.path(), mounted_root.path(), "Gone", "PL_gone")
                .unwrap();
        let mut idx = ArchiveIndex::load_in(state.path(), &deleted_pl).unwrap();
        let song = deleted_pl.join("Track.mp3");
        fs::write(&song, "audio").unwrap();
        idx.record("abcdefghijk", &song).unwrap();

        // Simulate an unplugged external drive root whose folder doesn't exist right now.
        let unmounted_parent = mounted_root.path().join("UnpluggedDrive/Music");
        let unmounted_pl = unmounted_parent.join("Roadtrip");
        {
            let _lock = Registry::lock_file(state.path()).unwrap();
            let mut reg = Registry::load_locked(state.path()).unwrap();
            let mut pending = Vec::new();
            let root_scope = reg.ensure_scope(&unmounted_parent, &mut pending);
            let pl_scope = reg.ensure_scope(&unmounted_pl, &mut pending);
            pending.push(format!("P\t{}\tPL_usb\t{}", root_scope.id, pl_scope.id));
            pending.push(format!("+\t{}\tlmnopqrstuv\tRoad.mp3", pl_scope.id));
            reg.append_lines(&pending).unwrap();
        }

        // Delete the playlist folder on the mounted root.
        fs::remove_dir_all(&deleted_pl).unwrap();

        let pruned = prune_missing_folders_in(state.path()).unwrap();
        assert_eq!(pruned, 2); // 1 playlist binding + 1 media entry

        let stats = registry_stats_in(state.path());
        assert_eq!(stats.playlists, 1); // Unplugged USB playlist preserved!
        assert_eq!(stats.entries, 1);
    }

    #[test]
    fn folder_stats_and_byte_formatting_report_exact_non_empty_media_totals() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("track [12345678901].mp3"), vec![1u8; 1500]).unwrap();
        fs::write(root.path().join("clip [12345678902].mp4"), vec![2u8; 2500]).unwrap();
        fs::write(root.path().join("empty [12345678903].mkv"), []).unwrap();
        fs::write(root.path().join("notes.txt"), "ignored").unwrap();
        let sub = root.path().join("Playlist A");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("Sub Song.mp3"), vec![3u8; 1000]).unwrap();

        let stats = folder_stats(root.path());
        assert_eq!(stats.files, 3);
        assert_eq!(stats.playlists, 1);
        assert_eq!(stats.bytes, 5000);
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KiB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MiB");
    }
}
