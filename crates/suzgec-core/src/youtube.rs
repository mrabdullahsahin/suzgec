//! YouTube adreslerini hesap ya da API anahtarı istemeyen resmi RSS adreslerine çevirir.

use regex::Regex;
use std::sync::LazyLock;
use url::Url;

const FEED: &str = "https://www.youtube.com/feeds/videos.xml";

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Channel(String),
    Playlist(String),
    /// @kullanıcı, /c/, /user/ ya da video sayfası: kanal numarası sayfadan okunmalı.
    Page(String),
}

fn host_of(u: &Url) -> Option<&str> {
    let h = u.host_str()?;
    Some(h.strip_prefix("www.").or(h.strip_prefix("m.")).unwrap_or(h))
}

pub fn is_youtube(url: &Url) -> bool {
    matches!(host_of(url), Some("youtube.com" | "youtu.be" | "youtube-nocookie.com" | "music.youtube.com"))
}

fn is_channel_id(s: &str) -> bool {
    s.len() == 24 && s.starts_with("UC") && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub fn target(url: &Url) -> Option<Target> {
    if !is_youtube(url) || url.path() == "/feeds/videos.xml" {
        return None;
    }
    let query = |k: &str| url.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned());
    let seg: Vec<&str> = url.path().split('/').filter(|s| !s.is_empty()).collect();
    match seg.as_slice() {
        ["channel", id, ..] if is_channel_id(id) => Some(Target::Channel((*id).into())),
        ["playlist", ..] => query("list").filter(|l| l.len() > 10).map(Target::Playlist),
        [] => None,
        _ => Some(Target::Page(url.to_string())),
    }
}

pub fn channel_feed(id: &str) -> String {
    format!("{FEED}?channel_id={id}")
}

pub fn playlist_feed(id: &str) -> String {
    format!("{FEED}?playlist_id={id}")
}

/// "UC…" kanalının yalnızca uzun videolardan oluşan yükleme listesi "UULF…" önekini taşır.
pub fn without_shorts(channel_id: &str) -> String {
    playlist_feed(&format!("UULF{}", &channel_id[2..]))
}

pub fn channel_id_from_page(html: &str) -> Option<String> {
    static RES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        [
            r#"feeds/videos\.xml\?channel_id=(UC[\w-]{22})"#,
            r#"<link rel="canonical" href="https://www\.youtube\.com/channel/(UC[\w-]{22})""#,
            r#""externalId":"(UC[\w-]{22})""#,
            r#"itemprop="(?:channelId|identifier)" content="(UC[\w-]{22})""#,
            r#""channelId":"(UC[\w-]{22})""#,
        ]
        .iter()
        .map(|r| Regex::new(r).unwrap())
        .collect()
    });
    RES.iter().find_map(|r| r.captures(html).map(|c| c[1].to_owned()))
}

pub fn video_id(url: &str) -> Option<String> {
    let url = if url.starts_with("//") { format!("https:{url}") } else { url.to_owned() };
    let u = Url::parse(&url).ok().filter(is_youtube)?;
    let seg: Vec<&str> = u.path().split('/').filter(|s| !s.is_empty()).collect();
    let id = match (host_of(&u)?, seg.as_slice()) {
        ("youtu.be", [id, ..]) => (*id).to_owned(),
        (_, ["watch", ..]) => u.query_pairs().find(|(k, _)| k == "v")?.1.into_owned(),
        (_, ["embed" | "shorts" | "live" | "v", id, ..]) => (*id).to_owned(),
        _ => return None,
    };
    valid_video_id(&id).then_some(id)
}

pub fn valid_video_id(id: &str) -> bool {
    id.len() == 11 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "UCsXVk37bltHxD1rDPwtNM8Q";
    fn t(s: &str) -> Option<Target> {
        target(&Url::parse(s).unwrap())
    }

    #[test]
    fn recognises_addresses() {
        assert_eq!(t(&format!("https://www.youtube.com/channel/{ID}/videos")), Some(Target::Channel(ID.into())));
        assert_eq!(t("https://youtube.com/playlist?list=PLYH8WvNV1YEnOwmzy"), Some(Target::Playlist("PLYH8WvNV1YEnOwmzy".into())));
        for s in ["https://www.youtube.com/@kurzgesagt", "https://m.youtube.com/c/x", "https://www.youtube.com/user/x", "https://youtu.be/dQw4w9WgXcQ"] {
            assert!(matches!(t(s), Some(Target::Page(_))), "{s}");
        }
        assert_eq!(t("https://www.youtube.com/"), None);
        assert_eq!(t("https://notyoutube.com/@x"), None);
        assert_eq!(t(&channel_feed(ID)), None);
    }

    #[test]
    fn feeds() {
        assert_eq!(without_shorts(ID), "https://www.youtube.com/feeds/videos.xml?playlist_id=UULFsXVk37bltHxD1rDPwtNM8Q");
        let page = format!(r#"<link rel="alternate" type="application/rss+xml" title="RSS" href="https://www.youtube.com/feeds/videos.xml?channel_id={ID}">"#);
        assert_eq!(channel_id_from_page(&page).as_deref(), Some(ID));
        assert_eq!(channel_id_from_page(&format!(r#"{{"externalId":"{ID}"}}"#)).as_deref(), Some(ID));
        assert_eq!(channel_id_from_page("yok"), None);
    }

    #[test]
    fn video_ids() {
        for s in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=3", "https://youtu.be/dQw4w9WgXcQ?si=a", "//www.youtube.com/embed/dQw4w9WgXcQ",
            "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ", "https://www.youtube.com/shorts/dQw4w9WgXcQ",
        ] {
            assert_eq!(video_id(s).as_deref(), Some("dQw4w9WgXcQ"), "{s}");
        }
        assert_eq!(video_id("https://www.youtube.com/watch?v=../../x"), None);
        assert_eq!(video_id("https://evil.com/watch?v=dQw4w9WgXcQ"), None);
    }
}
