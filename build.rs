use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn resource_compiler() -> PathBuf {
    if let Some(sdk) = env::var_os("WindowsSdkVerBinPath") {
        let compiler = PathBuf::from(sdk).join("x64/rc.exe");
        if compiler.is_file() {
            return compiler;
        }
    }
    if let Some(base) = env::var_os("ProgramFiles(x86)") {
        let sdk = PathBuf::from(base).join("Windows Kits/10/bin");
        let compiler = fs::read_dir(sdk)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path().join("x64/rc.exe"))
            .filter(|candidate| candidate.is_file())
            .max();
        if let Some(compiler) = compiler {
            return compiler;
        }
    }
    PathBuf::from("rc.exe")
}

fn gnu_windres() -> PathBuf {
    let supports_x64 = |candidate: &Path| -> bool {
        Command::new(candidate)
            .arg("--help")
            .output()
            .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).contains("pe-x86-64"))
    };
    for candidate in [
        Path::new(r"C:\msys64\ucrt64\bin\windres.exe"),
        Path::new(r"C:\msys64\mingw64\bin\windres.exe"),
        Path::new("x86_64-w64-mingw32-windres.exe"),
        Path::new("windres.exe"),
    ] {
        if supports_x64(candidate) {
            return candidate.to_path_buf();
        }
    }
    PathBuf::from("windres.exe")
}

fn main() {
    println!("cargo:rerun-if-changed=docs/assets/icon.ico");
    println!("cargo:rerun-if-changed=packaging/app.rc");
    println!("cargo:rerun-if-changed=packaging/app.def");
    let target = env::var("TARGET").unwrap();
    assert!(
        target.starts_with("x86_64-pc-windows-"),
        "The app targets Windows x64."
    );
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source = Path::new("packaging/app.rc");
    let (mut compiler, output) = if target.ends_with("msvc") {
        let output = dir.join("app.res");
        let mut compiler = Command::new(resource_compiler());
        compiler.arg("/nologo").arg("/fo").arg(&output).arg(source);
        (compiler, output)
    } else {
        let output = dir.join("app-resource.o");
        let windres = gnu_windres();
        let mut compiler = Command::new(&windres);
        if let Some(bin_dir) = windres.parent().filter(|p| !p.as_os_str().is_empty()) {
            let current = env::var_os("PATH").unwrap_or_default();
            if let Ok(joined) = env::join_paths(
                std::iter::once(bin_dir.to_path_buf()).chain(env::split_paths(&current)),
            ) {
                compiler.env("PATH", joined);
            }
        }
        compiler
            .args(["--target=pe-x86-64", "--output-format=coff", "-i"])
            .arg(source)
            .arg("-o")
            .arg(&output);
        (compiler, output)
    };
    let status = compiler
        .status()
        .expect("Install a Windows SDK or a 64-bit MinGW resource compiler.");
    assert!(
        status.success(),
        "Could not compile the Windows icon resource."
    );
    println!(
        "cargo:rustc-link-arg-bin=yt-rust-downloader={}",
        output.display()
    );
    if target.ends_with("msvc") {
        println!("cargo:rustc-link-arg-bin=yt-rust-downloader=/EXPORT:RTSSHooksCompatibility,DATA");
    } else {
        let def = Path::new("packaging/app.def")
            .canonicalize()
            .expect("packaging/app.def");
        let def_str = def.to_string_lossy();
        let clean_def = def_str.strip_prefix(r"\\?\").unwrap_or(&def_str);
        println!("cargo:rustc-link-arg-bin=yt-rust-downloader={clean_def}");
    }
}
