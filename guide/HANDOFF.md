# Project handoff

YT Rust Downloader is a native Windows x64 desktop app built in Rust (`egui`/`eframe` + Win32 APIs). It accepts public YouTube and YouTube Music links and saves single items or playlists as best-quality MP3 (VBR 0), MKV, or MP4.

![Download flow](flows.svg)

## Source map

| File | Responsibility |
| --- | --- |
| `src/main.rs`, `build.rs`, `packaging/app.def` | Window/taskbar AppUserModelID, embedded icon resource, and `RTSSHooksCompatibility = 0` PE export |
| `src/ui.rs`, `src/ui/design.rs` | Theme tokens, vector icons, navigation, Music/Video/Tools/About views, progress and update controls |
| `src/dialog.rs`, `src/settings.rs` | Native dialogs, path display cleanup, Downloads lookup and local JSON settings with separate Music and Video destinations |
| `src/request.rs` | Strict YouTube URL & ID validation, naming/metadata flags, canonical `Request` |
| `src/tools.rs`, `src/managed.rs`, `src/user_path.rs`, `src/app_update.rs` | Tool discovery and version checks, managed installs, User PATH registration and app updates |
| `src/video.rs`, `src/placement.rs` | Video presets, metadata/subtitle flags, DPI-aware monitor centering & min/max resize limits |
| `src/download.rs`, `src/process.rs` | Single-worker engine runner, per-item & playlist progress parser, byte tracking, Windows Job Object ownership |
| `src/storage.rs` | Local AppData locks, staging work directories, compact append-only `registry.log`, Windows File ID rename tracking, skip archive reconstruction, and folder/registry statistics |
| `site/`, `docs/` | Vite + React + Tailwind CSS v4 + Motion marketing website compiled into static `docs/` for GitHub Pages |
| `packaging/`, `.github/workflows/` | Icon generator (`generate-icon.ps1`), Inno Setup installer, Windows CI & Pages deploy |

## Design & resource decisions

- **Desktop rendering.** Event-driven `egui` renders via `glow`. The v1.0.7 x64 EXE measured 4.52 MiB before external tools. On Windows 10 build 19045 it used 36.0 MiB of private memory and 76.7 MiB of working set 12 seconds after launch with no download running.
- **RTSS overlay suppression**: `src/main.rs` exports `RTSSHooksCompatibility = 0` via `packaging/app.def` (GNU) and `/EXPORT:RTSSHooksCompatibility,DATA` (MSVC) so RivaTuner Statistics Server skips OpenGL overlay injection.
- **Per-item + playlist progress without overhead**: `yt-dlp` streams `YR_ITEM %(playlist_index)s %(n_entries,playlist_count)s %(title)j`, `YR_PROGRESS` (percentage, speed, downloaded/total bytes), and `YR_SAVED %(id)j %(filepath)j` inside the single lazy-playlist run—zero extra network queries and bounded string buffers in memory.
- **Non-blocking folder metrics**: `storage::folder_stats` performs a bounded scan (top-level media plus immediate playlist subfolders) of non-empty media files on a background thread at startup, destination change, and download completion.
- **Playlist refresh & clean folders**: Playlist bindings, Windows File IDs (for renamed folders), and filename-to-ID records live in `%LOCALAPPDATA%\YT Rust Downloader\registry.log` (~46 bytes/track with automatic compaction). Directory locks (`locks/`) and temporary yt-dlp staging (`work/`) also stay in Local AppData so user Music and Video folders remain 100% media-only. Legacy `.yt-rust-playlist` and `.yt-rust-archive` files migrate automatically on first reuse.
- **Output collisions**: yt-dlp stages each completed file with its video ID in `%LOCALAPPDATA%\YT Rust Downloader\work\<scope>`. The app publishes it under a clean name, adding a numeric suffix when needed, and appends the final filename to `registry.log`. It uses a hard link when supported on the same volume and a 256 KiB buffered copy across drives.
- **App updates**: Startup and manual checks query GitHub Releases. Installed updates launch setup (`/SILENT /SP- /CLOSEAPPLICATIONS /NORESTART`) over the existing installation location (default `C:\Users\<Username>\AppData\Local\Programs\YT Rust Downloader\`, shown in full by `setup.iss`), preserving settings/registry in `%LOCALAPPDATA%\YT Rust Downloader\`. Portable updates require a writable directory and launch the replacement.
- **Explicit security boundaries**: Strict URL host/scheme/ID validation, `--` argument separator, `--ignore-config --no-plugin-dirs`, Local AppData `locks/` and `work/<scope>` staging, Job Object process-tree cleanup, and SHA-256 checksum validation before atomic engine swap.

## Verification

Run the automated Windows checks:

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --locked engines_encode_and_refresh_playlist -- --ignored --nocapture
```

To verify managed tool downloads into an isolated directory:

```powershell
$env:LOCALAPPDATA = Join-Path (Get-Location) '.local/managed-test'
cargo test --locked installs_and_rechecks_managed_packages -- --ignored --nocapture
```

For the one-click PATH release check, start the portable EXE in a fresh Windows account on a machine without downloader tools. Confirm that `where.exe yt-dlp`, `where.exe ffmpeg`, and `where.exe ffprobe` find nothing before setup. Click **Tools → Set up and add to Windows PATH** once. Check that User PATH gained two folders, then open Command Prompt from Start and run the same three lookups and their version commands. FFmpeg and FFprobe should resolve to the same folder.

For site verification, build and preview from `site/` using [BUILD.md](BUILD.md). Test 390×844 phone, 768×1024 tablet portrait, 1024×768 tablet landscape, and 1440×900 desktop. Keep the four native WebP screenshots at the same dimensions and update the declared image size and preview ratio together when recapturing them. Hide local directory names in the Tools screenshot.
