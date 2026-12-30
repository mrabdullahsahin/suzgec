//! Süzgeç'in arayüzden bağımsız çekirdeği.

pub mod db;
pub mod error;
pub mod feed;
pub mod model;
pub mod query;
pub mod sanitize;
pub mod text;
pub mod youtube;

pub use error::{Error, Result};

pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}
