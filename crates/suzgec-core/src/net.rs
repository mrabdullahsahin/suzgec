//! HTTP istemcisi: koşullu istek, boyut sınırı, alan adı başına eşzamanlılık.

use crate::error::{Error, Result};
use futures_util::StreamExt;
use reqwest::header::{self, HeaderMap, HeaderValue};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::Semaphore;
use url::Url;

pub const MAX_BODY: usize = 25 * 1024 * 1024;
const PER_HOST: usize = 2;
const UA: &str = concat!("Suzgec/", env!("CARGO_PKG_VERSION"), " (+https://github.com/mrabdullahsahin/suzgec; feed reader)");

#[derive(Debug, Clone, Default)]
pub struct Validators {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Fetched {
    pub url: String,
    pub body: Vec<u8>,
    pub content_type: Option<String>,
    pub validators: Validators,
}

#[derive(Debug)]
pub enum Reply {
    NotModified,
    Ok(Box<Fetched>),
    /// Sunucu "yavaşla" dedi; saniye cinsinden bekleme.
    Backoff { status: u16, after: Option<i64> },
}

#[derive(Clone)]
pub struct Http {
    client: reqwest::Client,
    hosts: Arc<Mutex<HashMap<String, Arc<Semaphore>>>>,
}

impl Http {
    pub fn new() -> Result<Self> {
        let mut h = HeaderMap::new();
        h.insert(header::ACCEPT_LANGUAGE, HeaderValue::from_static("tr,en;q=0.8,*;q=0.5"));
        let client = reqwest::Client::builder()
            .user_agent(UA)
            .default_headers(h)
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::limited(10))
            .build()?;
        Ok(Http { client, hosts: Arc::default() })
    }

    pub async fn get(&self, url: &str) -> Result<Fetched> {
        match self.get_if_changed(url, &Validators::default()).await? {
            Reply::Ok(f) => Ok(*f),
            Reply::NotModified => Err(Error::HttpStatus(304)),
            Reply::Backoff { status, .. } => Err(Error::HttpStatus(status)),
        }
    }

    pub async fn get_if_changed(&self, url: &str, v: &Validators) -> Result<Reply> {
        let url = parse_url(url)?;
        let slot = {
            let mut m = self.hosts.lock().unwrap_or_else(|e| e.into_inner());
            m.entry(url.host_str().unwrap_or_default().to_owned()).or_insert_with(|| Arc::new(Semaphore::new(PER_HOST))).clone()
        };
        let _permit = slot.acquire_owned().await.map_err(|e| Error::Network(e.to_string()))?;

        let mut req = self.client.get(url.clone()).header(
            header::ACCEPT,
            "application/atom+xml, application/rss+xml, application/feed+json, application/xml;q=0.9, text/html;q=0.8, */*;q=0.5",
        );
        if crate::youtube::is_youtube(&url) {
            // Çerez onay sayfası yerine kanal sayfası gelsin.
            req = req.header(header::COOKIE, "SOCS=CAI");
        }
        if let Some(e) = v.etag.as_deref().and_then(|e| HeaderValue::from_str(e).ok()) {
            req = req.header(header::IF_NONE_MATCH, e);
        }
        if let Some(m) = v.last_modified.as_deref().and_then(|m| HeaderValue::from_str(m).ok()) {
            req = req.header(header::IF_MODIFIED_SINCE, m);
        }
        let res = req.send().await?;
        let status = res.status().as_u16();
        let text = |h: header::HeaderName| res.headers().get(h).and_then(|v| v.to_str().ok()).map(str::to_owned);
        match status {
            304 => return Ok(Reply::NotModified),
            200..=299 => {}
            429 | 503 => return Ok(Reply::Backoff { status, after: text(header::RETRY_AFTER).and_then(|s| retry_after(&s)) }),
            s => return Err(Error::HttpStatus(s)),
        }
        if res.content_length().is_some_and(|n| n > MAX_BODY as u64) {
            return Err(Error::TooLarge);
        }
        let mut out = Fetched {
            url: res.url().to_string(),
            content_type: text(header::CONTENT_TYPE),
            validators: Validators { etag: text(header::ETAG), last_modified: text(header::LAST_MODIFIED) },
            body: Vec::new(),
        };
        // Sıkıştırılmış gövde Content-Length'ten büyük olabilir; sınır akarken de denetlenir.
        let mut stream = res.bytes_stream();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk?;
            if out.body.len() + chunk.len() > MAX_BODY {
                return Err(Error::TooLarge);
            }
            out.body.extend_from_slice(&chunk);
        }
        Ok(Reply::Ok(Box::new(out)))
    }
}

fn retry_after(s: &str) -> Option<i64> {
    let s = s.trim();
    s.parse::<i64>().ok().or_else(|| crate::feed::parse_date(s).map(|t| t - crate::now())).filter(|n| *n > 0)
}

/// Kullanıcının yazdığı adresi düzeltir: şemasız ve `feed://` biçimleri kabul edilir.
pub fn parse_url(input: &str) -> Result<Url> {
    let s = input.trim();
    let bad = || Error::InvalidUrl(input.trim().to_owned());
    let s = s.strip_prefix("feed:").map(|r| r.trim_start_matches("//")).unwrap_or(s);
    let full = if s.starts_with("http://") || s.starts_with("https://") {
        s.to_owned()
    } else if s.contains("://") || s.starts_with("javascript:") || s.starts_with("data:") || s.starts_with("file:") {
        return Err(bad());
    } else {
        format!("https://{s}")
    };
    let u = Url::parse(&full).map_err(|_| bad())?;
    let host = u.host_str().unwrap_or_default();
    if host.is_empty() || !(host.contains('.') || host == "localhost" || host.starts_with('[')) || full.contains(char::is_whitespace) {
        return Err(bad());
    }
    Ok(u)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_input() {
        let ok = |s: &str| parse_url(s).unwrap().to_string();
        assert_eq!(ok(" ornek.com/rss "), "https://ornek.com/rss");
        assert_eq!(ok("feed://ornek.com/rss"), "https://ornek.com/rss");
        assert_eq!(ok("feed:https://ornek.com/rss"), "https://ornek.com/rss");
        assert_eq!(ok("http://localhost:8080/x"), "http://localhost:8080/x");
assert!(ok("şişli.com").starts_with("https://xn--"));
        for s in ["", "merhaba", "javascript:alert(1)", "file:///etc/passwd", "ftp://a.com", "a b.com", "data:text/html,x"] {
            assert!(parse_url(s).is_err(), "{s}");
        }
    }
}
