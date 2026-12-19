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
| `src/storage.rs` | Directory locks, playlist folder lookup, filename-to-ID archive index, skip archive reconstruction and folder statistics |
| `site/`, `docs/` | Vite + React + Tailwind CSS v4 + Motion marketing website compiled into static `docs/` for GitHub Pages |
| `packaging/`, `.github/workflows/` | Icon generator (`generate-icon.ps1`), Inno Setup installer, Windows CI & Pages deploy |

## Design & resource decisions

- **Desktop rendering.** Event-driven `egui` renders via `glow`. The v1.0.3 x64 EXE measured 4.27 MiB before external tools. On Windows 10 build 19045 it used 30.8 MiB of private memory and 69.7 MiB of working set 12 seconds after launch with no download running.
- **RTSS overlay suppression**: `src/main.rs` exports `RTSSHooksCompatibility = 0` via `packaging/app.def` (GNU) and `/EXPORT:RTSSHooksCompatibility,DATA` (MSVC) so RivaTuner Statistics Server skips OpenGL overlay injection.
- **Per-item + playlist progress without overhead**: `yt-dlp` streams `YR_ITEM %(playlist_index)s %(n_entries,playlist_count)s %(title)j`, `YR_PROGRESS` (percentage, speed, downloaded/total bytes), and `YR_SAVED %(id)j %(filepath)j` inside the single lazy-playlist run—zero extra network queries and bounded string buffers in memory.
- **Non-blocking folder metrics**: `storage::folder_stats` performs a shallow single-directory scan of non-empty media files on a background thread at startup, destination change, and download completion.
- **Playlist refresh**: `.yt-rust-playlist` stores the playlist ID inside a cleanly named folder. Legacy ID-suffixed folders are recognized and marked on reuse. `.yt-rust-archive` maps filenames to video IDs and is checked against non-empty files before building the skip archive. Successful playlist runs remove `.yt-rust-work`; interrupted runs preserve partials.
- **Output collisions**: yt-dlp stages each completed file with its video ID in `.yt-rust-work`. The app publishes it under a clean name, adding a numeric suffix when needed, and records the final filename in the archive. It uses a hard link when supported and copies on filesystems without hard links.
- **App updates**: Startup and manual checks query GitHub Releases. Installed updates launch setup. Portable updates require a writable directory and launch the replacement.
- **Explicit security boundaries**: Strict URL host/scheme/ID validation, `--` argument separator, `--ignore-config --no-plugin-dirs`, directory locks, `.yt-rust-work` staging, Job Object process-tree cleanup, and SHA-256 checksum validation before atomic engine swap.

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
