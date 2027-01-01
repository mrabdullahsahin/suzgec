//! Sorgu sonuçlarını RSS, HTML ya da OPML olarak dışa aktarma.

use crate::{
    error::Result,
    model::{Entry, EntryFilter},
    sanitize::escape,
    store,
};
use chrono::{TimeZone, Utc};
use rusqlite::Connection;

const LIMIT: u32 = 200;

fn entries(c: &Connection, f: &EntryFilter) -> Result<Vec<Entry>> {
    let f = EntryFilter { limit: Some(f.limit.unwrap_or(LIMIT)), ..f.clone() };
    store::list_entries(c, &f)?.entries.iter().map(|r| store::entry(c, r.id)).collect()
}

fn rfc2822(t: i64) -> String {
    Utc.timestamp_opt(t, 0).single().map(|d| d.to_rfc2822()).unwrap_or_default()
}

/// CDATA içinde "]]>" bölünmezse belge erken kapanır.
fn cdata(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t')).collect();
    format!("<![CDATA[{}]]>", s.replace("]]>", "]]]]><![CDATA[>"))
}

pub fn rss(c: &Connection, title: &str, f: &EntryFilter) -> Result<String> {
    let mut o = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n<channel>\n<title>{0}</title>\n<link>https://github.com/mrabdullahsahin/suzgec</link>\n<description>{0}</description>\n<generator>Süzgeç</generator>\n",
        escape(title)
    );
    for e in entries(c, f)? {
        o += "<item>";
        o += &format!("<title>{}</title>", cdata(&e.row.title));
        if !e.row.link.is_empty() {
            o += &format!("<link>{}</link>", escape(&e.row.link));
        }
        o += &format!("<guid isPermaLink=\"false\">suzgec:{}</guid><pubDate>{}</pubDate>", e.row.id, rfc2822(e.row.published_at));
        o += &format!("<source>{}</source>", cdata(&e.row.feed_title)).replace("<source>", "<dc:source>").replace("</source>", "</dc:source>");
        if !e.row.author.is_empty() {
            o += &format!("<dc:creator>{}</dc:creator>", cdata(&e.row.author));
        }
        for k in &e.categories {
            o += &format!("<category>{}</category>", cdata(k));
        }
        if let Some(x) = &e.enclosure {
            o += &format!("<enclosure url=\"{}\" type=\"{}\" length=\"{}\"/>", escape(&x.url), escape(&x.mime), x.length.unwrap_or(0));
        }
        o += &format!("<content:encoded>{}</content:encoded></item>\n", cdata(e.full_content.as_deref().unwrap_or(&e.content)));
    }
    Ok(o + "</channel>\n</rss>\n")
}

pub fn html(c: &Connection, title: &str, f: &EntryFilter) -> Result<String> {
    let mut o = format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src https: http:; media-src https: http:; style-src 'unsafe-inline'\"><title>{0}</title><style>body{{max-width:68ch;margin:3rem auto;padding:0 1.25rem;font:17px/1.6 system-ui,sans-serif;color:#16203a}}article{{border-top:1px solid #cdd5e6;padding:1.5rem 0}}h2{{line-height:1.25;margin:0 0 .25rem}}small{{color:#56617c}}img,video{{max-width:100%;height:auto}}a{{color:#1d3fa8}}pre{{overflow:auto}}</style></head><body><h1>{0}</h1>\n",
        escape(title)
    );
    for e in entries(c, f)? {
        let t = escape(&e.row.title);
        let head = if e.row.link.starts_with("http") { format!("<a href=\"{}\">{t}</a>", escape(&e.row.link)) } else { t };
        let date = Utc.timestamp_opt(e.row.published_at, 0).single().map(|d| d.format("%Y-%m-%d %H:%M UTC").to_string()).unwrap_or_default();
        o += &format!(
            "<article><h2>{head}</h2><small>{} · {date}</small>{}</article>\n",
            escape(&e.row.feed_title),
            e.full_content.as_deref().unwrap_or(&e.content)
        );
    }
    Ok(o + "</body></html>\n")
}
