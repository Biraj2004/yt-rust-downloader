use std::process::Command;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub enum Quality {
    Hd,
    #[default]
    FullHd,
    UltraHd,
    Best,
}

impl Quality {
    pub const ALL: [Self; 4] = [Self::Hd, Self::FullHd, Self::UltraHd, Self::Best];

    pub fn label(self) -> &'static str {
        match self {
            Self::Hd => "Up to 720p",
            Self::FullHd => "Up to 1080p",
            Self::UltraHd => "Up to 4K",
            Self::Best => "Best available",
        }
    }

    fn height(self) -> &'static str {
        match self {
            Self::Hd => "[height<=720]",
            Self::FullHd => "[height<=1080]",
            Self::UltraHd => "[height<=2160]",
            Self::Best => "",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub enum Container {
    #[default]
    Mkv,
    Mp4,
}

impl Container {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Mkv => "mkv",
            Self::Mp4 => "mp4",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Mkv => "MKV",
            Self::Mp4 => "MP4",
        }
    }

    fn intermediate(self) -> &'static str {
        match self {
            Self::Mkv => "mp4",
            Self::Mp4 => "mkv",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub enum Codec {
    #[default]
    Auto,
    Hevc,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default)]
pub struct Video {
    pub quality: Quality,
    pub container: Container,
    pub codec: Codec,
    pub subtitles: bool,
}

impl Video {
    fn selector(self) -> String {
        let height = self.quality.height();
        if self.container == Container::Mp4 && self.codec == Codec::Auto {
            // MP4 accepts modern codecs, but prioritize H.264 at a given resolution for playback.
            return format!("bv{height}[ext=mp4]+ba[ext=m4a]/b{height}[ext=mp4]");
        }
        if self.codec == Codec::Hevc {
            // AAC can be copied through both the staging and final containers.
            return format!("bv{height}+ba[ext=m4a]/b{height}[ext=mp4]");
        }
        format!("bv*{height}+ba/b{height}")
    }

    pub fn configure(self, command: &mut Command) {
        let output = self.container.extension();
        let remux = if self.codec == Codec::Hevc {
            self.container.intermediate()
        } else {
            output
        };
        command.arg("--format").arg(self.selector()).args([
            "--merge-output-format",
            remux,
            "--embed-chapters",
            "--embed-thumbnail",
        ]);

        if self.container == Container::Mp4 && self.codec == Codec::Auto {
            command.args(["--format-sort", "res,vcodec:h264"]);
        }
        if self.codec == Codec::Hevc {
            // New yt-dlp releases treat the two remux/recode shortcuts as mutually exclusive.
            // Queue the built-in remuxer explicitly before the converter, which skips identical containers.
            command.arg("--use-postprocessor").arg(format!(
                "FFmpegVideoRemuxer:when=post_process;preferedformat={remux}"
            ));
            let mut ffmpeg =
                "VideoConvertor+ffmpeg_o:-c:v libx265 -preset fast -crf 24 -x265-params pools=4:frame-threads=2 -c:a copy".to_owned();
            if self.container == Container::Mp4 {
                ffmpeg.push_str(" -tag:v hvc1 -movflags +faststart");
            }
            command.args(["--recode-video", output, "--postprocessor-args", &ffmpeg]);
        } else {
            command.args(["--remux-video", remux]);
        }
        if self.subtitles {
            command.args([
                "--embed-subs",
                "--sub-langs",
                "all,-live_chat",
                "--compat-options",
                "no-keep-subs",
            ]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_every_video_branch_and_uses_a_distinct_hevc_intermediate() {
        for container in [Container::Mkv, Container::Mp4] {
            for codec in [Codec::Auto, Codec::Hevc] {
                let video = Video {
                    quality: Quality::UltraHd,
                    container,
                    codec,
                    subtitles: true,
                };
                assert!(
                    video
                        .selector()
                        .split('/')
                        .all(|branch| branch.contains("[height<=2160]"))
                );
                let mut command = Command::new("yt-dlp");
                video.configure(&mut command);
                let args: Vec<_> = command
                    .get_args()
                    .map(|arg| arg.to_string_lossy())
                    .collect();
                assert_eq!(
                    args.contains(&"--recode-video".into()),
                    codec == Codec::Hevc
                );
                if codec == Codec::Hevc {
                    assert!(args.windows(2).any(|pair| pair
                        == [
                            "--use-postprocessor",
                            &format!(
                                "FFmpegVideoRemuxer:when=post_process;preferedformat={}",
                                container.intermediate()
                            )
                        ]));
                    assert!(
                        args.windows(2)
                            .any(|pair| pair == ["--recode-video", container.extension()])
                    );
                }
                assert!(args.contains(&"--embed-subs".into()));
            }
        }
    }
}
