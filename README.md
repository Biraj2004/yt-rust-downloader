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

## Run on Windows

Open the portable Windows x64 EXE. If a tool is missing, open **Tools** and select **Set up missing tools**. If everything is already installed, the app uses Windows PATH by default.

| Mode | Output | Options |
| --- | --- | --- |
| Music | MP3 | Single or playlist, title or title and artist |
| Video | MKV or MP4 | Single or playlist, 720p to 4K or best available, Auto or H.265, optional captions |

The app embeds available metadata and artwork, plus chapters for video. Playlist folders are keyed by the YouTube playlist ID, so rerunning a playlist adds new entries and skips files already on disk. Interrupted transfers can resume when yt-dlp supports resuming the stream.

The UI uses Rust and egui. One worker handles one download at a time, streaming compact status updates to the UI while keeping media on disk. See [implementation and verification notes](guide/HANDOFF.md).

## Credits

- [Biraj Sarkar](https://github.com/Biraj2004) develops and maintains the app. His [earlier downloader](https://github.com/Biraj2004/simple-ytmusic-downloader) and FFmpeg setup script informed the playlist and Windows tool workflows.
- [ytm-rs](https://github.com/grapedjuice/ytm-rs) by grapedjuice inspired the native Rust and egui architecture and visual treatment.
- [Seal](https://github.com/JunkFood02/Seal) by JunkFood02 inspired the focused media workflow.
- [yt-dlp](https://github.com/yt-dlp/yt-dlp) handles retrieval. [FFmpeg and FFprobe](https://ffmpeg.org/) inspect, encode, and remux media. [Gyan Doshi](https://www.gyan.dev/ffmpeg/builds/) provides the managed Windows FFmpeg build.
- [Deno](https://github.com/denoland/deno) supports YouTube JavaScript extraction. [egui and eframe](https://github.com/emilk/egui) provide the desktop interface. [Inno Setup](https://jrsoftware.org/inno-setup/) builds the optional installer.

See [dependency licenses](guide/THIRD_PARTY.md).
