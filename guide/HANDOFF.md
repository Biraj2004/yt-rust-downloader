# Project handoff

YT Rust Downloader is a Windows x64 desktop app. It accepts public YouTube and YouTube Music links and saves individual items or playlists as MP3, MKV or MP4. The portable EXE runs directly and leaves engines independently updatable. The optional installer runs per user.

![Download flow](flows.svg)

## Source map

| File | Responsibility |
| --- | --- |
| `src/main.rs`, `src/ui.rs` | Window and taskbar identity, theme, form, tool setup and status |
| `src/dialog.rs`, `src/settings.rs` | Windows file and folder dialogs, Downloads known folder and local preferences |
| `src/request.rs` | URL and ID validation, media options and canonical request |
| `src/tools.rs`, `src/managed.rs` | PATH resolution, executable checks, verified managed installs and updates |
| `src/video.rs`, `src/placement.rs` | Video presets and Windows monitor work-area restoration |
| `src/download.rs`, `src/process.rs` | Download worker, streamed progress, cancellation and Windows Job Object ownership |
| `src/storage.rs` | Destination locks, stable playlist folder lookup and archive reconstruction |
| `packaging/`, `build.rs` | Icon resources, Inno Setup project and installer script |
| `docs/`, `.github/workflows/` | Public Pages site, Windows checks and artifact builds |

## Design decisions

- **Keep the desktop process small.** The UI has no embedded browser. Egui redraws on interaction and worker events. The app runs one download at a time, limits yt-dlp to one concurrent fragment, requests lazy playlist traversal, and caps the size of each progress line.
- **Use the engine's native download flow.** The app delegates networking, stream selection and post-processing to yt-dlp and FFmpeg through argument arrays. Each engine command ignores yt-dlp user configuration and plugins. MP3 is encoded once. Video copies streams by default. H.265 intentionally encodes through FFmpeg using an intermediate container distinct from the destination. Engine versions may change independently of the app.
- **Scope the disk state to the destination.** One nonblocking lock protects playlist resolution at the selected root and a second lock protects the playlist directory when it differs from that root. Playlist titles can change without moving existing media. Nonempty files with an ID suffix are the identity record. A temporary archive is recreated for each run from the selected media type. FFmpeg work and resumable fragments remain under `.yt-rust-work` until publish.
- **Keep process ownership explicit.** The app closes a Job Object on cancellation, shutdown or worker exit. Version probes and download commands have separate job scopes. The only unsafe code is the Windows API boundary.
- **Keep preferences local.** Settings live in the user's local application-data directory. Logs are bounded in memory. There is no account setup or application telemetry.
- **Ship a portable EXE.** The app opens directly and bootstraps tools into local app data when needed. The optional installer registers the same binary per user. Inno Setup supports native registration, Start menu shortcuts, optional desktop shortcuts and uninstall. The app and setup embed their icons. Setup includes a third-party notice generated from Cargo's resolved dependency metadata.

## Verification

Run the Windows checks in [BUILD.md](BUILD.md). To exercise the real media engines with generated fixtures, run the ignored integration test from a machine with the tools installed.

```powershell
cargo test --locked engines_encode_and_refresh_playlist -- --ignored --nocapture
```

The integration test covers local encoding/remuxing, MP3 artist naming, FFprobe inspection, synthetic playlists that grow, and archive skips. It exercises a controlled media fixture. Live YouTube extraction separately depends on current upstream availability.

For a manual release check, use a writable test directory and a public link you are allowed to download.

1. Install into a temporary test location. Check the Start menu shortcut, app title, window icon and Windows uninstall entry.
2. Open the tools panel and verify the executable paths. Pick custom paths for a tool outside PATH and confirm that Auto-detect restores discovery.
3. Verify Music and Video controls, keyboard focus, native file and folder dialogs, and output location persistence after restart.
4. Download a single audio item and a single video. Check extension and playability. Start another job and cancel it, then retry in the same destination.
5. Download a small playlist twice. Confirm the same folder is used and the second run reports skips. Add one item to the source playlist if you control it and rerun. Check that only the added item is saved.
6. Uninstall from Windows and check that the app registration and shortcut are removed. Verify the downloaded media and preferences remain available.

## Local build notes

The local GNU Rust host used a workspace-local x64 toolchain for binutils and Rust's bundled GNU linker driver. A 32-bit MinGW install on PATH caused import-library generation to fail. The repository's Windows workflow uses the MSVC Rust target and Windows SDK resource compiler. The local tools, build output, installer, test media and user-specific settings live in ignored directories. Keep those and any source links or credentials out of commits.

## Managed engine updates

A verified publisher package is staged in the engine directory and its binaries are probed before publishing an atomic current-version pointer. Windows PATH and externally installed binaries are outside the update transaction. The test below requires an isolated local-app-data directory and downloads official Windows x64 assets. Keep the app’s usual local-app-data profile out of test runs.

~~~powershell
$env:LOCALAPPDATA = Join-Path (Get-Location) '.local/managed-test'
cargo test --locked installs_and_rechecks_managed_packages -- --ignored --nocapture
~~~