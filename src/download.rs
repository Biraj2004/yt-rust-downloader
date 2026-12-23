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
    pub item_index: Option<usize>,
    pub item_total: Option<usize>,
    pub percent: Option<f32>,
    pub transferred: String,
    pub speed: String,
    pub added: usize,
    pub skipped: usize,
    pub failed: usize,
    pub saved_bytes: u64,
    pub diagnostic: String,
    pub directory: Option<PathBuf>,
    pub finished: bool,
    pub error: bool,
}

impl Progress {
    pub fn playlist_fraction(&self) -> Option<f32> {
        let total = self.item_total.filter(|&n| n > 0)?;
        let handled = (self.added + self.skipped + self.failed).min(total);
        if self.finished {
            return Some((handled as f32 / total as f32).clamp(0.0, 1.0));
        }
        let completed = self
            .item_index
            .map(|idx| idx.saturating_sub(1))
            .unwrap_or(handled)
            .max(handled)
            .min(total);
        let active = if completed >= total {
            0.0
        } else {
            self.percent.unwrap_or(0.0)
        };
        Some(((completed as f32 + active) / total as f32).clamp(0.0, 1.0))
    }
}

pub struct Download {
    pub media: Media,
    pub playlist: bool,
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
            media: request.media,
            playlist: request.source.playlist,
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
            finish(&mut state, cancel.load(Ordering::Relaxed), result);
            ctx.request_repaint();
        });
        state
    }

    pub fn snapshot(&self) -> Progress {
        self.progress.lock().unwrap().clone()
    }
}

fn finish(state: &mut Progress, cancelled: bool, result: io::Result<()>) {
    state.finished = true;
    state.percent = None;
    state.transferred.clear();
    state.speed.clear();
    if cancelled {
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

fn download_command(request: &Request, tools: &Tools, work: &Path, archive: &Path) -> Command {
    let mut cmd = tools.downloader();
    // Stage in Local AppData by ID so user media folders stay clean and equal titles cannot collide.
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
        "--no-embed-info-json",
        "--print",
        "before_dl:YR_ITEM %(playlist_index)s %(n_entries,playlist_count)s %(title)j",
        "--print",
        "after_move:YR_SAVED %(id)j %(filepath)j",
        "--progress-template",
        "download:YR_PROGRESS %(progress._percent_str)j %(progress._speed_str)j %(progress._downloaded_bytes_str)j %(progress._total_bytes_str,progress._total_bytes_estimate_str)j",
        "--progress-template",
        "postprocess:YR_PROCESS",
        if request.source.playlist {
            "--yes-playlist"
        } else {
            "--no-playlist"
        },
    ]);
    if request.metadata {
        cmd.arg("--embed-metadata");
    }
    cmd.arg("--paths")
        .arg(work)
        .arg("--paths")
        .arg(format!("temp:{}", work.display()));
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
            ]);
            if request.metadata {
                cmd.args([
                    "--embed-thumbnail",
                    "--postprocessor-args",
                    // The MP3 cover is the only video stream here. FFmpeg copies the audio.
                    r#"EmbedThumbnail+ffmpeg_o:-c:v mjpeg -q:v 2 -vf "crop='min(iw,ih)':'min(iw,ih)',setsar=1""#,
                ]);
            }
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
    let state_root = storage::state_root()?;
    let root = fs::canonicalize(&request.destination)
        .map_err(|error| io::Error::other(format!("Open the destination folder: {error}")))?;
    let _root_lock = storage::lock_directory_in(&state_root, &root)?;

    let directory = if !request.source.playlist {
        root.clone()
    } else if let Some(path) = storage::playlist_folder_in(&state_root, &root, &request.source.id)?
    {
        path
    } else {
        let mut cmd = tools.downloader();
        cmd.args([
            "--yes-playlist",
            "--flat-playlist",
            "--ignore-errors",
            "--playlist-items",
            "1",
            "--print",
            "%(playlist_title)j",
            "--",
        ])
        .arg(request.source_url().as_ref());
        let title = Mutex::new(None);
        run(&mut cmd, cancel, |line, stderr| {
            if stderr {
                update(line, state, ctx);
            } else if let Ok(value) = serde_json::from_str::<String>(line)
                && value != "NA"
                && title.lock().unwrap().is_none()
            {
                *title.lock().unwrap() = Some(value);
            }
        })?;
        let title = title.into_inner().unwrap().ok_or_else(|| {
            io::Error::other("The playlist is empty, unavailable, or has no readable title.")
        })?;
        storage::create_playlist_folder_in(&state_root, &root, &title, &request.source.id)?
    };

    let _folder_lock = (directory != root)
        .then(|| storage::lock_directory_in(&state_root, &directory))
        .transpose()?;
    if request.source.playlist {
        // Bind existing legacy or ID-suffixed folders in the C: registry without touching user files.
        storage::mark_playlist_in(&state_root, &directory, &request.source.id)?;
    }
    let archive = storage::archive_in(&state_root, &directory, request.extension())?;
    let work = storage::work_directory_in(&state_root, &directory);
    fs::create_dir_all(&work)?;
    {
        let mut state = state.lock().unwrap();
        state.directory = Some(directory.clone());
        state.phase = "Checking source";
    }
    ctx.request_repaint();
    let index = Mutex::new(storage::ArchiveIndex::load_in(&state_root, &directory)?);
    let mut cmd = download_command(request, tools, &work, archive.path());
    cmd.arg("--").arg(request.source_url().as_ref());
    let result = run(&mut cmd, cancel, |line, _| {
        process_line(line, &state_root, &directory, &index, state, ctx);
    });
    // Interrupted streams remain available in Local AppData for a later resume.
    storage::remove_empty_work_directory_in(&state_root, &directory);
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
    if !cancel.load(Ordering::Relaxed) {
        storage::clean_work_directory_in(&state_root, &directory).map_err(|error| {
            io::Error::other(format!(
                "Downloads finished, but temporary files could not be removed: {error}"
            ))
        })?;
    }
    Ok(())
}

fn clean_metric(raw: Option<String>) -> String {
    match raw {
        Some(val) => {
            let trimmed = val.trim();
            if trimmed.is_empty()
                || trimmed.eq_ignore_ascii_case("Unknown")
                || trimmed.eq_ignore_ascii_case("NA")
                || trimmed.eq_ignore_ascii_case("N/A")
            {
                String::new()
            } else {
                trimmed.to_owned()
            }
        }
        None => String::new(),
    }
}

fn parse_count(token: Option<&str>) -> Option<usize> {
    token
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|&count| count > 0)
}

fn parse_saved(rest: &str) -> (Option<String>, Option<String>) {
    let mut deserializer = serde_json::Deserializer::from_str(rest).into_iter::<String>();
    match (
        deserializer.next().and_then(Result::ok),
        deserializer.next().and_then(Result::ok),
    ) {
        (Some(id), Some(path)) => (Some(id), Some(path)),
        (Some(path), None) => (None, Some(path)),
        _ => (None, None),
    }
}

fn process_line(
    line: &str,
    state_root: &Path,
    destination: &Path,
    index: &Mutex<storage::ArchiveIndex>,
    progress: &Mutex<Progress>,
    ctx: &Context,
) {
    if let Some(rest) = line.strip_prefix("YR_SAVED ") {
        let result = match parse_saved(rest.trim()) {
            (Some(id), Some(path)) => storage::publish_staged_in(
                state_root,
                destination,
                Path::new(&path),
                &id,
                &mut index.lock().unwrap(),
            ),
            _ => Err(io::Error::other("Invalid completed media record.")),
        };
        match result {
            Ok(path) => {
                let saved = serde_json::to_string(&path.to_string_lossy()).unwrap_or_default();
                update(&format!("YR_SAVED {saved}"), progress, ctx);
            }
            Err(error) => update(
                &format!("ERROR: Cannot save completed media: {error}"),
                progress,
                ctx,
            ),
        }
    } else {
        update(line, progress, ctx);
    }
}

fn update(line: &str, progress: &Mutex<Progress>, ctx: &Context) {
    let mut state = progress.lock().unwrap();
    if let Some(rest) = line.strip_prefix("YR_ITEM ") {
        let mut parts = rest.splitn(3, ' ');
        let index = parse_count(parts.next());
        let total = parse_count(parts.next());
        let title = parts.next().unwrap_or_default();
        if let Some(idx) = index {
            state.item_index = Some(idx);
        }
        if let Some(tot) = total {
            state.item_total = Some(tot);
        }
        state.title = serde_json::from_str::<String>(title)
            .unwrap_or_default()
            .chars()
            .take(160)
            .collect();
        state.phase = "Downloading";
        state.percent = None;
        state.transferred.clear();
        state.speed.clear();
    } else if let Some(saved) = line.strip_prefix("YR_SAVED ") {
        state.added += 1;
        if let (_, Some(path)) = parse_saved(saved.trim())
            && let Ok(meta) = fs::metadata(&path)
        {
            state.saved_bytes = state.saved_bytes.saturating_add(meta.len());
        }
        state.percent = None;
        state.transferred.clear();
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
        state.speed = clean_metric(deserializer.next().and_then(Result::ok));
        let done_bytes = clean_metric(deserializer.next().and_then(Result::ok));
        let total_bytes = clean_metric(deserializer.next().and_then(Result::ok));
        state.transferred = match (done_bytes.is_empty(), total_bytes.is_empty()) {
            (false, false) => format!("{done_bytes} / {total_bytes}"),
            (false, true) => done_bytes,
            (true, false) => format!("~{total_bytes}"),
            (true, true) => String::new(),
        };
        state.phase = "Downloading";
    } else if line == "YR_PROCESS" {
        state.phase = "Processing media";
        state.percent = None;
        state.transferred.clear();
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
    fn protocol_reports_progress_completion_playlist_counts_and_archive_skips() {
        let temp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(temp.path(), vec![0u8; 2048]).unwrap();
        let saved_line = format!(
            "YR_SAVED {} {}",
            serde_json::to_string("abcdefghijk").unwrap(),
            serde_json::to_string(&temp.path().display().to_string()).unwrap()
        );

        let progress = Mutex::new(Progress::default());
        let ctx = Context::default();
        update(r#"YR_ITEM 51 150 "Night Train""#, &progress, &ctx);
        update(
            r#"YR_PROGRESS " 42.0%" " 1.25MiB/s" " 3.10MiB" " 7.40MiB""#,
            &progress,
            &ctx,
        );
        {
            let snap = progress.lock().unwrap();
            assert_eq!(snap.percent, Some(0.42));
            assert_eq!(snap.item_index, Some(51));
            assert_eq!(snap.item_total, Some(150));
            assert_eq!(snap.transferred, "3.10MiB / 7.40MiB");
            let overall = snap.playlist_fraction().unwrap();
            assert!((overall - (50.42 / 150.0)).abs() < 0.001);
        }
        update("YR_PROCESS", &progress, &ctx);
        update(&saved_line, &progress, &ctx);
        update(
            "[download] existing has already been recorded in the archive",
            &progress,
            &ctx,
        );
        update("ERROR: This video is unavailable", &progress, &ctx);
        let report = progress.into_inner().unwrap();
        assert_eq!((report.added, report.skipped, report.failed), (1, 1, 1));
        assert_eq!(report.saved_bytes, 2048);
        assert_eq!(report.title, "Night Train");
        assert!(report.percent.is_none());
        assert!(report.transferred.is_empty());
    }

    #[test]
    fn metadata_flag_controls_embed_arguments_for_music_and_video() {
        let dummy_tool = |name: &str| crate::tools::Tool {
            path: PathBuf::from(format!(r"C:\Tools\{name}")),
            version: "1.0.0".into(),
            source: "Test",
        };
        let tools = Tools {
            rows: [
                Some(dummy_tool("yt-dlp.exe")),
                Some(dummy_tool("ffmpeg.exe")),
                Some(dummy_tool("ffprobe.exe")),
                None,
            ],
            ..Tools::default()
        };
        let dest = Path::new(r"C:\Downloads");
        let work = Path::new(r"C:\State\work\scope");
        let archive = Path::new(r"C:\Temp\archive.txt");

        let with_meta = Request {
            source: crate::request::Source {
                url: "https://www.youtube.com/watch?v=abcdefghijk".into(),
                id: "abcdefghijk".into(),
                playlist: false,
            },
            destination: dest.to_owned(),
            media: Media::Music,
            naming: Naming::TitleArtist,
            metadata: true,
            video: crate::video::Video::default(),
        };
        let cmd_on = download_command(&with_meta, &tools, work, archive);
        let args_on: Vec<_> = cmd_on.get_args().map(|a| a.to_string_lossy()).collect();
        assert!(args_on.contains(&"--embed-metadata".into()));
        assert!(args_on.contains(&"--embed-thumbnail".into()));
        assert!(
            args_on
                .iter()
                .any(|arg| arg.starts_with("EmbedThumbnail+ffmpeg_o:"))
        );
        assert!(args_on.windows(2).any(|w| w == ["--audio-quality", "0"]));

        let without_meta = Request {
            metadata: false,
            ..with_meta
        };
        let cmd_off = download_command(&without_meta, &tools, work, archive);
        let args_off: Vec<_> = cmd_off.get_args().map(|a| a.to_string_lossy()).collect();
        assert!(!args_off.contains(&"--embed-metadata".into()));
        assert!(!args_off.contains(&"--embed-thumbnail".into()));
        assert!(
            !args_off
                .iter()
                .any(|arg| arg.starts_with("EmbedThumbnail+ffmpeg_o:"))
        );
        let video = Request {
            media: Media::Video,
            metadata: true,
            ..without_meta
        };
        let video_cmd = download_command(&video, &tools, work, archive);
        let video_args: Vec<_> = video_cmd
            .get_args()
            .map(|arg| arg.to_string_lossy())
            .collect();
        assert!(
            video_args
                .windows(2)
                .any(|pair| pair == ["--convert-thumbnails", "jpg"])
        );
        assert!(!video_args.iter().any(|arg| arg.contains("crop=")));
    }

    #[test]
    fn staging_templates_include_ids_for_unique_processing() {
        assert_eq!(
            output_template(Media::Music, Naming::TitleArtist),
            "%(title).100B%(artist& - {}|).65B [%(id)s].%(ext)s"
        );
        assert_eq!(
            output_template(Media::Music, Naming::Title),
            "%(title).165B [%(id)s].%(ext)s"
        );
        assert_eq!(
            output_template(Media::Video, Naming::TitleArtist),
            "%(title).165B [%(id)s].%(ext)s"
        );
        assert_eq!(
            output_template(Media::Video, Naming::Title),
            "%(title).165B [%(id)s].%(ext)s"
        );
    }

    #[test]
    fn finish_sets_accurate_phase_and_clears_transient_fields() {
        let mut p = Progress {
            percent: Some(0.5),
            speed: "1.5MiB/s".into(),
            added: 1,
            ..Progress::default()
        };
        finish(&mut p, false, Ok(()));
        assert!(p.finished);
        assert!(!p.error);
        assert_eq!(p.phase, "Download complete");
        assert!(p.percent.is_none());
        assert!(p.speed.is_empty());

        let mut p = Progress {
            skipped: 3,
            ..Progress::default()
        };
        finish(&mut p, false, Ok(()));
        assert_eq!(p.phase, "Already up to date");
        assert!(!p.error);

        let mut p = Progress {
            added: 1,
            failed: 1,
            ..Progress::default()
        };
        finish(&mut p, false, Err(io::Error::other("partial")));
        assert_eq!(p.phase, "Finished with errors");
        assert!(p.error);
        assert_eq!(p.diagnostic, "partial");

        let mut p = Progress::default();
        finish(&mut p, false, Err(io::Error::other("boom")));
        assert_eq!(p.phase, "Download failed");
        assert!(p.error);

        let mut p = Progress::default();
        finish(
            &mut p,
            true,
            Err(io::Error::new(io::ErrorKind::Interrupted, "Cancelled")),
        );
        assert_eq!(p.phase, "Cancelled");
        assert!(!p.error);
    }
}

#[cfg(test)]
mod engine_test;
