# Third-party projects & credits

YT Rust Downloader is created and maintained by [Biraj Sarkar](https://github.com/Biraj2004) under the [MIT License](../LICENSE).

## Runtime engines

Runtime tools installed by the user or via the **Tools** tab include [yt-dlp](https://github.com/yt-dlp/yt-dlp/blob/master/LICENSE), [FFmpeg and FFprobe](https://ffmpeg.org/legal.html) (managed Windows x64 builds by [Gyan Doshi](https://www.gyan.dev/ffmpeg/builds/)), and [Deno](https://github.com/denoland/deno/blob/main/LICENSE.md) or [Node.js](https://github.com/nodejs/node/blob/main/LICENSE). FFmpeg licensing terms depend on the chosen external build.

## Direct Rust & Windows dependencies

The desktop binary links [egui / eframe](https://github.com/emilk/egui) (by Emil Ernerfeldt), [image](https://github.com/image-rs/image), [raw-window-handle](https://github.com/rust-windowing/raw-window-handle), [Serde and serde_json](https://serde.rs/), [rust-url](https://github.com/servo/rust-url), [tempfile](https://github.com/Stebalien/tempfile), [windows-rs](https://github.com/microsoft/windows-rs), and `windows-sys`. Exact resolved versions and transitive crates are pinned in `Cargo.lock` and bundled in the release license notice.

## Packaging, website & reference projects

- [Inno Setup](https://jrsoftware.org/inno-setup/) (by Jordan Russell) builds the optional per-user Windows installer and native `unins000.exe`.
- The in-app updater checks the project's GitHub Releases and verifies the downloaded EXE using the release digest or its companion `.sha256` file. Both Windows builds use the same update source.
- The marketing website in `site/` uses [React](https://react.dev/), [Tailwind CSS v4](https://tailwindcss.com/), [Motion](https://motion.dev/), [Phosphor Icons](https://phosphoricons.com/), and [Fontsource](https://fontsource.org/).
- The screenshot transition uses Motion and takes inspiration from [React Bits Fade Content](https://reactbits.dev/animations/fade-content).
- Reference projects that inspired the architecture and workflow: [ytm-rs](https://github.com/grapedjuice/ytm-rs) by `grapedjuice`, [Seal](https://github.com/JunkFood02/Seal) by `JunkFood02`, and [simple-ytmusic-downloader](https://github.com/Biraj2004/simple-ytmusic-downloader) by Biraj Sarkar. Each upstream repository retains its own license.
