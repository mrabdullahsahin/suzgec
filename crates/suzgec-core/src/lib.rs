//! Süzgeç'in arayüzden bağımsız çekirdeği.

pub mod backup;
pub mod db;
mod depth;
pub mod discover;
pub mod engine;
pub mod error;
pub mod export;
pub mod feed;
pub mod model;
pub mod net;
pub mod opml;
pub mod plugin;
pub mod profile;
pub mod query;
pub mod readable;
pub mod sanitize;
pub mod scrape;
pub mod server;
pub mod settings;
pub mod stats;
pub mod store;
pub mod text;
pub mod youtube;

pub use engine::Engine;
pub use error::{Error, Result};

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// İşletim sisteminin güvenli rastgele kaynağından, URL'de kullanılabilir anahtar.
pub fn random_token(len: usize) -> String {
    use rand::{distr::Alphanumeric, Rng};
    rand::rng().sample_iter(&Alphanumeric).take(len).map(char::from).collect()
}
