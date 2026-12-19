use std::{
    env,
    ffi::OsString,
    fs, io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    ptr,
};

use windows_sys::{
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND,
        System::Registry::{
            HKEY_CURRENT_USER, REG_EXPAND_SZ, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
            RegGetValueW, RegSetKeyValueW,
        },
        UI::WindowsAndMessaging::{
            HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
        },
    },
    w,
};

const MAX_UNITS: usize = 32_767;

pub fn same_dir(left: &Path, right: &Path) -> bool {
    fn normalized(path: &Path) -> String {
        crate::dialog::clean_path(path)
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    }
    normalized(left) == normalized(right)
}

fn edit_path(original: &[u16], append: &[PathBuf], refresh: &[PathBuf]) -> io::Result<Vec<u16>> {
    const SEPARATOR: u16 = b';' as u16;
    const QUOTE: u16 = b'"' as u16;

    let encode = |path: &Path| -> io::Result<Vec<u16>> {
        let entry: Vec<_> = path.as_os_str().encode_wide().collect();
        if entry
            .iter()
            .any(|unit| matches!(*unit, 0 | SEPARATOR | QUOTE | 37))
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "A tool folder contains a character that Windows PATH cannot safely store here.",
            ));
        }
        Ok(entry)
    };

    let mut quoted = false;
    let mut entries: Vec<Vec<u16>> = original
        .split(|unit| {
            if *unit == QUOTE {
                quoted = !quoted;
            }
            *unit == SEPARATOR && !quoted
        })
        .map(<[u16]>::to_vec)
        .collect();
    if quoted {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Windows User PATH contains an unmatched quote.",
        ));
    }
    let matches_dir = |entry: &[u16], path: &Path| {
        let value = OsString::from_wide(entry);
        let text = value.to_string_lossy();
        same_dir(Path::new(text.trim().trim_matches('"')), path)
    };
    for current in refresh {
        let Some(root) = current.parent() else {
            continue;
        };
        let encoded = encode(current)?;
        let mut has_current = entries.iter().any(|entry| matches_dir(entry, current));
        entries.retain_mut(|entry| {
            let value = OsString::from_wide(entry);
            let text = value.to_string_lossy();
            let path = Path::new(text.trim().trim_matches('"'));
            let managed = path.parent().is_some_and(|parent| same_dir(parent, root))
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        name.strip_prefix("engine-").is_some_and(|suffix| {
                            !suffix.is_empty()
                                && suffix.bytes().all(|byte| byte.is_ascii_alphanumeric())
                        })
                    });
            if !managed || matches_dir(entry, current) {
                return true;
            }
            if has_current {
                return false;
            }
            entry.clone_from(&encoded);
            has_current = true;
            true
        });
    }
    for path in append {
        if !entries.iter().any(|entry| matches_dir(entry, path)) {
            if entries.last().is_some_and(Vec::is_empty) {
                entries.pop();
            }
            entries.push(encode(path)?);
        }
    }
    let value = entries.join(&SEPARATOR);
    if value.len() > MAX_UNITS {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Windows User PATH is too long to add these folders.",
        ));
    }
    Ok(value)
}

fn read_path(subkey: windows_sys::core::PCWSTR) -> io::Result<(u32, Vec<u16>)> {
    let mut value = vec![0u16; MAX_UNITS + 1];
    let mut bytes = (value.len() * size_of::<u16>()) as u32;
    let mut kind = REG_EXPAND_SZ;
    // Read the literal string so existing environment variable references survive the write.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey,
            w!("Path"),
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND,
            &mut kind,
            value.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    match status {
        0 => {
            value.truncate((bytes as usize / size_of::<u16>()).saturating_sub(1));
            Ok((kind, value))
        }
        ERROR_FILE_NOT_FOUND => Ok((REG_EXPAND_SZ, Vec::new())),
        error => Err(io::Error::from_raw_os_error(error as i32)),
    }
}

fn write_path(subkey: windows_sys::core::PCWSTR, kind: u32, mut value: Vec<u16>) -> io::Result<()> {
    value.push(0);
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            subkey,
            w!("Path"),
            kind,
            value.as_ptr().cast(),
            (value.len() * size_of::<u16>()) as u32,
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}

pub fn apply(append: &[PathBuf], refresh: &[PathBuf]) -> io::Result<bool> {
    if append.is_empty() && refresh.is_empty() {
        return Ok(false);
    }
    let local = env::var_os("LOCALAPPDATA")
        .ok_or_else(|| io::Error::other("Local AppData is unavailable."))?;
    let state = PathBuf::from(local).join("YT Rust Downloader/engines");
    fs::create_dir_all(&state)?;
    let _lock = crate::storage::lock_directory(&state)?;
    let subkey = w!("Environment");
    let (kind, before) = read_path(subkey)?;
    let known: Vec<_> = if append.is_empty() {
        Vec::new()
    } else {
        crate::tools::configured_path().collect()
    };
    let missing: Vec<_> = append
        .iter()
        .filter(|path| !known.iter().any(|existing| same_dir(existing, path)))
        .cloned()
        .collect();
    let mut refresh = refresh.to_vec();
    for kind in [crate::tools::Kind::Ytdlp, crate::tools::Kind::Ffmpeg] {
        if let Some(current) =
            crate::managed::executable(kind).and_then(|path| path.parent().map(Path::to_owned))
            && append.iter().any(|path| same_dir(path, &current))
        {
            refresh.push(current);
        }
    }
    let after = edit_path(&before, &missing, &refresh)?;
    if before == after {
        return Ok(false);
    }
    // One write publishes both folders while retaining the original registry value type.
    write_path(subkey, kind, after)?;
    // Existing terminals keep their environment. Notify Explorer to refresh for new ones.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            w!("Environment") as isize,
            SMTO_ABORTIFHUNG,
            150,
            ptr::null_mut(),
        );
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_two_folders_once_and_keeps_existing_value_text() {
        let before: Vec<_> =
            r#"%USERPROFILE%\bin;"C:\Quoted;Folder";C:\Other"#.encode_utf16().collect();
        let first = PathBuf::from(r"C:\Tools With Spaces\yt-dlp");
        let second = PathBuf::from(r"C:\Tools\FFmpeg");
        let after = edit_path(&before, &[first, second.clone()], &[]).unwrap();
        assert_eq!(
            String::from_utf16(&after).unwrap(),
            r#"%USERPROFILE%\bin;"C:\Quoted;Folder";C:\Other;C:\Tools With Spaces\yt-dlp;C:\Tools\FFmpeg"#
        );
        assert_eq!(
            edit_path(
                &after,
                &[second, PathBuf::from(r"c:\tools with spaces\YT-DLP\")],
                &[]
            )
            .unwrap(),
            after
        );
    }

    #[test]
    fn rotates_registered_managed_directory_without_enrolling_a_missing_one() {
        let new = PathBuf::from(r"C:\App\ffmpeg\engine-new");
        let before: Vec<_> = r"C:\Other;C:\App\ffmpeg\engine-old;%APPDATA%\shims"
            .encode_utf16()
            .collect();
        let changes = [new];
        assert_eq!(
            String::from_utf16(&edit_path(&before, &[], &changes).unwrap()).unwrap(),
            r"C:\Other;C:\App\ffmpeg\engine-new;%APPDATA%\shims"
        );
        assert!(edit_path(&[], &[], &changes).unwrap().is_empty());
    }

    #[test]
    #[ignore = "writes a temporary registry key under Windows HKCU Software"]
    fn windows_registry_roundtrip_preserves_path_type_and_unexpanded_values() {
        use windows_sys::Win32::System::Registry::RegDeleteKeyW;

        struct TestKey(Vec<u16>);
        impl Drop for TestKey {
            fn drop(&mut self) {
                unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, self.0.as_ptr()) };
            }
        }

        let scratch = tempfile::tempdir().unwrap();
        let name = scratch.path().file_name().unwrap().to_string_lossy();
        let key = TestKey(
            format!("Software\\YT Rust Downloader PATH test {name}\0")
                .encode_utf16()
                .collect(),
        );
        let subkey = key.0.as_ptr();
        assert_eq!(read_path(subkey).unwrap(), (REG_EXPAND_SZ, Vec::new()));
        let initial: Vec<_> = r"%USERPROFILE%\bin;C:\既存".encode_utf16().collect();
        write_path(subkey, REG_EXPAND_SZ, initial.clone()).unwrap();
        let (kind, before) = read_path(subkey).unwrap();
        assert_eq!(kind, REG_EXPAND_SZ);
        assert_eq!(before, initial);
        let folders = [
            PathBuf::from(r"C:\Tools\yt-dlp"),
            PathBuf::from(r"C:\Tools\FFmpeg"),
        ];
        let after = edit_path(&before, &folders, &[]).unwrap();
        write_path(subkey, kind, after.clone()).unwrap();
        assert_eq!(read_path(subkey).unwrap(), (kind, after));
    }
}
