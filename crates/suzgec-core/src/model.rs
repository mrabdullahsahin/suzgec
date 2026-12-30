use serde::{Deserialize, Serialize};

pub type Id = i64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum FeedKind {
    #[default]
    Rss,
    Html,
    Json,
}

impl FeedKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FeedKind::Rss => "rss",
            FeedKind::Html => "html",
            FeedKind::Json => "json",
        }
    }
    pub fn parse(s: &str) -> Self {
        match s {
            "html" => FeedKind::Html,
            "json" => FeedKind::Json,
            _ => FeedKind::Rss,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Category {
    pub id: Id,
    pub name: String,
    pub sort: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Feed {
    pub id: Id,
    pub category_id: Option<Id>,
    pub url: String,
    pub site_url: String,
    pub title: String,
    pub description: String,
    pub kind: FeedKind,
    pub scrape: Option<ScrapeConfig>,
    pub icon: Option<String>,
    pub refresh_sec: Option<i64>,
    pub next_fetch_at: i64,
    pub last_fetch_at: Option<i64>,
    pub error_count: i64,
    pub last_error: Option<String>,
    pub keep_days: Option<i64>,
    pub keep_max: Option<i64>,
    pub fetch_full: bool,
    pub muted: bool,
    pub unread: i64,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct FeedEdit {
    pub title: String,
    pub url: String,
    pub category_id: Option<Id>,
    pub refresh_sec: Option<i64>,
    pub keep_days: Option<i64>,
    pub keep_max: Option<i64>,
    pub fetch_full: bool,
    pub muted: bool,
    pub scrape: Option<ScrapeConfig>,
}

#[derive(Debug, Clone, Default)]
pub struct NewFeed {
    pub url: String,
    pub title: String,
    pub site_url: String,
    pub category_id: Option<Id>,
    pub kind: FeedKind,
    pub scrape: Option<ScrapeConfig>,
}

/// HTML için alanlar XPath, JSON için noktalı yol ifadesidir.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct ScrapeConfig {
    pub item: String,
    pub title: String,
    pub link: String,
    pub content: String,
    pub author: String,
    pub date: String,
    pub image: String,
}

/// Liste satırı; gövde taşımaz.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct EntryRow {
    pub id: Id,
    pub feed_id: Id,
    pub feed_title: String,
    pub title: String,
    pub author: String,
    pub link: String,
    pub excerpt: String,
    pub image: Option<String>,
    pub published_at: i64,
    pub is_read: bool,
    pub is_starred: bool,
    pub has_audio: bool,
    pub video_id: Option<String>,
    pub labels: Vec<Id>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    #[serde(flatten)]
    pub row: EntryRow,
    pub content: String,
    pub full_content: Option<String>,
    pub categories: Vec<String>,
    pub enclosure: Option<Enclosure>,
    pub play_pos: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Enclosure {
    pub url: String,
    pub mime: String,
    pub length: Option<i64>,
    pub duration: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Label {
    pub id: Id,
    pub name: String,
    #[serde(default)]
    pub count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SavedQuery {
    pub id: Id,
    pub name: String,
    pub query: String,
    #[serde(default)]
    pub unread: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RuleActions {
    pub mark_read: bool,
    pub star: bool,
    pub notify: bool,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Rule {
    pub id: Id,
    pub name: String,
    pub query: String,
    pub actions: RuleActions,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum View {
    #[default]
    All,
    Unread,
    Starred,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Newest,
    Oldest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    pub at: i64,
    pub id: Id,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EntryFilter {
    pub query: String,
    pub feed_id: Option<Id>,
    pub category_id: Option<Id>,
    pub label_id: Option<Id>,
    pub view: View,
    pub sort: Sort,
    pub cursor: Option<Cursor>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryPage {
    pub entries: Vec<EntryRow>,
    pub next: Option<Cursor>,
}

/// Ayrıştırıcıların (RSS, HTML, JSON) ortak çıktısı.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedFeed {
    pub title: String,
    pub site_url: String,
    pub description: String,
    pub icon: Option<String>,
    pub ttl_min: Option<i64>,
    pub entries: Vec<ParsedEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedEntry {
    pub guid: String,
    pub title: String,
    pub link: String,
    pub author: String,
    pub content: String,
    pub categories: Vec<String>,
    pub image: Option<String>,
    pub published_at: Option<i64>,
    pub enclosure: Option<Enclosure>,
    pub video_id: Option<String>,
}
