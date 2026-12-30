use serde::Serialize;

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Arayüz `code` alanını çevirir, `detail` alanını olduğu gibi gösterir.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("network error: {0}")]
    Network(String),
    #[error("server answered with status {0}")]
    HttpStatus(u16),
    /// Sunucu "yavaşla" dedi (429/503); varsa istediği bekleme saniye cinsinden.
    #[error("server asked to slow down (status {status})")]
    RetryLater { status: u16, after: Option<i64> },
    #[error("response is larger than the allowed limit")]
    TooLarge,
    #[error("not a feed: {0}")]
    NotAFeed(String),
    #[error("no feed found at this address")]
    NoFeedFound,
    #[error("invalid address: {0}")]
    InvalidUrl(String),
    #[error("query error at {pos}: {message}")]
    Query { pos: usize, message: String },
    #[error("scraping rule error: {0}")]
    Scrape(String),
    #[error("invalid OPML: {0}")]
    Opml(String),
    #[error("not a valid backup: {0}")]
    Backup(String),
    #[error("plugin error: {0}")]
    Plugin(String),
    #[error("already exists: {0}")]
    Duplicate(String),
    #[error("not found")]
    NotFound,
    #[error("invalid value: {0}")]
    Invalid(String),
}

impl Error {
    pub fn code(&self) -> &'static str {
        match self {
            Error::Db(_) => "db",
            Error::Io(_) => "io",
            Error::Json(_) => "json",
            Error::Network(_) => "network",
            Error::HttpStatus(_) | Error::RetryLater { .. } => "httpStatus",
            Error::TooLarge => "tooLarge",
            Error::NotAFeed(_) => "notAFeed",
            Error::NoFeedFound => "noFeedFound",
            Error::InvalidUrl(_) => "invalidUrl",
            Error::Query { .. } => "query",
            Error::Scrape(_) => "scrape",
            Error::Opml(_) => "opml",
            Error::Backup(_) => "backup",
            Error::Plugin(_) => "plugin",
            Error::Duplicate(_) => "duplicate",
            Error::NotFound => "notFound",
            Error::Invalid(_) => "invalid",
        }
    }

    fn detail(&self) -> String {
        match self {
            Error::HttpStatus(s) | Error::RetryLater { status: s, .. } => s.to_string(),
            Error::Query { message, .. } => message.clone(),
            Error::Network(m)
            | Error::NotAFeed(m)
            | Error::InvalidUrl(m)
            | Error::Scrape(m)
            | Error::Opml(m)
            | Error::Backup(m)
            | Error::Plugin(m)
            | Error::Duplicate(m)
            | Error::Invalid(m) => m.clone(),
            Error::TooLarge | Error::NoFeedFound | Error::NotFound => String::new(),
            other => other.to_string(),
        }
    }
}

impl Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let pos = match self {
            Error::Query { pos, .. } => Some(*pos),
            _ => None,
        };
        let mut st = s.serialize_struct("Error", 3)?;
        st.serialize_field("code", self.code())?;
        st.serialize_field("detail", &self.detail())?;
        st.serialize_field("pos", &pos)?;
        st.end()
    }
}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        // reqwest'in üst mesajı yalnızca "error sending request" der; asıl sebep zincirin sonunda.
        let mut msg = e.to_string();
        let mut source = std::error::Error::source(&e);
        while let Some(s) = source {
            msg = s.to_string();
            source = s.source();
        }
        Error::Network(msg)
    }
}
