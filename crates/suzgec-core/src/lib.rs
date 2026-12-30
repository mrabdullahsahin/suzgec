//! Süzgeç'in arayüzden bağımsız çekirdeği.

pub mod db;
pub mod error;
pub mod feed;
pub mod model;
pub mod net;
pub mod query;
pub mod sanitize;
pub mod settings;
pub mod store;
pub mod text;
pub mod youtube;

pub use error::{Error, Result};

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

/// İşletim sisteminin güvenli rastgele kaynağından, URL'de kullanılabilir anahtar.
pub fn random_token(len: usize) -> String {
    use rand::{distr::Alphanumeric, Rng};
    rand::rng().sample_iter(&Alphanumeric).take(len).map(char::from).collect()
}
