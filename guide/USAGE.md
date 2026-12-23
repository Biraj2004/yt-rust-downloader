# User guide

## Which download to choose

Both Windows x64 release files run the same application, and both store your settings (`C:\Users\<Username>\AppData\Local\YT Rust Downloader\settings.json`), playlist registry/staging (`C:\Users\<Username>\AppData\Local\YT Rust Downloader\`), and any app-managed media engines (`C:\Users\<Username>\AppData\Local\YT Rust Downloader\engines\`) in your Windows user profile (`%LOCALAPPDATA%\YT Rust Downloader\`). Downloaded Music and Video files default to `C:\Users\<Username>\Downloads\` until you choose custom destination folders:

- **Per-user Installer (`yt-rust-downloader-<version>-windows-x64-setup.exe`) — Recommended for long-term daily use**: Displays the full destination path during setup and installs into `C:\Users\<Username>\AppData\Local\Programs\YT Rust Downloader\` (`%LOCALAPPDATA%\Programs\YT Rust Downloader\`) without administrator privileges. Keeping this default installation location is strongly recommended for compatibility with in-app auto-updates and companion tool scripts. It adds a Start Menu shortcut (and optional Desktop and Uninstall shortcuts), includes a native `unins000.exe` uninstaller with the app icon, registers in Windows **Installed apps**, and updates cleanly in place at that same path when you run a newer setup file or use auto-update.
- **Portable / Direct EXE (`yt-rust-downloader-<version>-windows-x64.exe`) — Best for no-install or on-the-go use**: Runs directly from any folder (`Downloads`, a tools folder, or a removable drive) with no installation, no shortcuts, and no Windows **Installed apps** entry. To update it, use the built-in updater or replace the `.exe` with the newer version.

## App updates

The app checks [GitHub Releases](https://github.com/Biraj2004/yt-rust-downloader/releases) at startup (and on demand via **About → Check for updates**). When a newer version is available:

- **Installed app**: Click **Install update** to download and verify the installer. The app closes and launches setup silently to update the existing installation folder in place (default: `C:\Users\<Username>\AppData\Local\Programs\YT Rust Downloader\`). Your settings and data in `C:\Users\<Username>\AppData\Local\YT Rust Downloader\` remain untouched.
- **Portable EXE**: Click **Update portable EXE** in About or **Update EXE** on the banner. The app verifies and launches the new executable, then attempts to remove the previous copy. The app folder must be writable. If it is not, download the release manually or use the installer.

## First run

Open the installed app from the Start Menu (or run the portable Windows x64 executable directly). On first launch, the window opens centered on the display under your pointer (`1008 × 560` logical points, or fitted to smaller screens). You can expand the window up to the usable monitor work area without shrinking below the default size. Subsequent launches restore your last normal size and position.

Select **Music** or **Video** in the sidebar. Pick **Single** or **Playlist**, paste a public YouTube or YouTube Music link, and choose where to save files. Each tab remembers its own destination folder and displays a live summary of existing media files and total size in that folder.

## Download options

| Mode | Choices |
| --- | --- |
| **Music** | Always extracts **best MP3 quality (`--audio-quality 0` / VBR 0)**. Choose `Title – Artist` or `Title only` naming. **Embed tags and square cover art** is on by default. |
| **Video format** | **MKV** (broader codec compatibility) or **MP4** |
| **Video resolution** | Up to 720p, 1080p, 4K, or best available |
| **Video codec** | **Auto** (fast stream copy) or **H.265** (FFmpeg encode, takes longer) |
| **Video options** | **Embed metadata** (title, chapters, thumbnail, **checked by default**); **Embed subtitles** (human-authored captions, **unchecked by default**) |

Music embeds the artwork supplied by yt-dlp as a square JPEG front cover. When yt-dlp only returns a rectangular thumbnail, the app crops the center. Video uses the standard YouTube thumbnail and preserves its framing. Artwork is omitted when the source provides none.

Saved media filenames contain the title and, for the music artist preset, the artist when available. Video IDs are omitted from filenames. If two different items have the same output name, the app keeps both by adding a number such as `Song (2).mp3`. Existing files are not overwritten.

Press **Enter** inside the link field or click the primary **Download** button to begin. A watch link containing both a video and a playlist ID downloads the video in **Single** mode and the playlist in **Playlist** mode.

## Progress, playlists & folder sizes

- **Single downloads** show real-time track percentage, transferred bytes (`MiB / MiB`), and speed, then report the exact saved count and total bytes saved (`1 file saved (5.2 MiB)`).
- **Large playlists (e.g. 150+ songs)** display dual progress without clutter: the active item badge (`Item 51 / 150`), the current track progress bar, and a compact overall playlist progress bar underneath showing overall completion and items handled.
- **Smart playlist refresh & clean folders**: New playlist folders use the clean playlist title. If that name is already taken, the app adds a number such as `(2)`. Playlist identities, Windows File IDs (so renamed folders still match), track history (`registry.log`), locks (`locks/`), and temporary staging (`work/`) are all kept in `%LOCALAPPDATA%\YT Rust Downloader` on your C: drive so your Music and Video folders stay 100% media-only. Legacy `.yt-rust-playlist` and `.yt-rust-archive` files migrate automatically when reused. Before downloading, the app checks the registry against non-empty files on disk and builds a temporary skip archive so deleted files can be re-downloaded.
- Click **Open folder** when finished to open Windows Explorer directly at the saved folder.
- **Temporary files**: Successful runs remove the Local AppData staging directory for that folder. Failed or cancelled runs retain partial files inside `%LOCALAPPDATA%\YT Rust Downloader\work\` for resuming without cluttering your media folders.
- **Registry health**: View live tracked item/playlist counts and registry log size anytime under **About → Local registry & staging**.

## Download tools

The app checks Windows machine and user PATH at startup, on **Recheck PATH**, and before downloads.

- **Set up missing tools**: Downloads SHA-256 verified Windows x64 builds of `yt-dlp`, `FFmpeg` + `FFprobe`, and `Deno` over HTTPS into `%LOCALAPPDATA%\YT Rust Downloader\engines`.
- **Set up and add to Windows PATH** installs missing tools and adds the yt-dlp and FFmpeg/FFprobe folders to your Windows User PATH in one click. If the tools are ready, select **Add to Windows PATH**. Open a new terminal and run `where.exe yt-dlp`, `where.exe ffmpeg`, and `where.exe ffprobe` to see which copies it uses. System PATH takes precedence when it already contains another version.
- **Check for update** refreshes an app-managed copy from its publisher. Update system-managed tools with their original installer or package manager, then select **Recheck PATH**.
- Updating an app-managed copy refreshes its registered User PATH folder. Deno remains available to the app through its own settings. To remove a registration, remove the corresponding folder from your Windows User PATH.
- **Locate…** / **Use Windows PATH**: Point any binary to a custom `.exe` or restore automatic PATH discovery. Right-click any detected path to copy it.

## Security & privacy

- **URL & process safety**: Only `http`/`https` links for `youtube.com`, `www.youtube.com`, `music.youtube.com`, `m.youtube.com`, and `youtu.be` (without embedded credentials or custom ports) are accepted. Engine processes run with `--ignore-config --no-plugin-dirs` inside a Windows Job Object that terminates the full child tree on **Cancel** or exit.
- **Zero telemetry**: Preferences stay in `%LOCALAPPDATA%\YT Rust Downloader\settings.json`. No accounts, analytics, or background services.
