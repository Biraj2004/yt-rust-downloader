use std::{borrow::Cow, path::PathBuf};

use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Media {
    #[default]
    Music,
    Video,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub enum Naming {
    #[default]
    TitleArtist,
    Title,
}

#[derive(Debug)]
pub struct Source {
    pub url: String,
    pub id: String,
    pub playlist: bool,
}

pub fn valid_id(value: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&value.len())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
}

impl Source {
    pub fn parse(input: &str, playlist: bool) -> Result<Self, &'static str> {
        let input = input.trim();
        let url = Url::parse(input).map_err(|_| "Paste a full YouTube or YouTube Music link.")?;
        let host = url.host_str().unwrap_or_default();
        if !matches!(url.scheme(), "http" | "https")
            || !matches!(
                host,
                "youtube.com"
                    | "www.youtube.com"
                    | "music.youtube.com"
                    | "m.youtube.com"
                    | "youtu.be"
            )
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some()
        {
            return Err("Use a YouTube or YouTube Music link.");
        }

        let query = |key: &str| {
            let mut values = url.query_pairs().filter(|(name, _)| name == key);
            let first = values.next().map(|(_, value)| value.into_owned());
            if values.next().is_some() { None } else { first }
        };
        let player_host = if host == "music.youtube.com" {
            "music.youtube.com"
        } else {
            "www.youtube.com"
        };
        let (id, url) = if playlist {
            let id = query("list")
                .filter(|id| valid_id(id, 2, 100))
                .ok_or("This link needs a playlist ID. Select Single for one item.")?;
            if matches!(id.as_str(), "WL" | "LL") || id.starts_with("RD") {
                return Err(
                    "Use a public playlist or album link. Personal lists and mixes are unsupported.",
                );
            }
            let url = format!("https://{player_host}/playlist?list={id}");
            (id, url)
        } else {
            let id = match (host, url.path()) {
                ("youtu.be", path) => Some(path.trim_matches('/').to_owned()),
                (_, "/watch") => query("v"),
                (_, path) => ["/shorts/", "/live/", "/embed/"]
                    .into_iter()
                    .find_map(|prefix| {
                        path.strip_prefix(prefix)
                            .map(|rest| rest.trim_end_matches('/').to_owned())
                    }),
            }
            .filter(|id| valid_id(id, 11, 11))
            .ok_or("This link needs a video ID. Select Playlist for a playlist link.")?;
            let url = format!("https://{player_host}/watch?v={id}");
            (id, url)
        };

        Ok(Self { id, url, playlist })
    }
}

pub struct Request {
    pub source: Source,
    pub destination: PathBuf,
    pub media: Media,
    pub naming: Naming,
    pub metadata: bool,
    pub video: crate::video::Video,
}

impl Request {
    pub fn source_url(&self) -> Cow<'_, str> {
        let url = self.source.url.as_str();
        if self.media == Media::Video
            && let Some(path) = url.strip_prefix("https://music.youtube.com/")
        {
            return Cow::Owned(format!("https://www.youtube.com/{path}"));
        }
        Cow::Borrowed(url)
    }

    pub fn extension(&self) -> &'static str {
        match self.media {
            Media::Music => "mp3",
            Media::Video => self.video.container.extension(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watch_link_with_playlist_yields_distinct_canonical_urls() {
        let link = "https://music.youtube.com/watch?v=abcdefghijk&list=PL_A01&si=tracking";
        assert_eq!(
            Source::parse(link, false).unwrap().url,
            "https://music.youtube.com/watch?v=abcdefghijk"
        );
        assert_eq!(
            Source::parse(link, true).unwrap().url,
            "https://music.youtube.com/playlist?list=PL_A01"
        );
    }

    #[test]
    fn checks_host_and_identifier() {
        for invalid in [
            "--help",
            "https://youtube.com.example.com/watch?v=abcdefghijk",
            "https://abc@youtube.com/watch?v=abcdefghijk",
            "https://youtu.be/abc",
            "https://youtube.com/watch?v=abcdefghijk&v=abcdefghijkl",
        ] {
            assert!(Source::parse(invalid, false).is_err(), "{invalid}");
        }
        assert!(Source::parse("https://youtu.be/abcdefghijk?t=50", false).is_ok());
        assert!(Source::parse("https://youtu.be/abcdefghijk/", false).is_ok());
        assert!(Source::parse("https://www.youtube.com/shorts/abcdefghijk/", false).is_ok());
        assert!(Source::parse("https://www.youtube.com/live/abcdefghijk", false).is_ok());
        assert!(Source::parse("https://youtube.com/playlist?list=RDabcdef", true).is_err());
    }
}
