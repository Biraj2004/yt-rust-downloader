use std::{
    fs,
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

use eframe::egui::Context;

use crate::{
    process::Job,
    request::{Media, Naming, Request},
    storage,
    tools::{Overrides, Tools},
};

#[derive(Clone, Default)]
pub struct Progress {
    pub phase: &'static str,
    pub title: String,
    pub percent: Option<f32>,
    pub speed: String,
    pub added: usize,
    pub skipped: usize,
    pub failed: usize,
    pub diagnostic: String,
    pub directory: Option<PathBuf>,
    pub finished: bool,
    pub error: bool,
}

pub struct Download {
    pub progress: Arc<Mutex<Progress>>,
    pub cancel: Arc<AtomicBool>,
}

impl Download {
    pub fn start(request: Request, overrides: Overrides, ctx: Context) -> Self {
        let progress = Arc::new(Mutex::new(Progress {
            phase: "Checking download tools",
            ..Progress::default()
        }));
        let cancel = Arc::new(AtomicBool::new(false));
        let state = Self {
            progress: Arc::clone(&progress),
            cancel: Arc::clone(&cancel),
        };
        thread::spawn(move || {
            let tools = Tools::detect(&overrides);
            let result = if tools.ready() {
                execute(&request, &tools, &cancel, &progress, &ctx)
            } else {
                Err(io::Error::other(
                    "A download tool is missing or failed its version check. Open Tools to fix it.",
                ))
            };
            let mut state = progress.lock().unwrap();
            state.finished = true;
            state.percent = None;
            state.speed.clear();
            if cancel.load(Ordering::Relaxed) {
                state.phase = "Cancelled";
            } else if let Err(error) = result {
                state.phase = if state.added > 0 {
                    "Finished with errors"
                } else {
                    "Download failed"
                };
                state.error = true;
                if state.diagnostic.is_empty() {
                    state.diagnostic = error.to_string();
                }
            } else {
                state.phase = if state.added == 0 && state.skipped != 0 {
                    "Already up to date"
                } else {
                    "Download complete"
                };
            }
            ctx.request_repaint();
        });
        state
    }

    pub fn snapshot(&self) -> Progress {
        self.progress.lock().unwrap().clone()
    }
}

impl Drop for Download {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

fn output_template(media: Media, naming: Naming) -> &'static str {
    match (media, naming) {
        (Media::Music, Naming::TitleArtist) => "%(title).100B%(artist& - {}|).65B [%(id)s].%(ext)s",
        _ => "%(title).165B [%(id)s].%(ext)s",
    }
}

fn download_command(request: &Request, tools: &Tools, dest: &Path, archive: &Path) -> Command {
    let mut cmd = tools.downloader();
    // Absolute output paths come through --paths; a title is always a single component.
    cmd.args([
        "--no-quiet",
        "--progress",
        "--newline",
        "--no-colors",
        "--progress-delta",
        "0.2",
        "--no-overwrites",
        "--windows-filenames",
        "--continue",
        "--part",
        "--no-abort-on-error",
        "--retries",
        "3",
        "--fragment-retries",
        "3",
        "--lazy-playlist",
        "--concurrent-fragments",
        "1",
        "--embed-metadata",
        "--no-embed-info-json",
        "--print",
        "before_dl:YR_TITLE %(title)j",
        "--print",
        "after_move:YR_SAVED %(id)s",
        "--progress-template",
        "download:YR_PROGRESS %(progress._percent_str)j %(progress._speed_str)j",
        "--progress-template",
        "postprocess:YR_PROCESS",
        if request.source.playlist {
            "--yes-playlist"
        } else {
            "--no-playlist"
        },
    ]);
    cmd.arg("--paths")
        .arg(dest)
        .arg("--paths")
        .arg(format!("temp:{}", dest.join(".yt-rust-work").display()));
    // A relative archive path could be interpreted relative to the download directory.
    cmd.arg("--download-archive").arg(archive);
    cmd.args(["--output", output_template(request.media, request.naming)]);
    match request.media {
        Media::Music => {
            cmd.args([
                "--extract-audio",
                "--audio-format",
                "mp3",
                "--audio-quality",
                "0",
                "--embed-thumbnail",
            ]);
        }
        Media::Video => request.video.configure(&mut cmd),
    }
    cmd
}

fn execute(
    request: &Request,
    tools: &Tools,
    cancel: &AtomicBool,
    state: &Mutex<Progress>,
    ctx: &Context,
) -> io::Result<()> {
    let root = fs::canonicalize(&request.destination)
        .map_err(|error| io::Error::other(format!("Open the destination folder: {error}")))?;
    let _root_lock = storage::lock_directory(&root)?;

    let directory = if !request.source.playlist {
        root.clone()
    } else if let Some(path) = storage::playlist_folder(&root, &request.source.id)? {
        path
    } else {
        let mut cmd = tools.downloader();
        cmd.args([
            "--yes-playlist",
            "--flat-playlist",
            "--playlist-items",
            "1",
            "--print",
            "%(playlist_title)j",
            "--",
        ])
        .arg(&request.source.url);
        let title = Mutex::new(None);
        run(&mut cmd, cancel, |line, stderr| {
            if stderr {
                update(line, state, ctx);
            } else if let Ok(value) = serde_json::from_str::<String>(line)
                && value != "NA"
            {
                *title.lock().unwrap() = Some(value);
            }
        })?;
        let title = title.into_inner().unwrap().ok_or_else(|| {
            io::Error::other("The playlist is empty, unavailable, or has no readable title.")
        })?;
        storage::create_playlist_folder(&root, &title, &request.source.id)?
    };

    let _folder_lock = (directory != root)
        .then(|| storage::lock_directory(&directory))
        .transpose()?;
    let archive = storage::archive(&directory, request.extension())?;
    {
        let mut state = state.lock().unwrap();
        state.directory = Some(directory.clone());
        state.phase = "Checking source";
    }
    ctx.request_repaint();
    let mut cmd = download_command(request, tools, &directory, archive.path());
    cmd.arg("--").arg(&request.source.url);
    let result = run(&mut cmd, cancel, |line, _| update(line, state, ctx));
    // Remove the scratch directory only when empty so interrupted streams remain resumable.
    let _ = fs::remove_dir(directory.join(".yt-rust-work"));
    result?;
    let state = state.lock().unwrap();
    if state.failed > 0 {
        return Err(io::Error::other(
            "The downloader reported one or more errors.",
        ));
    }
    if state.added == 0 && state.skipped == 0 {
        return Err(io::Error::other("No downloadable media was found."));
    }
    Ok(())
}

fn update(line: &str, progress: &Mutex<Progress>, ctx: &Context) {
    let mut state = progress.lock().unwrap();
    if let Some(title) = line.strip_prefix("YR_TITLE ") {
        state.title = serde_json::from_str::<String>(title)
            .unwrap_or_default()
            .chars()
            .take(160)
            .collect();
        state.phase = "Downloading";
        state.percent = None;
        state.speed.clear();
    } else if line.starts_with("YR_SAVED ") {
        state.added += 1;
        state.percent = None;
        state.speed.clear();
        state.phase = "Checking next item";
    } else if let Some(parts) = line.strip_prefix("YR_PROGRESS ") {
        let mut deserializer = serde_json::Deserializer::from_str(parts).into_iter::<String>();
        let ratio = deserializer
            .next()
            .and_then(Result::ok)
            .and_then(|value| value.trim().trim_end_matches('%').parse::<f32>().ok());
        state.percent = ratio
            .filter(|value| value.is_finite())
            .map(|value| (value / 100.0).clamp(0.0, 1.0));
        state.speed = deserializer
            .next()
            .and_then(Result::ok)
            .filter(|value| value.trim() != "Unknown")
            .unwrap_or_default();
        state.phase = "Downloading";
    } else if line == "YR_PROCESS" {
        state.phase = "Processing media";
        state.percent = None;
        state.speed.clear();
    } else if line.contains("has already been recorded in the archive") {
        state.skipped += 1;
    } else if line.starts_with("ERROR:") {
        state.failed += 1;
        state.diagnostic = line.chars().take(600).collect();
    } else {
        return;
    }
    ctx.request_repaint();
}

fn run(cmd: &mut Command, cancel: &AtomicBool, line: impl Fn(&str, bool) + Sync) -> io::Result<()> {
    if cancel.load(Ordering::Relaxed) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
    }
    cmd.stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null());
    let job = Job::new()?;
    let mut child = job.spawn(cmd)?;
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    thread::scope(|scope| {
        fn drain(pipe: impl io::Read, stderr: bool, line: &impl Fn(&str, bool)) {
            let mut reader = BufReader::new(pipe);
            let mut bytes = Vec::with_capacity(4096);
            loop {
                bytes.clear();
                let count = io::Read::take(&mut reader, 16 * 1024).read_until(b'\n', &mut bytes);
                if !matches!(count, Ok(n) if n != 0) {
                    break;
                }
                if bytes.last() != Some(&b'\n') {
                    let _ = reader.skip_until(b'\n');
                }
                line(String::from_utf8_lossy(&bytes).trim_end(), stderr);
            }
        }

        scope.spawn(|| drain(stdout, false, &line));
        scope.spawn(|| drain(stderr, true, &line));
        let result = loop {
            if cancel.load(Ordering::Relaxed) {
                job.terminate();
                let _ = child.wait();
                break Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled"));
            }
            match child.try_wait() {
                Ok(Some(status)) if status.success() => break Ok(()),
                Ok(Some(status)) => {
                    break Err(io::Error::other(format!("yt-dlp exited with {status}.")));
                }
                Ok(None) => thread::sleep(Duration::from_millis(75)),
                Err(error) => break Err(error),
            }
        };
        drop(job);
        result
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_reports_progress_completion_and_archive_skips() {
        let progress = Mutex::new(Progress::default());
        let ctx = Context::default();
        update(r#"YR_TITLE "Night Train""#, &progress, &ctx);
        update(r#"YR_PROGRESS " 42.0%" " 1.25MiB/s""#, &progress, &ctx);
        assert_eq!(progress.lock().unwrap().percent, Some(0.42));
        update("YR_PROCESS", &progress, &ctx);
        update("YR_SAVED song123abcd", &progress, &ctx);
        update(
            "[download] existing has already been recorded in the archive",
            &progress,
            &ctx,
        );
        update("ERROR: This video is unavailable", &progress, &ctx);
        let report = progress.into_inner().unwrap();
        assert_eq!((report.added, report.skipped, report.failed), (1, 1, 1));
        assert_eq!(report.title, "Night Train");
        assert!(report.percent.is_none());
    }
}

#[cfg(test)]
mod engine_test;
