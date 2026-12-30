//! Makalenin tamamını web sayfasından çıkarma.

use crate::{
    error::{Error, Result},
    feed::decode,
    net::Http,
    sanitize,
    text::{html_to_text, too_deep},
};
use dom_smoothie::{Config, Readability};
use std::panic::{catch_unwind, AssertUnwindSafe};

pub async fn fetch(http: &Http, url: &str) -> Result<String> {
    let page = http.get(url).await?;
    if page.content_type.as_deref().is_some_and(|c| !c.contains("html") && !c.contains("xml")) {
        return Err(Error::Invalid("notHtml".into()));
    }
    tokio::task::spawn_blocking(move || extract(&decode(&page.body, page.content_type.as_deref()), &page.url))
        .await
        .map_err(|e| Error::Invalid(e.to_string()))?
}

pub fn extract(html: &str, url: &str) -> Result<String> {
    let none = || Error::Invalid("noArticle".into());
    if too_deep(html) {
        return Err(none());
    }
    // Tembel görsellerin adresi ayıklanmadan önce de korunmalı; temizleyici sonra çözer.
    let cfg = Config { max_elements_to_parse: 60_000, ..Default::default() };
    let body = catch_unwind(AssertUnwindSafe(|| {
        let mut r = Readability::new(html, Some(url), Some(cfg)).ok()?;
        Some(r.parse().ok()?.content.to_string())
    }))
    .ok()
    .flatten()
    .ok_or_else(none)?;
    let clean = sanitize::clean(&body, Some(url));
    if html_to_text(&clean).chars().count() < 80 {
        return Err(none());
    }
    Ok(clean)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_article_and_drops_chrome() {
        let p = "Bu paragraf yeterince uzun olsun diye yazılmış, içinde virgül olan, sıradan bir haber metnidir. ".repeat(4);
        let html = format!("<html><head><title>T</title></head><body><nav><a href=/>Menü öğesi</a></nav><article><h1>Başlık</h1><p>{p}</p><p>{p}</p><img src='/r.jpg'><script>alert(1)</script></article><footer>Telif hakkı</footer></body></html>");
        let out = extract(&html, "https://ornek.com/a/b").unwrap();
        assert!(out.contains("sıradan bir haber") && out.contains("https://ornek.com/r.jpg"), "{out}");
        assert!(!out.contains("Menü öğesi") && !out.contains("script") && !out.contains("Telif"));
        assert!(extract("<html><body>kısa</body></html>", "https://a.com").is_err());
    }
}
