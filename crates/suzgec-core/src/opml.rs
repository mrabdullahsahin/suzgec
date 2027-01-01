//! OPML içe/dışa aktarma. Kazıma ayarları FreshRSS'in ad alanıyla taşınır.

use crate::{
    error::{Error, Result},
    model::{FeedKind, NewFeed, ScrapeConfig},
    net::parse_url,
    sanitize::escape,
    store,
};
use quick_xml::{events::Event, Reader};
use rusqlite::Connection;
use serde::Serialize;

const FRSS: &str = "https://freshrss.org/opml";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Outline {
    pub category: Option<String>,
    pub title: String,
    pub url: String,
    pub site_url: String,
    pub kind: FeedKind,
    pub scrape: Option<ScrapeConfig>,
}

#[derive(Debug, Serialize, Default, PartialEq)]
pub struct ImportReport {
    pub added: usize,
    pub skipped: usize,
    pub invalid: usize,
}

pub fn parse(bytes: &[u8]) -> Result<Vec<Outline>> {
    let text = crate::feed::decode(bytes, None);
    let text = text.trim_start_matches('\u{feff}');
    let mut r = Reader::from_str(text);
    r.config_mut().check_end_names = false;
    r.config_mut().allow_unmatched_ends = true;
    let mut out = Vec::new();
    let mut groups: Vec<Option<String>> = Vec::new();
    let mut seen_opml = false;
    loop {
        let (ev, empty) = match r.read_event().map_err(|e| Error::Opml(e.to_string()))? {
            Event::Eof => break,
            Event::Start(e) => (e, false),
            Event::Empty(e) => (e, true),
            Event::End(e) if e.local_name().as_ref().eq_ignore_ascii_case("outline") => {
                groups.pop();
                continue;
            }
            _ => continue,
        };
        let name = ev.local_name().as_ref().to_ascii_lowercase();
        if name == "opml" {
            seen_opml = true;
        }
        if name != "outline" {
            continue;
        }
        let mut a = std::collections::HashMap::new();
        for at in ev.attributes().with_checks(false).flatten() {
            let key = at.key.local_name().as_ref().to_lowercase();
            let raw = at.value.to_string();
            // Kaçışlanmamış & içeren dosyalar yaygın; çözülemezse olduğu gibi al.
            let val = quick_xml::escape::unescape(&raw).map(|v| v.into_owned()).unwrap_or(raw);
            a.insert(key, val);
        }
        let mut take = |k: &str| a.remove(k).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
        let title = take("title").or_else(|| take("text"));
        match take("xmlurl") {
            Some(url) => {
                let kind = match take("type").unwrap_or_default().to_lowercase().as_str() {
                    "html+xpath" => FeedKind::Html,
                    "json+dotnotation" => FeedKind::Json,
                    _ => FeedKind::Rss,
                };
                let pre = if kind == FeedKind::Html { "xpath" } else { "json" };
                let mut f = |n: &str| take(&format!("{pre}item{n}")).unwrap_or_default();
                let scrape = (kind != FeedKind::Rss).then(|| ScrapeConfig {
                    title: f("title"),
                    link: f("uri"),
                    content: f("content"),
                    author: f("author"),
                    date: f("timestamp"),
                    image: f("thumbnail"),
                    item: f(""),
                });
                let category = groups.iter().rev().flatten().next().cloned().or_else(|| take("category").map(|c| c.trim_start_matches('/').to_owned()));
                out.push(Outline { category, title: title.unwrap_or_default(), url, site_url: take("htmlurl").unwrap_or_default(), kind, scrape });
                if !empty {
                    groups.push(None);
                }
            }
            None if !empty => groups.push(title),
            None => {}
        }
    }
    if !seen_opml && out.is_empty() {
        return Err(Error::Opml("notOpml".into()));
    }
    Ok(out)
}

pub fn import(c: &mut Connection, bytes: &[u8]) -> Result<ImportReport> {
    let mut rep = ImportReport::default();
    let list = parse(bytes)?;
    let tx = c.transaction()?;
    for o in list {
        let Ok(url) = parse_url(&o.url) else {
            rep.invalid += 1;
            continue;
        };
        let category_id = o.category.as_deref().map(|n| store::ensure_category(&tx, n)).transpose()?;
        let site_url = if o.site_url.starts_with("http") { o.site_url } else { String::new() };
        match store::add_feed(&tx, &NewFeed { url: url.into(), title: o.title, site_url, category_id, kind: o.kind, scrape: o.scrape }) {
            Ok(_) => rep.added += 1,
            Err(Error::Duplicate(_)) => rep.skipped += 1,
            Err(e) => return Err(e),
        }
    }
    tx.commit()?;
    Ok(rep)
}

pub fn export(c: &Connection) -> Result<String> {
    let cats = store::categories(c)?;
    let feeds = store::feeds(c)?;
    let mut o = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\" xmlns:frss=\"{FRSS}\">\n  <head><title>Süzgeç</title><dateCreated>{}</dateCreated></head>\n  <body>\n",
        chrono::Utc::now().to_rfc2822()
    );
    let line = |f: &crate::model::Feed, pad: &str| {
        let mut s = format!("{pad}<outline text=\"{0}\" title=\"{0}\"", escape(&f.title));
        let (ty, pre) = match f.kind {
            FeedKind::Rss => ("rss", ""),
            FeedKind::Html => ("HTML+XPath", "xPath"),
            FeedKind::Json => ("JSON+DotNotation", "json"),
        };
        s += &format!(" type=\"{ty}\" xmlUrl=\"{}\"", escape(&f.url));
        if !f.site_url.is_empty() {
            s += &format!(" htmlUrl=\"{}\"", escape(&f.site_url));
        }
        if let Some(k) = &f.scrape {
            for (n, v) in [("", &k.item), ("Title", &k.title), ("Uri", &k.link), ("Content", &k.content), ("Author", &k.author), ("Timestamp", &k.date), ("Thumbnail", &k.image)] {
                if !v.is_empty() {
                    s += &format!(" frss:{pre}Item{n}=\"{}\"", escape(v));
                }
            }
        }
        s + "/>\n"
    };
    for k in &cats {
        let mine: Vec<_> = feeds.iter().filter(|f| f.category_id == Some(k.id)).collect();
        if mine.is_empty() {
            continue;
        }
        o += &format!("    <outline text=\"{0}\" title=\"{0}\">\n", escape(&k.name));
        mine.iter().for_each(|f| o += &line(f, "      "));
        o += "    </outline>\n";
    }
    feeds.iter().filter(|f| f.category_id.is_none()).for_each(|f| o += &line(f, "    "));
    Ok(o + "  </body>\n</opml>\n")
}
