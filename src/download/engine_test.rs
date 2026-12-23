//! Opt-in native integration test using generated media and installed tools.

use super::*;
use crate::{
    process::hidden,
    request::Source,
    tools::{Kind, Overrides},
    video::{Codec, Container, Video},
};
use serde_json::{Value, json};

fn media_file(ffmpeg: &Path, path: &Path) {
    let output = hidden(ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=purple:s=160x120:r=10:d=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=1",
            "-c:v",
            "mpeg4",
            "-threads",
            "1",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn entry(id: &str, file: &str, thumbnail: &str) -> Value {
    json!({
        "_type": "video",
        "id": id,
        "title": format!("Fixture {id}"),
        "artist": "Test Artist",
        "chapters": [{"start_time": 0, "end_time": 1, "title": "Test Chapter"}],
        "extractor": "youtube",
        "extractor_key": "Youtube",
        "webpage_url": format!("https://www.youtube.com/watch?v={id}"),
        "thumbnails": [{"url": thumbnail, "width": 320, "height": 180}],
        "formats": [{
            "url": file,
            "format_id": "18",
            "protocol": "file",
            "ext": "mp4",
            "height": 120,
            "width": 160,
            "vcodec": "mp4v",
            "acodec": "aac"
        }]
    })
}

fn check_file(probe: &Path, file: &Path, expected: &str) {
    let output = hidden(probe)
        .args([
            "-v",
            "error",
            "-show_entries",
            "stream=codec_name,width,height:stream_disposition=attached_pic:format_tags=title,artist:chapter_tags=title",
            "-of",
            "json",
        ])
        .arg(file)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", file.display());
    let output = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.contains(expected),
        "{} expected {expected}: {output}",
        file.display()
    );
    if expected != "mp3" {
        assert!(output.contains("Test Chapter"), "{output}");
    }
    let info: Value = serde_json::from_str(&output).unwrap();
    let covers: Vec<_> = info["streams"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|stream| stream["disposition"]["attached_pic"] == 1)
        .collect();
    assert_eq!(covers.len(), 1, "{output}");
    assert_eq!(covers[0]["codec_name"], "mjpeg");
    assert_eq!(
        covers[0]["width"],
        if expected == "mp3" { 180 } else { 320 }
    );
    assert_eq!(covers[0]["height"], 180);
}

#[test]
#[ignore = "requires native yt-dlp, FFmpeg and FFprobe on PATH"]
fn engines_encode_and_refresh_playlist() {
    let tools = Tools::detect(&Overrides::default());
    for kind in Kind::REQUIRED {
        let tool = tools
            .get(kind)
            .unwrap_or_else(|| panic!("{}: {}", kind.name(), tools.issue(kind)));
        println!("{}: {} ({})", kind.name(), tool.version, tool.source);
    }

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let state = tempfile::tempdir_in(root).unwrap();
    let state_root = state.path();
    let source = root.join("test-source.mp4");
    let ffmpeg = &tools.get(Kind::Ffmpeg).unwrap().path;
    media_file(ffmpeg, &source);
    let thumbnail = root.join("artwork.jpg");
    let result = hidden(ffmpeg)
        .args([
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=c=purple:s=320x180",
            "-frames:v",
            "1",
            "-threads",
            "1",
        ])
        .arg(&thumbnail)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let thumbnail_url = url::Url::from_file_path(thumbnail).unwrap().to_string();
    let file_url = url::Url::from_file_path(source).unwrap().to_string();
    let playlist = root.join("playlist.json");
    let run_fixture = |media, naming, video: Video, dest: &Path, entries: Vec<Value>, shape| {
        // Match the canonical Windows destination used by the download worker.
        let canonical = fs::canonicalize(dest).unwrap();
        let dest = canonical.as_path();
        let contents = if shape {
            json!({"_type": "playlist", "id": "PLFixture", "title": "Fixture Playlist", "extractor": "youtube:tab", "extractor_key": "YoutubeTab", "entries": entries})
        } else {
            entries.into_iter().next().unwrap()
        };
        fs::write(&playlist, serde_json::to_vec(&contents).unwrap()).unwrap();
        let request = Request {
            source: Source {
                url: String::new(),
                id: "PLFixture".into(),
                playlist: shape,
            },
            destination: dest.to_owned(),
            media,
            naming,
            metadata: true,
            video,
        };
        let archive = storage::archive_in(state_root, dest, request.extension()).unwrap();
        let work = storage::work_directory_in(state_root, dest);
        fs::create_dir_all(&work).unwrap();
        let mut cmd = download_command(&request, &tools, &work, archive.path());
        cmd.args([
            "--enable-file-urls",
            "--no-clean-info-json",
            "--load-info-json",
        ])
        .arg(&playlist);
        let index = Mutex::new(storage::ArchiveIndex::load_in(state_root, dest).unwrap());
        let progress = Mutex::new(Progress::default());
        let ctx = Context::default();
        let lines = Mutex::new(Vec::new());
        let result = run(&mut cmd, &AtomicBool::new(false), |line, _| {
            process_line(line, state_root, dest, &index, &progress, &ctx);
            lines.lock().unwrap().push(line.to_owned());
        });
        assert!(
            result.is_ok(),
            "{result:?}\n{}",
            lines.into_inner().unwrap().join("\n")
        );
        progress.into_inner().unwrap()
    };

    let dest =
        storage::create_playlist_folder_in(state_root, root, "Fixture Playlist", "PLFixture")
            .unwrap();
    let one = entry("Fixture0001", &file_url, &thumbnail_url);
    let two = entry("Fixture0002", &file_url, &thumbnail_url);
    let collisions = tempfile::tempdir_in(root).unwrap();
    let mut same_title = two.clone();
    same_title["title"] = one["title"].clone();
    let collision_run = run_fixture(
        Media::Music,
        Naming::Title,
        Video::default(),
        collisions.path(),
        vec![one.clone(), same_title.clone()],
        true,
    );
    assert_eq!((collision_run.added, collision_run.failed), (2, 0));
    assert!(collisions.path().join("Fixture Fixture0001.mp3").is_file());
    assert!(
        collisions
            .path()
            .join("Fixture Fixture0001 (2).mp3")
            .is_file()
    );
    let collision_refresh = run_fixture(
        Media::Music,
        Naming::Title,
        Video::default(),
        collisions.path(),
        vec![one.clone(), same_title],
        true,
    );
    assert_eq!((collision_refresh.added, collision_refresh.skipped), (0, 2));
    fs::remove_file(collisions.path().join("Fixture Fixture0001.mp3")).unwrap();
    let deleted_refresh = run_fixture(
        Media::Music,
        Naming::Title,
        Video::default(),
        collisions.path(),
        vec![one.clone()],
        true,
    );
    assert_eq!(deleted_refresh.added, 1);
    for media in [Media::Music, Media::Video] {
        let first = run_fixture(
            media,
            Naming::TitleArtist,
            Video::default(),
            root,
            vec![one.clone()],
            false,
        );
        assert_eq!(first.added, 1);
        let initial = run_fixture(
            media,
            Naming::TitleArtist,
            Video::default(),
            &dest,
            vec![one.clone()],
            true,
        );
        assert_eq!(initial.added, 1);
        let refresh = run_fixture(
            media,
            Naming::TitleArtist,
            Video::default(),
            &dest,
            vec![one.clone(), two.clone()],
            true,
        );
        assert_eq!((refresh.added, refresh.skipped), (1, 1));
        let unchanged = run_fixture(
            media,
            Naming::TitleArtist,
            Video::default(),
            &dest,
            vec![one.clone(), two.clone()],
            true,
        );
        assert_eq!((unchanged.added, unchanged.skipped), (0, 2));
        let file = match media {
            Media::Music => dest.join("Fixture Fixture0001 - Test Artist.mp3"),
            Media::Video => dest.join("Fixture Fixture0001.mkv"),
        };
        assert!(!dest.join(".yt-rust-playlist").exists());
        assert!(!dest.join(".yt-rust-archive").exists());
        assert!(!dest.join(".yt-rust-work").exists());
        check_file(
            &tools.get(Kind::Ffprobe).unwrap().path,
            &file,
            if media == Media::Music {
                "mp3"
            } else {
                "mpeg4"
            },
        );
    }
    let title_only_dest = tempfile::tempdir_in(root).unwrap();
    let title_only = run_fixture(
        Media::Music,
        Naming::Title,
        Video::default(),
        title_only_dest.path(),
        vec![one.clone()],
        false,
    );
    assert_eq!(title_only.added, 1);
    check_file(
        &tools.get(Kind::Ffprobe).unwrap().path,
        &title_only_dest.path().join("Fixture Fixture0001.mp3"),
        "mp3",
    );
    for (container, codec, expected) in [
        (Container::Mp4, Codec::Auto, "mpeg4"),
        (Container::Mkv, Codec::Hevc, "hevc"),
        (Container::Mp4, Codec::Hevc, "hevc"),
    ] {
        let dest = tempfile::tempdir_in(root).unwrap();
        let video = Video {
            container,
            codec,
            ..Video::default()
        };
        let report = run_fixture(
            Media::Video,
            Naming::TitleArtist,
            video,
            dest.path(),
            vec![one.clone()],
            false,
        );
        assert_eq!(report.added, 1);
        let file = dest
            .path()
            .join(format!("Fixture Fixture0001.{}", container.extension()));
        check_file(&tools.get(Kind::Ffprobe).unwrap().path, &file, expected);
    }
}
