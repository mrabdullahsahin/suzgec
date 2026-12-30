//! Site adresinden feed bulma.

use crate::{
    error::{Error, Result},
    feed,
    net::{parse_url, Http},
    text::{collapse_ws, page_head},
    youtube::{self, Target},
};
use scraper::{Html, Selector};
use serde::Serialize;
use url::Url;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub url: String,
    pub title: String,
    pub site_url: String,
    /// Arayüzün açıklama göstereceği özel türler: `noShorts`, `comments`.
    pub note: Option<&'static str>,
}

const GUESSES: &[&str] = &["feed", "rss", "rss.xml", "feed.xml", "atom.xml", "index.xml", "feeds/posts/default"];

pub async fn discover(http: &Http, input: &str) -> Result<Vec<Candidate>> {
    let url = parse_url(input)?;
    if let Some(t) = youtube::target(&url) {
        return youtube_candidates(http, &url, t).await;
    }
    let page = http.get(url.as_str()).await?;
    let ct = page.content_type.as_deref();
    if let Ok(f) = feed::parse(&page.body, ct, &page.url) {
        return Ok(vec![Candidate { url: page.url, title: f.title, site_url: f.site_url, note: None }]);
    }
    let base = Url::parse(&page.url).map_err(|_| Error::InvalidUrl(page.url.clone()))?;
    let b = base.clone();
    let body = page.body;
    let ct = page.content_type;
    let found = tokio::task::spawn_blocking(move || links(page_head(&feed::decode(&body, ct.as_deref())), &b)).await.unwrap_or_default();
    if !found.is_empty() {
        return Ok(found);
    }
    // Site feed'ini ilan etmiyorsa alışılmış yolları dene.
    let mut tries: Vec<Url> = GUESSES.iter().filter_map(|g| base.join(&format!("/{g}")).ok()).collect();
    if let Ok(dir) = base.join("./") {
        tries.extend(["feed/", "rss.xml"].iter().filter_map(|g| dir.join(g).ok()));
    }
    tries.sort();
    tries.dedup();
    let results = futures_util::future::join_all(tries.iter().map(|u| http.get(u.as_str()))).await;
    let mut out: Vec<Candidate> = Vec::new();
    for r in results.into_iter().flatten() {
        if let Ok(f) = feed::parse(&r.body, r.content_type.as_deref(), &r.url) {
            if !out.iter().any(|c| c.url == r.url) {
                out.push(Candidate { url: r.url, title: f.title, site_url: f.site_url, note: None });
            }
        }
    }
    if out.is_empty() {
        Err(Error::NoFeedFound)
    } else {
        Ok(out)
    }
}

fn links(html: &str, base: &Url) -> Vec<Candidate> {
    let doc = Html::parse_document(html);
    let sel = Selector::parse("link[rel~=alternate][href], a[type][href]").unwrap();
    let title = doc.select(&Selector::parse("title").unwrap()).next().map(|t| collapse_ws(&t.text().collect::<String>())).unwrap_or_default();
    let mut out: Vec<Candidate> = Vec::new();
    for l in doc.select(&sel) {
        let mime = l.attr("type").unwrap_or_default().to_lowercase();
        if !["rss+xml", "atom+xml", "feed+json", "rdf+xml"].iter().any(|m| mime.contains(m)) {
            continue;
        }
        let Some(u) = l.attr("href").and_then(|h| base.join(h.trim()).ok()).filter(|u| matches!(u.scheme(), "http" | "https")) else {
            continue;
        };
        if out.iter().any(|c| c.url == u.as_str()) {
            continue;
        }
        let name = collapse_ws(l.attr("title").unwrap_or_default());
        let generic = matches!(name.to_lowercase().as_str(), "" | "rss" | "atom" | "rss 2.0" | "rss feed" | "feed");
        let note = (u.path().contains("/comments") || name.to_lowercase().contains("comment") || name.to_lowercase().contains("yorum")).then_some("comments");
        out.push(Candidate { url: u.into(), title: if generic { title.clone() } else { name }, site_url: base.to_string(), note });
    }
    // Yorum akışları sona.
    out.sort_by_key(|c| c.note.is_some());
    out
}

async fn youtube_candidates(http: &Http, url: &Url, t: Target) -> Result<Vec<Candidate>> {
    let one = |url: String, title: &str, note| Candidate { url, title: title.to_owned(), site_url: String::new(), note };
    let id = match t {
        Target::Playlist(id) => {
            let u = youtube::playlist_feed(&id);
            let title = feed_title(http, &u).await?;
            return Ok(vec![one(u, &title, None)]);
        }
        Target::Channel(id) => id,
        Target::Page(p) => {
            let page = http.get(&p).await?;
            youtube::channel_id_from_page(&String::from_utf8_lossy(&page.body)).ok_or(Error::NoFeedFound)?
        }
    };
    let full = youtube::channel_feed(&id);
    let title = feed_title(http, &full).await?;
    let mut v = vec![one(full, &title, None), one(youtube::without_shorts(&id), &title, Some("noShorts"))];
    for c in &mut v {
        c.site_url = format!("https://www.youtube.com/channel/{id}");
    }
    let _ = url;
    Ok(v)
}

async fn feed_title(http: &Http, url: &str) -> Result<String> {
    let f = http.get(url).await?;
    Ok(feed::parse(&f.body, f.content_type.as_deref(), url)?.title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_link_tags() {
        let html = r#"<head><title> Blog  Adı </title>
          <link rel="alternate" type="application/rss+xml" title="Yorumlar" href="/comments/feed/">
          <link rel="alternate" type="application/rss+xml" title="RSS" href="/feed/">
          <link rel="alternate" type="application/rss+xml" href="/feed/">
          <link rel="alternate" hreflang="en" href="/en"><link rel="alternate" type="application/atom+xml" title="Haberler" href="https://b.com/a.xml">
          <link rel="alternate" type="application/rss+xml" href="javascript:1"></head>"#;
        let c = links(html, &Url::parse("https://a.com/x/").unwrap());
        assert_eq!(c.iter().map(|c| (c.url.as_str(), c.title.as_str())).collect::<Vec<_>>(), [
            ("https://a.com/feed/", "Blog Adı"), ("https://b.com/a.xml", "Haberler"), ("https://a.com/comments/feed/", "Yorumlar")]);
        assert_eq!(c[2].note, Some("comments"));
    }
}
