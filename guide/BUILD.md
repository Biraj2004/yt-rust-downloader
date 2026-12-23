# Build and package on Windows

Install Rust stable (1.89 or newer) with the x64 MSVC toolchain. Install Visual Studio Build Tools with **Desktop development with C++** and the Windows SDK. The x64 GNU target is also supported with matching x64 MinGW binutils and the resource compiler on PATH.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked
```

## Packaging releases (Portable EXE & Installer)

```powershell
pwsh -File packaging/package.ps1 -Portable
```

This writes the standalone direct-run Windows x64 executable (`yt-rust-downloader-<version>-windows-x64.exe`), its `.sha256` checksum, and the third-party license notice under `executables/`. It runs directly from any writable or read-only location without installation. Both the portable EXE and the installed app store downloaded tools and preferences in Windows Local AppData (`%LOCALAPPDATA%\YT Rust Downloader`). The binaries are unsigned, and local packages use the version in `Cargo.toml`.

To build the optional per-user Inno Setup installer (`dist/yt-rust-downloader-<version>-windows-x64-setup.exe`), run the script without `-Portable`. Set `-Compiler C:\path\to\ISCC.exe` if Inno Setup is outside standard install folders. The installer always displays the full destination path (`DisableDirPage=no`, `AlwaysShowDirOnReadyPage=yes`) and defaults to `C:\Users\<Username>\AppData\Local\Programs\YT Rust Downloader\` (`%LOCALAPPDATA%\Programs\YT Rust Downloader\`), adds Start Menu (and optional Desktop) shortcuts, and registers an uninstaller (`unins000.exe`) in Windows **Installed apps** that in-app auto-updates reuse automatically.

## Automated releases

Push native changes under `src/` or `packaging/`, or changes to `Cargo.toml`, `Cargo.lock`, or `build.rs`, to `main`. The **Release Windows app** workflow uses the Cargo version for the first release and increments the patch from the latest stable tag for subsequent releases. A higher version explicitly set in Cargo becomes the minimum. Markdown-only and website-only pushes do not start this workflow.

The workflow checks formatting, runs Clippy and tests, then builds the installer and portable EXE. It uses native commit summaries for the release notes and uploads both executables, their SHA-256 files, and the dependency license notice to a draft. It publishes the draft once it verifies the assets. When the resolved version differs from the source commit, the release tag points to a version-only commit so its source archive and built app agree. The workflow does not write a version bump to `main`.

To verify packaging without publishing, manually run **Release Windows app** on `main` and leave **Publish the verified build to GitHub Releases** off. The packaged files will be available in the run's artifacts. Use the [native smoke checks](HANDOFF.md) for interactive Windows verification.

The release tag contains the resolved app version. The version in `Cargo.toml` on `main` may be older than the latest release because automatic patch increments are applied to the release build and tag. Download the matching portable or installer EXE and its checksum from [Releases](https://github.com/Biraj2004/yt-rust-downloader/releases/latest).

The SVG is the icon source. Update the matching vector geometry in `packaging/generate-icon.ps1` when the mark changes. Run it to generate the PNG and multiresolution ICO for the website, Windows shell, and running app. The in-app mark and window title bar use the PNG. The taskbar, Explorer, Start, and desktop shortcuts use the executable’s embedded ICO. If an existing taskbar pin still opens an older copy after upgrading, unpin that shortcut and pin the updated app.

## GitHub Pages website

The React source is in `site/`. The build writes HTML and bundles to `docs/`, alongside the shared app icon and screenshots. Use Node.js 22 or later. **Publish website** deploys `docs/` independently through GitHub Pages.

```powershell
npm --prefix site ci
npm --prefix site run dev
npm --prefix site run build
npm --prefix site run preview
```

Test the production preview at mobile, tablet portrait, tablet landscape, and desktop widths. Switch screenshot tabs with touch and keyboard and check that the gallery and sections below it keep their positions. Scroll through Features, Workflow, and Setup and check that the sticky preview follows the section. Check that short viewports keep the gallery inline. In fullscreen, check fit, actual-size panning, navigation, and close via the toolbar, Escape, and the area around the screenshot. Closing should return focus to the fullscreen button and preserve scroll position. Open the site from the repository subpath to check asset URLs.
