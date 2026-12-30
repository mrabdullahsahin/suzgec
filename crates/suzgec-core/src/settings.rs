use crate::{error::Result, store};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// "system" | "tr" | "en" | "de"
    pub lang: String,
    /// "system" | "emaye" | "gece" | "kagit" | "kontrast"
    pub theme: String,
    pub custom_css: String,
    pub font_size: u32,
    pub reader_width: u32,
    pub reader_serif: bool,
    pub load_images: bool,
    pub mark_read_on_open: bool,
    pub mark_read_on_scroll: bool,
    pub sort_oldest: bool,
    /// `None` ise her feed kendi yayın sıklığına göre yenilenir.
    pub refresh_min: Option<i64>,
    pub keep_days: Option<i64>,
    pub keep_max: Option<i64>,
    pub notify_new: bool,
    pub close_to_tray: bool,
    pub check_updates: bool,
    pub feed_server: bool,
    pub feed_server_port: u16,
    pub feed_server_key: String,
    pub share: Vec<ShareTarget>,
    pub keys: std::collections::BTreeMap<String, String>,
    pub playback_rate: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShareTarget {
    pub name: String,
    /// `{link}` ve `{title}` yer tutucuları URL olarak kodlanır.
    pub url: String,
}

const MIN_KEY: usize = 16;

impl Default for Settings {
    fn default() -> Self {
        let share = [
            ("E-posta", "mailto:?subject={title}&body={link}"),
            ("Mastodon", "https://mastodonshare.com/?text={title}&url={link}"),
            ("Bluesky", "https://bsky.app/intent/compose?text={title}%20{link}"),
            ("X", "https://x.com/intent/post?text={title}&url={link}"),
            ("Telegram", "https://t.me/share/url?url={link}&text={title}"),
            ("WhatsApp", "https://wa.me/?text={title}%20{link}"),
        ];
        Settings {
            lang: "system".into(),
            theme: "system".into(),
            custom_css: String::new(),
            font_size: 17,
            reader_width: 68,
            reader_serif: false,
            load_images: true,
            mark_read_on_open: true,
            mark_read_on_scroll: false,
            sort_oldest: false,
            refresh_min: None,
            keep_days: Some(90),
            keep_max: None,
            notify_new: false,
            close_to_tray: true,
            check_updates: true,
            feed_server: false,
            feed_server_port: 8787,
            feed_server_key: String::new(),
            share: share.iter().map(|(n, u)| ShareTarget { name: (*n).into(), url: (*u).into() }).collect(),
            keys: Default::default(),
            playback_rate: 1.0,
        }
    }
}

impl Settings {
    pub fn load(c: &Connection) -> Result<Self> {
        let mut s: Settings = store::get_setting(c, "app")?.unwrap_or_default();
        // Yedekten gelen ayarlar kayıt süzgecinden geçmemiş olabilir.
        s.normalize();
        if s.feed_server_key.len() < MIN_KEY {
            s.feed_server = false;
        }
        Ok(s)
    }

    fn normalize(&mut self) {
        self.font_size = self.font_size.clamp(12, 28);
        self.reader_width = self.reader_width.clamp(45, 110);
        self.refresh_min = self.refresh_min.map(|m| m.clamp(5, 7 * 24 * 60));
        self.keep_days = self.keep_days.filter(|d| *d > 0);
        self.keep_max = self.keep_max.filter(|d| *d > 0);
        self.playback_rate = self.playback_rate.clamp(0.5, 3.0);
        self.feed_server_port = self.feed_server_port.max(1024);
        self.share.retain(|s| !s.name.trim().is_empty() && (s.url.starts_with("https://") || s.url.starts_with("http://") || s.url.starts_with("mailto:")));
    }

    pub fn save(mut self, c: &Connection) -> Result<Self> {
        self.normalize();
        if self.feed_server_key.len() < MIN_KEY {
            self.feed_server_key = crate::random_token(24);
        }
        store::set_setting(c, "app", &self)?;
        Ok(self)
    }
}
