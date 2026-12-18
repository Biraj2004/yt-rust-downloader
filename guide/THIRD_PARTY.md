# Third-party projects

Runtime dependencies installed by the user include [yt-dlp](https://github.com/yt-dlp/yt-dlp/blob/master/LICENSE), [FFmpeg and FFprobe](https://ffmpeg.org/legal.html), and optionally [Deno](https://github.com/denoland/deno/blob/main/LICENSE.md) or [Node.js](https://github.com/nodejs/node/blob/main/LICENSE). FFmpeg terms depend on the chosen external build.

The direct Rust dependencies are [egui/eframe](https://github.com/emilk/egui), [image](https://github.com/image-rs/image), [Serde and serde_json](https://serde.rs/), [rust-url](https://github.com/servo/rust-url), [tempfile](https://github.com/Stebalien/tempfile), and [windows-sys](https://github.com/microsoft/windows-rs). The versions used in a build, including transitive dependencies, are recorded in `Cargo.lock`. Each crate retains its own license.

[Inno Setup](https://jrsoftware.org/inno-setup/) is used to build the installer. The reference projects credited in the README informed the app design and are independently licensed.
