# Build and package on Windows

Install Rust stable (1.89 or newer) with the x64 MSVC toolchain. Install Visual Studio Build Tools with **Desktop development with C++** and the Windows SDK. The x64 GNU target is also supported with matching x64 MinGW binutils and the resource compiler on PATH.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked
```

## Portable release

```powershell
pwsh -File packaging/package.ps1 -Portable
```

This writes a versioned Windows x64 EXE, SHA-256 checksum, and dependency license notice under the root `executables/` folder. The executable starts directly from any writable or read-only location. Downloaded tools and preferences use Windows Local AppData. The portable EXE is unsigned. For subsequent updates, increment the patch version in `Cargo.toml` and regenerate `Cargo.lock` before building.

The optional per-user Inno Setup package is built by running the script without `-Portable`. Set `-Compiler C:\path\to\ISCC.exe` if the compiler is outside standard install folders. Setup files go to `dist/`.

## Release checklist

1. Run the automated checks and the native smoke tests in [HANDOFF.md](HANDOFF.md).
2. Verify the portable EXE on a clean Windows x64 test profile and a system with engines on PATH.
3. Attach the portable executable, SHA-256 and dependency notice to the matching GitHub Release. The manually run Windows workflow produces a portable artifact.
4. Enable GitHub Pages with GitHub Actions as the source and run **Publish website**. Its deploy artifact comes from `docs/`.

The SVG is the icon source. Update the matching vector geometry in `packaging/generate-icon.ps1` when the mark changes. Run it to generate the PNG and multiresolution ICO. The Windows shell uses the ICO and the running interface uses the PNG.

## GitHub Pages website

The React source is in `site/`. The build writes HTML and bundles to `docs/`, alongside the shared app icon and screenshots. Use Node.js 22 or later.

```powershell
npm --prefix site ci
npm --prefix site run dev
npm --prefix site run build
npm --prefix site run preview
```

Test the production preview at mobile, tablet portrait, tablet landscape, and desktop widths. Switch screenshot tabs with touch and keyboard and check that the gallery and sections below it keep their positions. In fullscreen, check fit, actual-size panning, navigation, and close via the toolbar, Escape, and the area around the screenshot. Closing should return focus to the fullscreen button and preserve scroll position. Open the site from the repository subpath to check asset URLs.
