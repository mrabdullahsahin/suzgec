//! RSS sunmayan siteler için kazıma: HTML + XPath 1.0 ve JSON + noktalı yol.

use crate::{
    error::{Error, Result},
    feed::{self, ensure_guid, parse_date},
    model::{FeedKind, ParsedEntry, ParsedFeed, ScrapeConfig},
    sanitize,
    text::{collapse_ws, html_to_text, too_deep},
};
use scraper::{ElementRef, Html};
use serde_json::Value as Json;
use std::{
    collections::HashMap,
    panic::{catch_unwind, AssertUnwindSafe},
};
use sxd_document::{dom, Package};
use sxd_xpath::{nodeset::Node, Context, Factory, Value, XPath};
use url::Url;

const MAX_ITEMS: usize = 300;

pub fn run(kind: FeedKind, cfg: &ScrapeConfig, body: &[u8], content_type: Option<&str>, url: &str) -> Result<ParsedFeed> {
    let base = Url::parse(url).map_err(|_| Error::InvalidUrl(url.into()))?;
    if cfg.item.trim().is_empty() {
        return Err(Error::Scrape("itemRequired".into()));
    }
    if cfg.title.trim().is_empty() && cfg.link.trim().is_empty() && cfg.content.trim().is_empty() {
        return Err(Error::Scrape("fieldRequired".into()));
    }
    let text = feed::decode(body, content_type);
    let mut out = match kind {
        FeedKind::Html => html(cfg, &text, &base)?,
        FeedKind::Json => json(cfg, &text, &base)?,
        FeedKind::Rss => return Err(Error::Scrape("kind".into())),
    };
    out.site_url = url.to_owned();
    // Aynı bağlantı sayfada iki kez geçebilir (görsel + başlık).
    let mut seen = std::collections::HashSet::new();
    out.entries.retain(|e| seen.insert(e.guid.clone()));
    Ok(out)
}

#[derive(Default)]
struct Raw {
    title: String,
    link: String,
    content: String,
    author: String,
    date: String,
    image: String,
}

fn build(r: Raw, base: &Url) -> Option<ParsedEntry> {
    let abs = |s: &str| {
        let s = s.trim();
        (!s.is_empty()).then(|| base.join(s).ok()).flatten().filter(|u| matches!(u.scheme(), "http" | "https")).map(String::from)
    };
    let link = abs(&r.link).unwrap_or_default();
    let content = sanitize::clean(&r.content, Some(if link.is_empty() { base.as_str() } else { &link }));
    let mut title = collapse_ws(&r.title);
    if title.is_empty() {
        title = crate::text::excerpt(&html_to_text(&content), 90);
    }
    if title.is_empty() && link.is_empty() {
        return None;
    }
    let mut e = ParsedEntry {
        image: abs(&r.image).or_else(|| sanitize::first_image(&content)),
        author: collapse_ws(&r.author),
        published_at: parse_date(&r.date),
        video_id: crate::youtube::video_id(&link),
        title,
        link,
        content,
        ..Default::default()
    };
    // href="#" sayfanın kendisidir; kimlik sayılırsa bütün liste tek kayda çöker.
    if e.link.split('#').next() == base.as_str().split('#').next() {
        e.guid = format!("sha256:{}", feed::hash(&[&e.title]));
    }
    ensure_guid(&mut e);
    Some(e)
}

// ------------------------------------------------------------------ HTML

fn html(cfg: &ScrapeConfig, text: &str, base: &Url) -> Result<ParsedFeed> {
    if too_deep(text) {
        return Err(Error::Scrape("pageTooComplex".into()));
    }
    let doc = Html::parse_document(text);
    let page_title = doc
        .select(&scraper::Selector::parse("title").unwrap())
        .next()
        .map(|t| collapse_ws(&t.text().collect::<String>()))
        .unwrap_or_default();
    // XPath kütüphanesi geçerli sözdizimli bazı ifadelerde panikleyebiliyor; uygulamayı düşürmesin.
    catch_unwind(AssertUnwindSafe(|| evaluate(cfg, &doc, base)))
        .unwrap_or_else(|_| Err(Error::Scrape("xpathFailed".into())))
        .map(|entries| ParsedFeed { title: page_title, entries, ..Default::default() })
}

fn compile(f: &Factory, field: &str, expr: &str) -> Result<Option<XPath>> {
    if expr.trim().is_empty() {
        return Ok(None);
    }
    match f.build(expr.trim()) {
        Ok(Some(x)) => Ok(Some(x)),
        Ok(None) => Ok(None),
        Err(e) => Err(Error::Scrape(format!("{field}: {e}"))),
    }
}

#[allow(clippy::mutable_key_type)]
fn evaluate(cfg: &ScrapeConfig, html: &Html, base: &Url) -> Result<Vec<ParsedEntry>> {
    let pkg = Package::new();
    let doc = pkg.as_document();
    let map = to_xml(html, doc);
    let ctx = Context::new();
    let f = Factory::new();
    let item = compile(&f, "item", &cfg.item)?.ok_or_else(|| Error::Scrape("itemRequired".into()))?;
    let fields = [
        compile(&f, "title", &cfg.title)?,
        compile(&f, "link", &cfg.link)?,
        compile(&f, "content", &cfg.content)?,
        compile(&f, "author", &cfg.author)?,
        compile(&f, "date", &cfg.date)?,
        compile(&f, "image", &cfg.image)?,
    ];
    let nodes = match item.evaluate(&ctx, doc.root()).map_err(|e| Error::Scrape(format!("item: {e}")))? {
        Value::Nodeset(n) => n.document_order(),
        _ => return Err(Error::Scrape("itemNotNodes".into())),
    };
    let mut out = Vec::new();
    for n in nodes.into_iter().take(MAX_ITEMS) {
        let get = |i: usize, as_html: bool| -> Result<String> {
            let Some(x) = &fields[i] else { return Ok(String::new()) };
            let v = x.evaluate(&ctx, n).map_err(|e| Error::Scrape(e.to_string()))?;
            Ok(match v {
                Value::Nodeset(set) if as_html => set.document_order().into_iter().map(|n| node_html(n, &map)).collect(),
                Value::Nodeset(set) => set.document_order_first().map(|n| n.string_value()).unwrap_or_default(),
                v => v.string(),
            })
        };
        let raw = Raw { title: get(0, false)?, link: get(1, false)?, content: get(2, true)?, author: get(3, false)?, date: get(4, false)?, image: get(5, false)? };
        out.extend(build(raw, base));
    }
    Ok(out)
}

#[allow(clippy::mutable_key_type)]
fn node_html(n: Node, map: &HashMap<dom::Element, ElementRef>) -> String {
    match n {
        Node::Element(e) => map.get(&e).map(|r| r.html()).unwrap_or_default(),
        other => sanitize::escape(&other.string_value()),
    }
}

/// HTML ağacını XPath'in çalışabildiği XML ağacına kopyalar; geri dönüş için eşleme tutar.
#[allow(clippy::mutable_key_type)] // düğümün özeti adresidir, içeriği değil
fn to_xml<'d, 'h>(html: &'h Html, doc: dom::Document<'d>) -> HashMap<dom::Element<'d>, ElementRef<'h>> {
    let valid = |s: &str| {
        s.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    let mut map = HashMap::new();
    let mut stack: Vec<(ego_tree::NodeRef<'h, scraper::Node>, Option<dom::Element<'d>>)> = vec![(*html.root_element(), None)];
    while let Some((n, parent)) = stack.pop() {
        match n.value() {
            scraper::Node::Element(e) if valid(e.name()) => {
                let el = doc.create_element(e.name());
                for (k, v) in e.attrs().filter(|(k, _)| valid(k)) {
                    el.set_attribute_value(k, v);
                }
                match parent {
                    Some(p) => p.append_child(el),
                    None => doc.root().append_child(el),
                }
                if let Some(r) = ElementRef::wrap(n) {
                    map.insert(el, r);
                }
                stack.extend(n.children().collect::<Vec<_>>().into_iter().rev().map(|c| (c, Some(el))));
            }
            scraper::Node::Text(t) => {
                if let Some(p) = parent {
                    p.append_child(doc.create_text(t));
                }
            }
            _ => {}
        }
    }
    map
}

// ------------------------------------------------------------------ JSON

fn json(cfg: &ScrapeConfig, text: &str, base: &Url) -> Result<ParsedFeed> {
    let root: Json = serde_json::from_str(text).map_err(|e| Error::Scrape(format!("json: {e}")))?;
    let items = match walk(&root, &cfg.item) {
        Some(Json::Array(a)) => a.iter().collect::<Vec<_>>(),
        // Anahtarı kimlik olan nesneler: {"1": {...}, "2": {...}}
        Some(Json::Object(o)) => o.values().collect(),
        _ => return Err(Error::Scrape("itemNotList".into())),
    };
    let entries = items
        .into_iter()
        .take(MAX_ITEMS)
        .filter_map(|i| {
            let g = |e: &str| concat(i, e);
            build(Raw { title: html_to_text(&g(&cfg.title)), link: g(&cfg.link), content: g(&cfg.content), author: g(&cfg.author), date: g(&cfg.date), image: g(&cfg.image) }, base)
        })
        .collect();
    Ok(ParsedFeed { title: base.host_str().unwrap_or_default().to_owned(), entries, ..Default::default() })
}

/// `a.b[1].c`; "$." öneki de kabul edilir.
fn walk<'j>(mut v: &'j Json, path: &str) -> Option<&'j Json> {
    let path = path.trim().strip_prefix("$.").unwrap_or(path.trim());
    if matches!(path, "." | "$") {
        return Some(v);
    }
    for part in path.split('.') {
        if part.is_empty() {
            return None;
        }
        let (key, mut idx) = match part.find('[') {
            Some(i) => part.split_at(i),
            None => (part, ""),
        };
        if !key.is_empty() {
            v = v.get(key)?;
        }
        while let Some(rest) = idx.strip_prefix('[') {
            let (n, tail) = rest.split_once(']')?;
            v = v.get(n.trim().parse::<usize>().ok()?)?;
            idx = tail;
        }
        if !idx.is_empty() {
            return None;
        }
    }
    Some(v)
}

/// `meta.title & " - " & meta.author`
fn concat(item: &Json, expr: &str) -> String {
    let mut parts = Vec::new();
    let (mut cur, mut quote) = (String::new(), None);
    for c in expr.chars() {
        match (c, quote) {
            ('"' | '\'', None) => {
                quote = Some(c);
                cur.push(c);
            }
            (c, Some(q)) if c == q => {
                quote = None;
                cur.push(c);
            }
            ('&', None) => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    parts.push(cur);
    parts
        .iter()
        .map(|p| {
            let p = p.trim();
            if p.len() >= 2 && (p.starts_with('"') && p.ends_with('"') || p.starts_with('\'') && p.ends_with('\'')) {
                return p[1..p.len() - 1].to_owned();
            }
            if p.is_empty() {
                return String::new();
            }
            match walk(item, p) {
                Some(Json::String(s)) => s.clone(),
                Some(Json::Number(n)) => n.to_string(),
                Some(Json::Bool(b)) => b.to_string(),
                _ => String::new(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"<html><head><title>Duyurular</title></head><body>
      <div class="menu"><a href="/">Ana</a></div>
      <ul><li class="haber one"><a href="/h/1"><b>Birinci</b> haber</a><time datetime="2026-12-01">1 Aralık</time><p>Özet <i>bir</i></p><img src="/1.jpg"></li>
      <li class="haber"><a href="/h/2?a=1&b=2">İkinci</a><span class="t">2 Aralık 2026</span><p>Özet iki<script>x</script></p></li>
      <li class="haber"><a href="/h/1">Birinci tekrar</a></li><li class="haber"></li></ul></body></html>"#;

    fn cfg(item: &str, title: &str, link: &str) -> ScrapeConfig {
        ScrapeConfig { item: item.into(), title: title.into(), link: link.into(), ..Default::default() }
    }
    fn go(k: FeedKind, c: &ScrapeConfig, b: &str) -> Result<ParsedFeed> {
        run(k, c, b.as_bytes(), None, "https://ornek.com/duyurular/")
    }

    #[test]
    fn xpath_scraping() {
        let c = ScrapeConfig { content: ".//p".into(), date: ".//time/@datetime | .//span[@class='t']".into(), image: ".//img/@src".into(), ..cfg("//li[contains(concat(' ', @class, ' '), ' haber ')]", ".//a", ".//a/@href") };
        let f = go(FeedKind::Html, &c, PAGE).unwrap();
        assert_eq!(f.title, "Duyurular");
        assert_eq!(f.entries.len(), 2);
        let e = &f.entries[0];
        assert_eq!((e.title.as_str(), e.link.as_str(), e.content.as_str()), ("Birinci haber", "https://ornek.com/h/1", "<p>Özet <i>bir</i></p>"));
        assert_eq!(e.image.as_deref(), Some("https://ornek.com/1.jpg"));
        assert!(e.published_at.is_some() && f.entries[1].published_at.is_some());
        assert_eq!(f.entries[1].link, "https://ornek.com/h/2?a=1&b=2");
        assert!(!f.entries[1].content.contains("script"));
    }

    #[test]
    fn xpath_errors_are_reported() {
        let err = |c: ScrapeConfig| match go(FeedKind::Html, &c, PAGE) {
            Err(Error::Scrape(m)) => m,
            o => panic!("{o:?}"),
        };
        assert_eq!(err(cfg("", "a", "")), "itemRequired");
        assert_eq!(err(cfg("//li", "", "")), "fieldRequired");
        assert!(err(cfg("//li[", ".", "")).starts_with("item"));
        assert_eq!(err(cfg("count(//li)", ".", "")), "itemNotNodes");
        assert!(go(FeedKind::Html, &cfg("//yok", ".", ""), PAGE).unwrap().entries.is_empty());
        for weird in ["//a/foo()", "$x", "//li[foo:bar]", "id('x')", "//li[position() div 0]", "/", "//@*", "//text()"] {
            let _ = go(FeedKind::Html, &cfg(weird, ".", ""), PAGE);
        }
    }

    #[test]
    fn json_scraping() {
        let j = r#"{"data":{"items":[{"meta":{"title":"Bir &amp; iki"},"links":["/a","/b"],"id":7,"ts":1798624800},{"meta":{},"links":[]}]}}"#;
        let c = ScrapeConfig { date: "ts".into(), content: "'<p>' & id & '</p>'".into(), ..cfg("data.items", "meta.title & \" & ek\"", "links[1]") };
        let f = go(FeedKind::Json, &c, j).unwrap();
        assert_eq!(f.entries[0].title, "Bir & iki & ek");
        assert_eq!(f.entries[0].link, "https://ornek.com/b");
        assert_eq!(f.entries[0].content, "<p>7</p>");
        assert_eq!(f.entries[0].published_at, Some(1798624800));
        assert_eq!(go(FeedKind::Json, &cfg("$", "t", ""), r#"[{"t":"x"}]"#).unwrap().entries.len(), 1);
        assert!(go(FeedKind::Json, &cfg("data.yok", "t", ""), j).is_err());
        assert!(go(FeedKind::Json, &cfg("a", "t", ""), "<html>").is_err());
        for p in ["a[", "a[x]", "a[0]b", "[0]", "..", "a[99999999999999999999]"] {
            assert!(walk(&serde_json::json!({"a":[1]}), p).is_none(), "{p}");
        }
    }
}
