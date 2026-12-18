<p align="center">
  <img src="docs/assets/icon.svg" width="90" height="90" alt="YT Rust Downloader logo">
</p>
<h1 align="center">YT Rust Downloader</h1>
<p align="center">A native Windows app for saving YouTube music and video.</p>
<p align="center">
  <a href="https://github.com/Biraj2004/yt-rust-downloader/releases">Releases</a> ·
  <a href="guide/USAGE.md">User guide</a> ·
  <a href="guide/BUILD.md">Build from source</a> ·
  <a href="LICENSE">MIT</a>
</p>

## Download

1. Run the Windows x64 setup executable. Windows 10 or 11 is required.
2. Open **YT Rust Downloader**. Select **Locate…** in the tools panel for any executable the app cannot find. See the [tool setup guide](guide/USAGE.md#download-tools).
3. Choose **Music** or **Video**, then **Single** or **Playlist**. Paste a link, choose a destination and start the download.

| Mode | Output | Options |
| --- | --- | --- |
| Music | MP3 with tags and cover art when available | Title or title and artist |
| Video | MKV with metadata and available chapters | Up to 720p, up to 1080p, or best available |

Playlist downloads create a titled folder with the playlist ID. Download the same link to the same destination later to add new entries. Existing media is matched by YouTube ID and type. Interrupted transfers can resume when yt-dlp supports resuming the stream.

The desktop UI uses egui with OpenGL. One worker runs one download job at a time. Progress is streamed to the UI and media stays on disk throughout processing. See the [implementation and verification notes](guide/HANDOFF.md).

## Credits

- [ytm-rs](https://github.com/grapedjuice/ytm-rs) by grapedjuice inspired the native Rust/egui architecture and dark theme.
- [Seal](https://github.com/JunkFood02/Seal) by JunkFood02 inspired the focused audio and video controls and visible playlist progress.
- [simple-ytmusic-downloader](https://github.com/Biraj2004/simple-ytmusic-downloader) by Biraj2004 informed the playlist, tagging and dependency setup workflows.
- [yt-dlp](https://github.com/yt-dlp/yt-dlp) handles retrieval. [FFmpeg and FFprobe](https://ffmpeg.org/) handle inspection, conversion and remuxing. Follow their respective licenses when redistributing them.
- [egui and eframe](https://github.com/emilk/egui) provide the desktop interface. [Inno Setup](https://jrsoftware.org/inno-setup/) builds the Windows installer.

See [dependency licenses](guide/THIRD_PARTY.md).
