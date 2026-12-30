//! Ham baytlardan `ParsedFeed`: karakter kodlaması, bozuk XML onarımı ve alan eşleme.

use crate::{
    error::{Error, Result},
    model::{Enclosure, ParsedEntry, ParsedFeed},
    sanitize,
    text::{collapse_ws, html_to_text},
    youtube,
};
use chrono::{DateTime, FixedOffset, Local, NaiveDate, NaiveDateTime, TimeZone};
use feed_rs::model as fr;
use regex::Regex;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

/// Tek bir kaydın gövdesi için üst sınır; bundan büyüğü makale değil, hatadır.
const MAX_CONTENT: usize = 2_000_000;

pub fn truncate(s: &str, max: usize) -> &str {
    let mut end = max.min(s.len());
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

pub fn parse(body: &[u8], content_type: Option<&str>, url: &str) -> Result<ParsedFeed> {
    let mut text = repair(&decode(body, content_type));
    if !text.starts_with('{') {
        // XML'de tanımsız &nbsp; ya da çıplak & sık görülür; ayrıştırıcı bunlarda alanı sessizce boş bırakır.
        text = fix_entities(&text);
    }
    let feed = {
        feed_rs::parser::Builder::new()
            .base_uri(Some(url))
            .sanitize_content(false)
            // Kimliği olmayan kayıtta varsayılan üretici rastgele UUID dönebiliyor; bu her
            // yenilemede kopya demektir. Boş bırakılır, aşağıda içerikten türetilir.
            .id_generator(|_, _, _| String::new())
            .timestamp_parser(|s| parse_date(s).and_then(to_zoned))
            .build()
            .parse(text.as_bytes())
            .map_err(|e| Error::NotAFeed(e.to_string()))?
    };
    Ok(convert(feed, url))
}

fn to_zoned(t: i64) -> Option<jiff::ZonedDateTime> {
    Some(jiff::Timestamp::from_second(t).ok()?.to_zoned_datetime(jiff::tz::TimeZone::UTC))
}

pub fn decode(body: &[u8], content_type: Option<&str>) -> String {
    static DECL: LazyLock<regex::bytes::Regex> = LazyLock::new(|| {
        regex::bytes::Regex::new(r#"(?i)^\s*<\?xml[^>]*?encoding\s*=\s*["']([\w.:-]+)["']"#).unwrap()
    });
    static META: LazyLock<regex::bytes::Regex> =
        LazyLock::new(|| regex::bytes::Regex::new(r#"(?i)<meta[^>]+charset\s*=\s*["']?([\w.:-]+)"#).unwrap());
    let head = &body[..body.len().min(4096)];
    let label = |b: &[u8]| encoding_rs::Encoding::for_label(b);
    // Sunucu ile belge çelişirse: UTF-8 olarak geçerliyse UTF-8'dir, etiket yanlıştır.
    let enc = encoding_rs::Encoding::for_bom(body).map(|(e, _)| e).or_else(|| {
        if std::str::from_utf8(body).is_ok() {
            return Some(encoding_rs::UTF_8);
        }
        DECL.captures(head)
            .and_then(|c| label(&c[1]))
            .or_else(|| {
                let ct = content_type?.to_lowercase();
                let cs = ct.split("charset=").nth(1)?.split(';').next()?.trim().trim_matches('"').to_owned();
                label(cs.as_bytes())
            })
            .or_else(|| META.captures(head).and_then(|c| label(&c[1])))
    });
    enc.unwrap_or(encoding_rs::UTF_8).decode(body).0.into_owned()
}

/// Metin artık UTF-8; bildirimdeki eski kodlama ve XML'de yasak denetim karakterleri kaldırılır.
fn repair(text: &str) -> String {
    static DECL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)^<\?xml.*?\?>").unwrap());
    let start = text.find(['<', '{']).unwrap_or(0);
    let body = DECL.replace(&text[start..], "");
    body.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t')).collect()
}

fn fix_entities(text: &str) -> String {
    static ENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&(#?\w*)(;?)").unwrap());
    // CDATA içindeki & işaretine dokunma.
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let (plain, tail) = match rest.find("<![CDATA[") {
            Some(i) => rest.split_at(i),
            None => (rest, ""),
        };
        out.push_str(&ENT.replace_all(plain, |c: &regex::Captures| {
            let (name, semi) = (&c[1], &c[2]);
            let ok = !semi.is_empty() && (matches!(name, "amp" | "lt" | "gt" | "quot" | "apos") || numeric(name) == Some(true));
            if ok {
                return c[0].to_owned();
            }
            if !semi.is_empty() && numeric(name) == Some(false) {
                return String::new();
            }
            if !semi.is_empty() && !name.is_empty() {
                let decoded = html_to_text(&c[0]);
                if decoded != c[0] && !decoded.starts_with('&') {
                    return if decoded.is_empty() { " ".into() } else { sanitize::escape(&decoded) };
                }
            }
            format!("&amp;{name}{semi}")
        }));
        if tail.is_empty() {
            return out;
        }
        let end = tail.find("]]>").map_or(tail.len(), |i| i + 3);
        out.push_str(&tail[..end]);
        rest = &tail[end..];
    }
}

/// `#8230` / `#x2026`: XML'in kabul ettiği bir karakter mi? Sayısal değilse `None`.
fn numeric(name: &str) -> Option<bool> {
    let n = name.strip_prefix('#')?;
    let v = match n.strip_prefix(['x', 'X']) {
        Some(h) => u32::from_str_radix(h, 16).ok()?,
        None => n.parse().ok()?,
    };
    Some(char::from_u32(v).is_some_and(|c| matches!(c, '\t' | '\n' | '\r') || (c >= ' ' && !matches!(c, '\u{fffe}' | '\u{ffff}'))))
}

fn convert(f: fr::Feed, url: &str) -> ParsedFeed {
    let site = f
        .links
        .iter()
        .find(|l| l.rel.as_deref().is_none_or(|r| r == "alternate") && l.media_type.as_deref().is_none_or(|m| m.contains("html")))
        .map(|l| l.href.clone())
        .filter(|h| h.starts_with("http"))
        .unwrap_or_default();
    ParsedFeed {
        title: f.title.map(|t| plain(&t)).unwrap_or_default(),
        description: f.description.map(|t| plain(&t)).unwrap_or_default(),
        icon: f.icon.or(f.logo).map(|i| i.uri).filter(|u| u.starts_with("http")),
        ttl_min: f.ttl.map(i64::from),
        entries: distinct(f.entries.into_iter().map(|e| entry(e, if site.is_empty() { url } else { &site })).collect()),
        site_url: site,
    }
}

fn entry(e: fr::Entry, base: &str) -> ParsedEntry {
    let link = e
        .links
        .iter()
        .find(|l| l.rel.as_deref().is_none_or(|r| r == "alternate"))
        .or(e.links.first().filter(|l| l.rel.as_deref() != Some("enclosure")))
        .map(|l| l.href.trim().to_owned())
        // Bağlantısı olmayan RSS kayıtlarında guid çoğu zaman kalıcı bağlantıdır.
        .or_else(|| Some(e.id.clone()).filter(|i| i.starts_with("http")))
        .filter(|l| l.starts_with("http"))
        .unwrap_or_default();
    let base = if link.is_empty() { base } else { &link };

    let video_id = youtube::video_id(&link);
    let body = e.content.as_ref().and_then(|c| c.body.clone()).unwrap_or_default();
    let summary = e.summary.as_ref().map(|s| (s.content.clone(), s.content_type.to_string())).unwrap_or_default();
    let media_text = e.media.iter().find_map(|m| m.description.as_ref()).map(|t| t.content.clone());
    let raw = if body.trim().len() >= summary.0.trim().len() { body } else { summary.0 };
    let raw = match media_text {
        Some(t) if raw.trim().is_empty() => sanitize::text_to_html(&t),
        _ if !raw.contains('<') && raw.contains('\n') => sanitize::text_to_html(&html_to_text_keep_lines(&raw)),
        _ => raw,
    };
    let content = sanitize::clean(truncate(&raw, MAX_CONTENT), Some(base));

    let enclosure = enclosure(&e);
    let thumb = e.media.iter().flat_map(|m| &m.thumbnails).map(|t| t.image.uri.clone()).find(|u| u.starts_with("http"));
    let media_img = e
        .media
        .iter()
        .flat_map(|m| &m.content)
        .find(|c| c.content_type.as_ref().is_some_and(|t| t.ty() == "image"))
        .and_then(|c| c.url.as_ref().map(|u| u.to_string()));
    let image = thumb.or(media_img).or_else(|| sanitize::first_image(&content));

    let mut categories: Vec<String> = Vec::new();
    for c in &e.categories {
        let name = collapse_ws(c.label.as_deref().unwrap_or(&c.term));
        if !name.is_empty() && !categories.contains(&name) && categories.len() < 40 {
            categories.push(name);
        }
    }
    let title = e.title.as_ref().map(plain).unwrap_or_default();
    let mut out = ParsedEntry {
        guid: e.id.trim().to_owned(),
        title,
        link,
        author: collapse_ws(&e.authors.iter().filter_map(|p| p.name.clone().or(p.email.clone())).collect::<Vec<_>>().join(", ")),
        content,
        categories,
        image,
        published_at: e.published.or(e.updated).map(|t| t.timestamp().as_second()),
        enclosure,
        video_id,
    };
    ensure_guid(&mut out);
    out
}

/// Kaynağın kimlik vermediği kayda, yenilemeler arasında değişmeyen bir kimlik üretir.
pub fn ensure_guid(e: &mut ParsedEntry) {
    if !e.guid.is_empty() {
        return;
    }
    e.guid = if !e.link.is_empty() {
        e.link.clone()
    } else {
        format!("sha256:{}", hash(&[&e.title, if e.title.is_empty() { &e.content } else { "" }]))
    };
}

/// Bazı kaynaklar bütün kayıtlara aynı kimliği ya da bağlantıyı verir (deprem listesi gibi);
/// bunlar tek kayda çökmesin diye yinelenen kimliklere başlığın özeti eklenir.
fn distinct(mut entries: Vec<ParsedEntry>) -> Vec<ParsedEntry> {
    let mut seen = std::collections::HashMap::<String, usize>::new();
    for e in &entries {
        *seen.entry(e.guid.clone()).or_default() += 1;
    }
    for e in entries.iter_mut().filter(|e| seen[&e.guid] > 1) {
        let h = hash(&[if e.title.is_empty() { &e.content } else { &e.title }]);
        e.guid = format!("{}#{h}", e.guid);
    }
    let mut once = std::collections::HashSet::new();
    entries.retain(|e| once.insert(e.guid.clone()));
    entries
}

pub fn hash(parts: &[&str]) -> String {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p.as_bytes());
        h.update([0]);
    }
    h.finalize().iter().take(16).map(|b| format!("{b:02x}")).collect()
}

fn html_to_text_keep_lines(s: &str) -> String {
    s.lines().map(html_to_text).collect::<Vec<_>>().join("\n")
}

fn enclosure(e: &fr::Entry) -> Option<Enclosure> {
    let duration = e.media.iter().find_map(|m| m.duration).map(|d| d.as_secs() as i64);
    let from_media = e.media.iter().flat_map(|m| &m.content).find_map(|c| {
        let mime = c.content_type.as_ref()?.to_string();
        let ok = mime.starts_with("audio/") || mime.starts_with("video/");
        let url = c.url.as_ref()?.to_string();
        (ok && url.starts_with("http")).then(|| Enclosure {
            url,
            mime,
            length: c.size.map(|s| s as i64),
            duration: c.duration.map(|d| d.as_secs() as i64).or(duration),
        })
    });
    from_media.or_else(|| {
        e.links.iter().filter(|l| l.rel.as_deref() == Some("enclosure") && l.href.starts_with("http")).find_map(|l| {
            let mime = l.media_type.clone().or_else(|| guess_audio(&l.href))?;
            (mime.starts_with("audio/") || mime.starts_with("video/")).then(|| Enclosure {
                url: l.href.clone(),
                mime,
                length: l.length.map(|s| s as i64),
                duration,
            })
        })
    })
}

fn guess_audio(url: &str) -> Option<String> {
    let path = url.split(['?', '#']).next()?.to_lowercase();
    Some(match path.rsplit('.').next()? {
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "ogg" | "opus" => "audio/ogg",
        _ => return None,
    }
    .to_owned())
}

/// Başlıkta HTML hem işaretleme hem de konu olabilir ("Vec<T> nedir?"); yalnızca açıkça
/// işaretleme ise çözülür.
fn plain(t: &fr::Text) -> String {
    static MARKUP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)&(#\d+|#x[\da-f]+|\w+);|</?(b|i|em|strong|a|span|br|p|code|sup|sub|u|cite|div)\b[^>]*>").unwrap());
    if MARKUP.is_match(&t.content) {
        html_to_text(&t.content)
    } else {
        collapse_ws(&t.content)
    }
}

/// Gerçek dünyada görülen tarih yazımları; Türkçe ve İngilizce ay adları dahil.
pub fn parse_date(input: &str) -> Option<i64> {
    let s = collapse_ws(input);
    if s.is_empty() {
        return None;
    }
    if let Ok(t) = DateTime::parse_from_rfc3339(&s).or_else(|_| DateTime::parse_from_rfc2822(&s)) {
        return Some(t.timestamp());
    }
    if s.len() >= 9 && s.chars().all(|c| c.is_ascii_digit()) {
        let n: i64 = s.parse().ok()?;
        if s.len() >= 12 {
            return Some(n / 1000);
        }
        if s.len() <= 10 {
            return Some(n);
        }
    }
    for f in ["%Y-%m-%dT%H:%M:%S%.f%#z", "%Y-%m-%d %H:%M:%S%.f%#z", "%Y-%m-%d %H:%M:%S%.f %#z", "%Y-%m-%dT%H:%M%#z"] {
        if let Ok(t) = DateTime::<FixedOffset>::parse_from_str(&s, f) {
            return Some(t.timestamp());
        }
    }
    if let Some(t) = named_month(&s) {
        return Some(t);
    }
    let norm = s.replace(',', "").replace(" - ", " ");
    for f in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M", "%d.%m.%Y %H:%M:%S", "%d.%m.%Y %H:%M", "%d/%m/%Y %H:%M:%S", "%d/%m/%Y %H:%M"] {
        if let Ok(t) = NaiveDateTime::parse_from_str(&norm, f) {
            return local(t);
        }
    }
    for f in ["%Y-%m-%d", "%Y/%m/%d", "%d.%m.%Y", "%d/%m/%Y", "%d-%m-%Y"] {
        if let Ok(d) = NaiveDate::parse_from_str(&norm, f) {
            return local(d.and_hms_opt(0, 0, 0)?);
        }
    }
    None
}

fn local(t: NaiveDateTime) -> Option<i64> {
    Local.from_local_datetime(&t).earliest().map(|t| t.timestamp())
}

/// Ay adı içeren yazımlar: "30 Aralık 2026 Çarşamba, 14:05", "December 5, 2026",
/// "Çar, 30 Ara 2026 10:00:00 +0300". Gün adı doğrulanmaz; kaynaklar sık sık yanlış yazar.
fn named_month(s: &str) -> Option<i64> {
    const MONTHS: [&[&str]; 12] = [
        &["ocak", "oca", "january", "jan"], &["subat", "sub", "february", "feb"], &["mart", "mar", "march"],
        &["nisan", "nis", "april", "apr"], &["mayis", "may"], &["haziran", "haz", "june", "jun"],
        &["temmuz", "tem", "july", "jul"], &["agustos", "agu", "august", "aug"], &["eylul", "eyl", "september", "sep", "sept"],
        &["ekim", "eki", "october", "oct"], &["kasim", "kas", "november", "nov"], &["aralik", "ara", "december", "dec"],
    ];
    let (mut month, mut nums, mut time, mut offset, mut pm) = (None, Vec::<(usize, i32)>::new(), None, None, None);
    let words = s.split([' ', ',']).flat_map(|w| {
        // "30-Dec-2026" bölünür, "GMT-5" ve "-0500" bölünmez.
        let dashed = w.starts_with(|c: char| c.is_ascii_digit()) && w.contains(char::is_alphabetic) && !w.contains(':');
        if dashed { w.split('-').collect::<Vec<_>>() } else { vec![w] }
    });
    for w in words.filter(|w| !w.is_empty()) {
        let f = crate::text::fold(w.trim_end_matches('.'));
        if let Some(m) = MONTHS.iter().position(|names| names.contains(&f.as_str())) {
            month = month.or(Some(m as u32 + 1));
        } else if w.contains(':') && w.starts_with(|c: char| c.is_ascii_digit()) {
            let end = f.find(|c: char| !matches!(c, '0'..='9' | ':' | '.')).unwrap_or(f.len());
            let mut p = f[..end].split(':').map(|x| x.split('.').next().unwrap_or("").parse::<i64>());
            time = Some((p.next()?.ok()?, p.next()?.ok()?, p.next().transpose().ok()?.unwrap_or(0)));
            match &f[end..] {
                "" => {}
                "am" => pm = Some(false),
                "pm" => pm = Some(true),
                z => offset = zone(z),
            }
        } else if matches!(f.as_str(), "am" | "pm") {
            pm = Some(f == "pm");
        } else if let Some(z) = zone(&f).filter(|_| time.is_some()) {
            offset = Some(z);
        } else {
            // "30th", "1st"
            let n = f.trim_end_matches(|c: char| c.is_alphabetic());
            if !n.is_empty() && n.len() <= 4 && n.bytes().all(|b| b.is_ascii_digit()) {
                nums.push((n.len(), n.parse().ok()?));
            }
        }
    }
    let month = month?;
    let yi = nums.iter().position(|(len, _)| *len == 4).or((nums.len() == 2).then_some(1))?;
    let (len, year) = nums.remove(yi);
    let year = if len == 4 { year } else { 2000 + year };
    let day = nums.first()?.1 as u32;
    let (mut h, m, sec) = time.unwrap_or((0, 0, 0));
    match pm {
        Some(true) if h < 12 => h += 12,
        Some(false) if h == 12 => h = 0,
        _ => {}
    }
    if !(0..=24).contains(&h) || !(0..60).contains(&m) || !(0..=60).contains(&sec) {
        return None;
    }
    // 24:00 ertesi günün başıdır; toplama bunu kendiliğinden verir.
    let at = NaiveDate::from_ymd_opt(year, month, day)?.and_hms_opt(0, 0, 0)? + chrono::Duration::seconds(h * 3600 + m * 60 + sec);
    match offset {
        Some(o) => Some(at.and_utc().timestamp() - o),
        None => local(at),
    }
}

/// Saat dilimi, saniye olarak. Anlamı ülkeye göre değişen kısaltmalar (IST gibi) bilinmez sayılır.
fn zone(s: &str) -> Option<i64> {
    let s = s.trim_matches(['(', ')']);
    let hours = match s {
        "z" | "ut" | "utc" | "gmt" => 0,
        "est" => -5, "edt" => -4, "cst" => -6, "cdt" => -5, "mst" => -7, "mdt" => -6, "pst" => -8, "pdt" => -7,
        "bst" | "cet" => 1, "cest" | "eet" => 2, "eest" | "trt" | "msk" => 3, "jst" => 9,
        _ => {
            let num = s.strip_prefix("gmt").or(s.strip_prefix("utc")).unwrap_or(s);
            let sign = match num.as_bytes().first()? {
                b'+' => 1,
                b'-' => -1,
                _ => return None,
            };
            let d: String = num[1..].chars().filter(|c| *c != ':').collect();
            if d.is_empty() || d.len() > 4 || !d.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let n: i64 = d.parse().ok()?;
            let (h, m) = if d.len() > 2 { (n / 100, n % 100) } else { (n, 0) };
            return (h <= 14 && m < 60).then_some(sign * (h * 3600 + m * 60));
        }
    };
    Some(hours * 3600)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rss(items: &str) -> String {
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\"><channel><title>Örnek &amp; Deneme</title><link>https://ornek.com</link>{items}</channel></rss>")
    }
    fn p(s: &str) -> ParsedFeed {
        parse(s.as_bytes(), None, "https://ornek.com/rss").unwrap()
    }

    #[test]
    fn basic_rss() {
        let f = p(&rss("<item><title>Bir &lt;b&gt;iki&lt;/b&gt;</title><link>https://ornek.com/1</link><guid>g1</guid><pubDate>Wed, 30 Dec 2026 10:00:00 +0300</pubDate><category>Yapay Zekâ</category><description>özet</description><content:encoded><![CDATA[<p>uzun <img src=\"/a.png\"> içerik</p>]]></content:encoded></item>"));
        assert_eq!(f.title, "Örnek & Deneme");
        assert_eq!(f.site_url, "https://ornek.com/");
        let e = &f.entries[0];
        assert_eq!((e.title.as_str(), e.guid.as_str()), ("Bir iki", "g1"));
        assert_eq!(e.published_at, Some(1798614000));
        assert_eq!(e.categories, ["Yapay Zekâ"]);
        assert_eq!(e.image.as_deref(), Some("https://ornek.com/a.png"));
        assert!(e.content.starts_with("<p>uzun"));
    }

    #[test]
    fn missing_guid_is_stable_between_refreshes() {
        let s = rss("<item><title>Kimliksiz</title></item><item><description>yalnız gövde</description></item><item><title>a</title><link>https://ornek.com/x</link></item>");
        let (a, b) = (p(&s), p(&s));
        let ids: Vec<_> = a.entries.iter().map(|e| e.guid.clone()).collect();
        assert_eq!(ids, b.entries.iter().map(|e| e.guid.clone()).collect::<Vec<_>>());
        assert!(ids.iter().all(|i| !i.is_empty()) && ids[0] != ids[1]);
        assert_eq!(ids[2], "https://ornek.com/x");
    }

    #[test]
    fn turkish_legacy_encodings() {
        for (decl, header) in [("windows-1254", None), ("iso-8859-9", None), ("", Some("text/xml; charset=windows-1254"))] {
            let d = if decl.is_empty() { "<?xml version=\"1.0\"?>".to_owned() } else { format!("<?xml version=\"1.0\" encoding=\"{decl}\"?>") };
            let s = format!("{d}<rss version=\"2.0\"><channel><title>Şişli ğüışöç İĞ</title></channel></rss>");
            let (bytes, _, bad) = encoding_rs::WINDOWS_1254.encode(&s);
            assert!(!bad);
            assert_eq!(parse(&bytes, header, "https://a.com").unwrap().title, "Şişli ğüışöç İĞ");
        }
        // Yanlış etiketlenmiş UTF-8
        let s = "<?xml version=\"1.0\" encoding=\"iso-8859-9\"?><rss version=\"2.0\"><channel><title>Şişli</title></channel></rss>";
        assert_eq!(p(s).title, "Şişli");
    }

    #[test]
    fn tolerates_broken_xml() {
        let s = format!("\n\n  \u{feff}{}", rss("<item><title>A&nbsp;B & C &hellip; \u{8}</title><link>https://ornek.com/?a=1&b=2</link></item>"));
        let f = p(&s);
        assert_eq!(f.entries[0].title, "A B & C …");
        assert_eq!(f.entries[0].link, "https://ornek.com/?a=1&b=2");
        for bad in ["", "<html><body>x</body></html>", "düz metin", "{\"a\":1}", "<rss"] {
            assert!(parse(bad.as_bytes(), None, "https://a.com").is_err(), "{bad}");
        }
    }

    #[test]
    fn code_in_titles_survives() {
        assert_eq!(p(&rss("<item><title>Vec&lt;T&gt; nedir?</title></item>")).entries[0].title, "Vec<T> nedir?");
    }

    #[test]
    fn podcasts() {
        let f = p(&rss("<item><title>Bölüm 1</title><enclosure url=\"https://ornek.com/1.mp3\" length=\"123\" type=\"audio/mpeg\"/><itunes:title>B1</itunes:title><itunes:duration>01:02:03</itunes:duration></item>"));
        let e = f.entries[0].enclosure.as_ref().unwrap();
        assert_eq!((e.url.as_str(), e.mime.as_str(), e.duration), ("https://ornek.com/1.mp3", "audio/mpeg", Some(3723)));
    }

    #[test]
    fn youtube_atom() {
        let s = r#"<?xml version="1.0" encoding="UTF-8"?><feed xmlns:yt="http://www.youtube.com/xml/schemas/2015" xmlns:media="http://search.yahoo.com/mrss/" xmlns="http://www.w3.org/2005/Atom"><title>Kanal</title><link rel="alternate" href="https://www.youtube.com/channel/UCsXVk37bltHxD1rDPwtNM8Q"/><entry><id>yt:video:dQw4w9WgXcQ</id><yt:videoId>dQw4w9WgXcQ</yt:videoId><title>Video</title><link rel="alternate" href="https://www.youtube.com/watch?v=dQw4w9WgXcQ"/><author><name>Kanal</name></author><published>2026-12-01T10:00:00+00:00</published><media:group><media:title>Video</media:title><media:content url="https://www.youtube.com/v/dQw4w9WgXcQ?version=3" type="application/x-shockwave-flash" width="640" height="390"/><media:thumbnail url="https://i1.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg" width="480" height="360"/><media:description>Satır 1
https://ornek.com/a</media:description></media:group></entry></feed>"#;
        let e = &p(s).entries[0];
        assert_eq!(e.video_id.as_deref(), Some("dQw4w9WgXcQ"));
        assert_eq!(e.image.as_deref(), Some("https://i1.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg"));
        assert!(e.content.contains("Satır 1<br>") && e.content.contains("href=\"https://ornek.com/a\""), "{}", e.content);
        assert!(e.enclosure.is_none());
    }

    #[test]
    fn json_feed_and_atom() {
        let j = r#"{"version":"https://jsonfeed.org/version/1.1","title":"J","home_page_url":"https://j.com","items":[{"id":"1","url":"https://j.com/1","title":"T","content_html":"<p>x</p>","date_published":"2026-01-02T03:04:05Z"}]}"#;
        assert_eq!(p(j).entries[0].title, "T");
        let a = r#"<feed xmlns="http://www.w3.org/2005/Atom"><title>A</title><entry><id>1</id><title type="html">x &amp;amp; y</title><updated>2026-01-02T03:04:05Z</updated><content type="xhtml"><div xmlns="http://www.w3.org/1999/xhtml"><p>gövde</p></div></content></entry></feed>"#;
        let f = p(a);
        assert_eq!(f.entries[0].title, "x & y");
        assert!(f.entries[0].content.contains("gövde"));
        assert_eq!(f.entries[0].published_at, Some(1767323045));
    }

    #[test]
    fn dates() {
        let d = |s: &str| parse_date(s).map(|t| Local.timestamp_opt(t, 0).unwrap().format("%Y-%m-%d %H:%M").to_string());
        for (s, want) in [
            ("30 Aralık 2026", "2026-12-30 00:00"), ("30 Aralık 2026 Çarşamba, 14:05", "2026-12-30 14:05"), ("30.12.2026 14:05", "2026-12-30 14:05"),
            ("December 30, 2026", "2026-12-30 00:00"), ("1st Jan 2026", "2026-01-01 00:00"), ("30 Ağu. 2026", "2026-08-30 00:00"),
            ("2026-12-30", "2026-12-30 00:00"), ("30/12/2026", "2026-12-30 00:00"), ("4 Eylül 2026 Saat 09:30", "2026-09-04 09:30"),
        ] {
            assert_eq!(d(s).as_deref(), Some(want), "{s}");
        }
        assert_eq!(parse_date("1798624800"), Some(1798624800));
        assert_eq!(parse_date("1798624800000"), Some(1798624800));
        assert_eq!(parse_date("Wed, 30 Dec 2026 10:00:00 GMT"), Some(1798624800));
        assert_eq!(parse_date("dün"), None);
        assert_eq!(parse_date(""), None);
    }
}
