# Build and package on Windows

Install Rust stable (1.89 or newer) with the x64 MSVC toolchain. Install Visual Studio Build Tools with **Desktop development with C++** and the Windows SDK. The x64 GNU Rust target is also supported with matching x64 MinGW binutils and resource compiler on PATH.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked
```

Install [Inno Setup](https://jrsoftware.org/inno-setup/downloads), then create the release installer.

```powershell
pwsh -File packaging/package.ps1
```

Pass `-Compiler C:\path\to\ISCC.exe` if automatic discovery fails. Setup and its SHA-256 checksum are written to `dist/`. The installer runs per user, creates a Start menu entry and offers a desktop shortcut. It ships the app and its license. Engine binaries are installed separately. The local setup is unsigned.

## Release checklist

1. Update the application version in `Cargo.toml` and regenerate the lockfile. Run the checks above.
2. Run the Windows smoke test in [HANDOFF.md](HANDOFF.md). Verify install, uninstall and reinstall with the release build.
3. Verify the published installer hash and attach the installer and its checksum to the matching GitHub Release. The Windows workflow builds an artifact when run from GitHub Actions.
4. In repository settings enable GitHub Pages with GitHub Actions as the source, then run **Publish website**. The workflow uploads only `docs/`.

The SVG is the icon source. If the mark changes, update the matching vector geometry in `packaging/generate-icon.ps1` and regenerate the PNG and multiresolution ICO. The PE resource uses the ICO and the running window uses the PNG.
