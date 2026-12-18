use std::{
    env,
    ffi::OsString,
    io,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        Foundation::{ERROR_CANCELLED, HANDLE, HWND},
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize,
        },
        UI::Shell::{
            Common::COMDLG_FILTERSPEC, FOLDERID_Downloads, FOS_DONTADDTORECENT, FOS_FILEMUSTEXIST,
            FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
            FileOpenDialog, IFileOpenDialog, IShellItem, KF_FLAG_DEFAULT,
            SHCreateItemFromParsingName, SHGetKnownFolderPath, SIGDN_FILESYSPATH,
        },
    },
    core::{PCWSTR, PWSTR},
    w,
};

use crate::process::hidden;

struct Apartment;

impl Drop for Apartment {
    fn drop(&mut self) {
        // These guards are created and dropped on the picker thread.
        unsafe { CoUninitialize() };
    }
}

fn take_path(value: PWSTR) -> PathBuf {
    // The Shell returns a NUL-terminated, task-allocated string on success.
    unsafe {
        let path = OsString::from_wide(value.as_wide());
        CoTaskMemFree(Some(value.0.cast()));
        path.into()
    }
}

pub fn downloads_folder() -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, HANDLE::default()) }
        .ok()
        .map(take_path)
}

pub fn pick(owner: isize, folder: bool, initial: &Path) -> io::Result<Option<PathBuf>> {
    // All COM interfaces stay on the worker's STA. The dialog runs its own modal loop.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).map_err(io::Error::other)?;
        let _apartment = Apartment;
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
            .map_err(io::Error::other)?;
        let mut options = dialog.GetOptions().map_err(io::Error::other)?
            | FOS_FORCEFILESYSTEM
            | FOS_PATHMUSTEXIST
            | FOS_NOCHANGEDIR
            | FOS_DONTADDTORECENT;
        if folder {
            options |= FOS_PICKFOLDERS;
            dialog
                .SetTitle(w!("Choose your download folder"))
                .map_err(io::Error::other)?;
        } else {
            options |= FOS_FILEMUSTEXIST;
            dialog
                .SetTitle(w!("Locate the executable"))
                .map_err(io::Error::other)?;
            dialog
                .SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: w!("Windows executables"),
                    pszSpec: w!("*.exe"),
                }])
                .map_err(io::Error::other)?;
        }
        dialog.SetOptions(options).map_err(io::Error::other)?;
        if initial.is_dir() {
            let mut wide: Vec<_> = initial.as_os_str().encode_wide().collect();
            wide.push(0);
            if let Ok(item) =
                SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(wide.as_ptr()), None)
            {
                let _ = dialog.SetFolder(&item);
            }
        }
        if let Err(error) = dialog.Show(HWND(owner)) {
            return if error.code() == ERROR_CANCELLED.to_hresult() {
                Ok(None)
            } else {
                Err(io::Error::other(error))
            };
        }
        let item = dialog.GetResult().map_err(io::Error::other)?;
        let value = item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(io::Error::other)?;
        Ok(Some(take_path(value)))
    }
}

pub fn open_folder(path: &Path) -> io::Result<()> {
    let explorer = env::var_os("SystemRoot")
        .map(PathBuf::from)
        .ok_or_else(|| io::Error::other("SystemRoot is unavailable."))?
        .join("explorer.exe");
    let display = path.to_string_lossy();
    let unc = display
        .strip_prefix(r"\\?\UNC\")
        .map(|rest| format!(r"\\{rest}"));
    let argument = unc
        .as_deref()
        .or_else(|| display.strip_prefix(r"\\?\"))
        .unwrap_or(&display);
    hidden(explorer).arg(argument).spawn().map(|_| ())
}
