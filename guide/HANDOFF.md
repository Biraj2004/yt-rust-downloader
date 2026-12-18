# Project handoff

YT Rust Downloader is a native Windows x64 desktop app built in Rust (`egui`/`eframe` + Win32 APIs). It accepts public YouTube and YouTube Music links and saves single items or playlists as best-quality MP3 (VBR 0), MKV, or MP4.

![Download flow](flows.svg)

## Source map

| File | Responsibility |
| --- | --- |
| `src/main.rs`, `build.rs`, `packaging/app.def` | Window/taskbar AppUserModelID, embedded icon resource, and `RTSSHooksCompatibility = 0` PE export |
| `src/ui.rs`, `src/ui/design.rs` | Theme tokens, `16×16` vector icons, navigation rail, Music/Video/Tools/About views, dual playlist progress, solid scrollbars |
| `src/dialog.rs`, `src/settings.rs` | Native COM file/folder dialogs, path prefix cleanup (`clean_path`), Downloads folder lookup, local JSON settings |
| `src/request.rs` | Strict YouTube URL & ID validation, naming/metadata flags, canonical `Request` |
| `src/tools.rs`, `src/managed.rs` | PATH discovery, executable version checks, HTTPS + SHA-256 verified managed tool installs |
| `src/video.rs`, `src/placement.rs` | Video presets, metadata/subtitle flags, DPI-aware monitor centering & min/max resize limits |
| `src/download.rs`, `src/process.rs` | Single-worker engine runner, per-item & playlist progress parser, byte tracking, Windows Job Object ownership |
| `src/storage.rs` | Exclusive directory locks, playlist folder lookup, archive reconstruction, fast `folder_stats` & `format_bytes` |
| `site/`, `docs/` | Vite + React + Tailwind CSS v4 + Motion marketing website compiled into static `docs/` for GitHub Pages |
| `packaging/`, `.github/workflows/` | Icon generator (`generate-icon.ps1`), Inno Setup installer, Windows CI & Pages deploy |

## Design & resource decisions

- **Zero Electron / WebView2 overhead**: Event-driven `egui` renders via `glow`, repainting only on user input and worker notifications (~4.49 MB portable EXE, ~29 MiB private memory / ~61 MiB working set idle, `0%` idle CPU, ~293 ms startup on Windows x64).
- **RTSS overlay suppression**: `src/main.rs` exports `RTSSHooksCompatibility = 0` via `packaging/app.def` (GNU) and `/EXPORT:RTSSHooksCompatibility,DATA` (MSVC) so RivaTuner Statistics Server skips OpenGL overlay injection.
- **Per-item + playlist progress without overhead**: `yt-dlp` streams `YR_ITEM %(playlist_index)s %(n_entries,playlist_count)s %(title)j`, `YR_PROGRESS` (percentage, speed, downloaded/total bytes), and `YR_SAVED %(filepath)j` inside the single lazy-playlist run—zero extra network queries and bounded string buffers in memory.
- **Non-blocking folder metrics**: `storage::folder_stats` performs a shallow single-directory scan of non-empty media files on a background thread at startup, destination change, and download completion.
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
