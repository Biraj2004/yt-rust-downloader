<p align="center">
  <img src="docs/assets/icon.svg" width="96" height="96" alt="YT Rust Downloader logo">
</p>
<h1 align="center">YT Rust Downloader</h1>
<p align="center">A fast, lightweight native Windows app for saving YouTube music and video without Electron overhead.</p>
<p align="center">
  <a href="https://biraj2004.github.io/yt-rust-downloader/">Website</a> ·
  <a href="https://rustyard.store/apps/yt-rust-downloader/">Rustyard</a> ·
  <a href="https://github.com/Biraj2004/yt-rust-downloader/releases">Releases</a> ·
  <a href="guide/USAGE.md">User guide</a> ·
  <a href="guide/BUILD.md">Build from source</a> ·
  <a href="https://github.com/Biraj2004/yt-rust-downloader/issues/new/choose">Report an issue</a> ·
  <a href="LICENSE">MIT</a>
</p>
<p align="center">
  <a href="https://github.com/Biraj2004/yt-rust-downloader/releases/latest">
    <img src="https://img.shields.io/github/v/release/Biraj2004/yt-rust-downloader?style=flat&color=f8a9b9&label=Release" alt="Latest release">
  </a>
  <a href="https://rustyard.store/apps/yt-rust-downloader/">
    <img src="https://rustyard.store/badge.svg" alt="Listed on Rustyard">
  </a>
  <a href="https://biraj2004.github.io/yt-rust-downloader/">
    <img src="https://img.shields.io/badge/Platform-Windows%20x64-52313d?style=flat" alt="Windows x64">
  </a>
  <a href="https://www.rust-lang.org/">
    <img src="https://img.shields.io/badge/Language-Rust-de5b33?style=flat&logo=rust&logoColor=white" alt="Written in Rust">
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/Biraj2004/yt-rust-downloader?style=flat&color=392831&label=License" alt="MIT License">
  </a>
</p>

## Why native Rust

Instead of bundling Chromium or WebView2, YT Rust Downloader renders natively with **Rust**, **egui/eframe**, and **Win32 APIs**—inspired by the native efficiency of [ytm-rs](https://github.com/grapedjuice/ytm-rs) and the focused downloader UX of [Seal](https://github.com/JunkFood02/Seal).

- **Portable footprint.** The Windows x64 v1.0.7 executable measured 4.52 MiB, excluding external tools.
- **Idle memory.** That build used 36.0 MiB of private memory and 76.7 MiB of working set on Windows 10 Build 19045 x64, 12 seconds after launch with no active download.
- **RTSS overlay safe**: Exports `RTSSHooksCompatibility = 0` so RivaTuner Statistics Server does not draw an FPS counter inside the app window.
- **Clean security model**: Strict YouTube/YouTube Music URL host & ID allowlist, `--ignore-config --no-plugin-dirs` subprocess isolation, Windows Job Object termination on cancel/exit, and HTTPS + SHA-256 checksum verification for managed tool downloads.

## Features

| Mode | Output & Quality | Controls & Options |
| --- | --- | --- |
| **Music** | **Best MP3 quality (`VBR 0`)** | Single or playlist, `Title – Artist` or `Title only` naming, **Embed metadata** (tags + square cover art, **on by default**) |
| **Video** | **MKV** or **MP4** up to **4K** or **Best** | Single or playlist, `Auto` stream copy or `H.265` encode, **Embed metadata** (on by default), **Embed subtitles** (off by default) |
| **Playlists** | Dual progress & smart refresh | Per-track and overall progress with clean tabular readouts; reuses playlist folders by Windows File ID and skips indexed files on disk |
| **Media-only folders** | Compact C: drive registry | Stores playlist bindings, track indexes, locks, and temp staging in `%LOCALAPPDATA%\YT Rust Downloader\`, keeping Music and Video folders 100% clutter-free |
| **Folders & Tools** | Live size & SHA-256 verification | Asynchronous folder file count & size readout, clean explorer launch, auto Windows PATH / managed `yt-dlp`, `FFmpeg`, `FFprobe`, `Deno` setup |

See the [User guide](guide/USAGE.md), [Architecture & verification handoff](guide/HANDOFF.md), and [Dependency licenses](guide/THIRD_PARTY.md).

## Run on Windows

Download either Windows x64 build from [Releases](https://github.com/Biraj2004/yt-rust-downloader/releases), or install via [Rustyard](https://rustyard.store/apps/yt-rust-downloader/) (**Verified build**):

```powershell
rustyard install yt-rust-downloader
```

| Release file | What it does | Best for |
| --- | --- | --- |
| **`yt-rust-downloader-<version>-windows-x64-setup.exe`** (Installer) | Installs per-user into `C:\Users\<Username>\AppData\Local\Programs\YT Rust Downloader\` (`%LOCALAPPDATA%\Programs\YT Rust Downloader\`, no admin rights needed) and shows the full destination path on the setup screen. Creates a Start Menu shortcut (plus optional Desktop and Uninstall shortcuts), includes a native `unins000.exe` uninstaller with the app icon, registers in Windows **Installed apps**, and is reused automatically for silent in-app auto-updates. **Keep the default location for best compatibility.** | **Recommended for long-term daily use** on your main PC |
| **`yt-rust-downloader-<version>-windows-x64.exe`** (Portable / Direct EXE) | Runs directly without installation, shortcuts, or an uninstaller. Use the in-app updater in a writable folder or replace the `.exe` manually. | **Quick trials, USB/portable folders, or no-install setups** |

Both builds run the same app and store preferences (`C:\Users\<Username>\AppData\Local\YT Rust Downloader\settings.json`), playlist registry/staging (`C:\Users\<Username>\AppData\Local\YT Rust Downloader\`), and app-managed tools (`C:\Users\<Username>\AppData\Local\YT Rust Downloader\engines\`) under `%LOCALAPPDATA%\YT Rust Downloader\`. Downloaded Music and Video files save to `C:\Users\<Username>\Downloads\` by default until you pick custom folders. The app checks GitHub Releases at startup and offers updates from **About** or the update banner. For the installed build, auto-updates verify the downloaded setup asset and upgrade the installed location in place (default: `C:\Users\<Username>\AppData\Local\Programs\YT Rust Downloader\`). Portable updates require a writable app folder. Each release includes `.sha256` checksum files and `third-party-licenses.txt`.

Music and Video remember separate save folders. Media filenames and new playlist folders omit IDs. Playlist bindings, track history (`registry.log`, ~46 B/track), locks, and temporary staging stay in `%LOCALAPPDATA%\YT Rust Downloader` so your download folders contain only your music and video files. Legacy `.yt-rust-playlist` and `.yt-rust-archive` folders migrate automatically on reuse.

If any media engine is missing on first run, open **Tools** and click **Set up missing tools** to install SHA-256 verified builds into Local AppData. Systems with `yt-dlp`, `FFmpeg`, `FFprobe`, and `Deno` or `Node.js` on Windows PATH are detected automatically.

### Command-line multi-tool setup script (Windows)

Prefer setting up or updating the full toolchain from Windows Terminal / CMD (including configuring the Windows **System Environment Variable `Path`**)? Run [`scripts/Win_Install_YT_Downloader_Tools_And_Set_Env_Path.bat`](scripts/Win_Install_YT_Downloader_Tools_And_Set_Env_Path.bat).

- **All 5 suite tools covered**: `yt-dlp`, `FFmpeg Suite` (`ffmpeg`, `ffprobe`, `ffplay`), `Deno` (`>= 2.3.0`), `Node.js LTS` (`>= 22.0.0`), and `YT Rust Downloader`.
- **Detect first, elevate only when needed**: Audits local binaries, System `Path` (`HKLM`), and User `Path` (`HKCU`) read-only with no UAC prompt; only requests Administrator elevation (`RunAs`) when installs, updates, or **System `Path` (`HKLM`)** edits are required (or choose `--user-path` / `U` for per-user `%LOCALAPPDATA%` without UAC).
- **Safe & verified**: Verifies official SHA-256 checksums + binary headers, installs system tools under `%ProgramData%\YT-Downloader-Tools`, prepends ahead of older copies, and preserves `REG_EXPAND_SZ` (`%SystemRoot%`, `%USERPROFILE%`, etc.).
- **CLI flags**: `--audit` (read-only status check), `--all`, `--path-only`, `--tools ytdlp,ffmpeg,deno,node,app`, `--user-path`, `--system-path`, `--yes`.

## Support & Reporting Issues

Encountered a crash, failed download, or Windows setup issue?

- Check the [User guide](guide/USAGE.md) for format, playlist registry, and tool setup notes.
- Open **About -> Report an issue** inside the app (or click **Copy error details** on any download error card), or file a structured report directly via [GitHub Issues](https://github.com/Biraj2004/yt-rust-downloader/issues/new/choose). Please redact personal file paths or private URLs before posting.

## Credits & Open Source

- **Author & Maintainer**: [Biraj Sarkar](https://github.com/Biraj2004) — creator of YT Rust Downloader and [simple-ytmusic-downloader](https://github.com/Biraj2004/simple-ytmusic-downloader) (which shaped the playlist ID archive and Windows FFmpeg workflows).
- **Inspiration**: [ytm-rs](https://github.com/grapedjuice/ytm-rs) by `grapedjuice` (native Rust + `egui` architecture, low-memory philosophy, and visual direction) and [Seal](https://github.com/JunkFood02/Seal) by `JunkFood02` (focused audio/video downloader experience).
- **Media Engines & Runtimes**: [yt-dlp](https://github.com/yt-dlp/yt-dlp) (media retrieval), [FFmpeg and FFprobe](https://ffmpeg.org/) (encoding, muxing, and tagging), [Gyan Doshi](https://www.gyan.dev/ffmpeg/builds/) (verified Windows FFmpeg builds), [Deno](https://github.com/denoland/deno) (primary YouTube JavaScript runtime `>= v2.3`), and [Node.js](https://nodejs.org/) (fallback runtime `>= v22`).
- **Desktop & Packaging**: [egui and eframe](https://github.com/emilk/egui) by Emil Ernerfeldt (immediate-mode desktop UI) and [Inno Setup](https://jrsoftware.org/inno-setup/) by Jordan Russell (per-user Windows installer).

See [Dependency licenses](guide/THIRD_PARTY.md) and [MIT License](LICENSE).
