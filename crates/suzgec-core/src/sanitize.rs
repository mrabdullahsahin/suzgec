//! Feed HTML'i güvenilmez veridir. Veritabanına yalnızca buradan geçen içerik yazılır.

use ammonia::{Builder, UrlRelative};
use regex::{Captures, Regex};
use std::{collections::HashSet, sync::LazyLock};
use url::Url;

/// Yalnızca açılışları saymak için kullanılan bilinen piksel sunucuları.
const TRACKERS: &[&str] = &[
    "feeds.feedburner.com/~r/", "feeds.feedburner.com/~ff/", "pixel.wp.com", "stats.wordpress.com", "pixel.quantserve.com",
    "www.google-analytics.com", "b.scorecardresearch.com", "sb.scorecardresearch.com", "ad.doubleclick.net", "pheedo.com",
    "rss.buysellads.com", "feedads.g.doubleclick.net", "www.facebook.com/tr", "piwik.php", "matomo.php", "/count.gif", "/pixel.gif",
    "open.substack.com/pub/pixel", "medium.com/_/stat",
];

static IFRAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?is)<(?:iframe|embed)\b[^>]*?\ssrc\s*=\s*(?:"([^"]*)"|'([^']*)')[^>]*>"#).unwrap());
static IMG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<img((?:\s+[\w-]+(?:="[^"]*")?)*)\s*/?>"#).unwrap());
static ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"([\w-]+)="([^"]*)""#).unwrap());

pub fn clean(html: &str, base: Option<&str>) -> String {
    if html.trim().is_empty() {
        return String::new();
    }
    if crate::text::too_deep(html) {
        return text_to_html(&crate::text::strip_tags(html));
    }
    let base = base.and_then(|b| Url::parse(b).ok()).filter(|u| matches!(u.scheme(), "http" | "https"));
    // Gömülü oynatıcılar yerine bağlantı kalır; çıktı aşağıda yine temizlenir.
    let html = IFRAME.replace_all(html, |c: &Captures| {
        let src = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        let href = youtube_embed_to_watch(src).unwrap_or_else(|| src.to_owned());
        let href = if let Some(rest) = href.strip_prefix("//") { format!("https://{rest}") } else { href };
        if !href.starts_with("http") {
            return String::new();
        }
        let href = href.replace('"', "%22").replace('<', "%3C").replace('>', "%3E");
        format!("<p><a href=\"{href}\">{href}</a></p>")
    });

    let mut b = Builder::default();
    b.add_tags(["figure", "figcaption", "video", "audio", "source"])
        .rm_tags(["map", "area"])
        .add_tag_attributes("img", ["data-src", "data-lazy-src", "data-original"])
        .add_tag_attributes("video", ["src", "poster", "controls", "width", "height"])
        .add_tag_attributes("audio", ["src", "controls"])
        .add_tag_attributes("source", ["src", "type"])
        .add_tag_attributes("ol", ["start"])
        .add_tag_attributes("code", ["class"])
        .rm_generic_attributes(["title"])
        .set_tag_attribute_value("video", "controls", "")
        .set_tag_attribute_value("audio", "controls", "")
        .url_schemes(HashSet::from(["http", "https", "mailto", "tel"]))
        .url_relative(match &base {
            Some(u) => UrlRelative::RewriteWithBase(u.clone()),
            None => UrlRelative::Deny,
        })
        .link_rel(Some("noopener noreferrer"))
        .strip_comments(true);
    let clean = b.clean(&html).to_string();
    IMG.replace_all(&clean, |c: &Captures| image(&c[1], base.as_ref())).into_owned()
}

fn image(attrs: &str, base: Option<&Url>) -> String {
    let get = |name: &str| ATTR.captures_iter(attrs).find(|c| &c[1] == name).map(|c| c[2].to_owned());
    let tiny = |v: Option<String>| v.and_then(|v| v.trim_end_matches("px").parse::<f32>().ok()).is_some_and(|n| n <= 2.0);
    // Tembel yüklenen görsellerde gerçek adres data-* içindedir, src ise yer tutucu.
    let lazy = ["data-src", "data-lazy-src", "data-original"].iter().find_map(|a| get(a));
    let raw = match (lazy, get("src")) {
        (Some(l), _) if !l.is_empty() => l,
        (_, Some(s)) => s,
        _ => return String::new(),
    };
    let raw = raw.replace("&amp;", "&");
    let url = match base {
        Some(b) => b.join(&raw).ok(),
        None => Url::parse(&raw).ok(),
    };
    let Some(url) = url.filter(|u| matches!(u.scheme(), "http" | "https")) else {
        return String::new();
    };
    if tiny(get("width")) || tiny(get("height")) || is_tracker(url.as_str()) {
        return String::new();
    }
    let mut out = format!("<img src=\"{}\" loading=\"lazy\"", escape(url.as_str()));
    for a in ["alt", "width", "height"] {
        if let Some(v) = get(a) {
            // Değer ammonia tarafından kaçışlanmış halde geliyor.
            out.push_str(&format!(" {a}=\"{v}\""));
        }
    }
    out.push('>');
    out
}

pub fn is_tracker(url: &str) -> bool {
    TRACKERS.iter().any(|t| url.contains(t))
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Düz metni paragraflı HTML'e çevirir (YouTube açıklamaları gibi).
pub fn text_to_html(text: &str) -> String {
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"https?://[^\s<>"]+[^\s<>".,;:!?)\]]"#).unwrap());
    let body = escape(text.trim());
    let body = LINK.replace_all(&body, |c: &Captures| format!("<a href=\"{0}\">{0}</a>", &c[0]));
    body.split("\n\n")
        .filter(|p| !p.trim().is_empty())
        .map(|p| format!("<p>{}</p>", p.trim().replace('\n', "<br>")))
        .collect()
}

pub fn first_image(clean_html: &str) -> Option<String> {
    IMG.captures(clean_html)
        .and_then(|c| ATTR.captures_iter(c.get(1)?.as_str()).find(|a| &a[1] == "src").map(|a| a[2].replace("&amp;", "&")))
}

fn youtube_embed_to_watch(src: &str) -> Option<String> {
    let id = crate::youtube::video_id(src)?;
    Some(format!("https://www.youtube.com/watch?v={id}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    const B: Option<&str> = Some("https://ornek.com/blog/yazi");

    #[test]
    fn removes_every_script_vector() {
        let attacks = [
            "<script>alert(1)</script>", "<img src=x onerror=alert(1)>", "<a href='javascript:alert(1)'>x</a>",
            "<a href=' java\nscript:alert(1)'>x</a>", "<svg onload=alert(1)><script>1</script></svg>",
            "<iframe src='javascript:alert(1)'></iframe>", "<iframe srcdoc='<script>alert(1)</script>'></iframe>",
            "<iframe src=\"https://a.com/&quot; onload=&quot;alert(1)\"></iframe>",
            "<math><mi//xlink:href=\"data:x,<script>alert(1)</script>\">", "<style>@import 'x'</style>",
            "<div style='background:url(javascript:alert(1))'>x</div>", "<form action='https://evil'><input name=p></form>",
            "<base href='https://evil'>", "<meta http-equiv=refresh content='0;url=https://evil'>", "<object data=x></object>",
            "<img src=\"https://a.com/a.png\" alt=\"&quot; onerror=&quot;alert(1)\">", "<img data-src='javascript:alert(1)' src='https://a.com/b.png'>",
            "<video src='https://a.com/v.mp4' onplay=alert(1)></video>", "<a href='data:text/html,<script>1</script>'>x</a>",
            "<noscript><p title=\"</noscript><img src=x onerror=alert(1)>\">", "<img src=\"https://a.com/x.png\" data-src=\"&quot;&gt;&lt;script&gt;\">",
        ];
        for a in attacks {
            let out = clean(a, B);
            // Çıktıyı yeniden ayrıştırıp öznitelikleri denetle; metin araması yanıltıcı olur.
            let doc = scraper::Html::parse_fragment(&out);
            for el in doc.tree.nodes().filter_map(|n| n.value().as_element()) {
                assert!(!matches!(el.name(), "script" | "iframe" | "style" | "object" | "form" | "input" | "base" | "meta" | "svg" | "math"), "{a} -> {out}");
                for (k, v) in el.attrs() {
                    assert!(!k.starts_with("on") && k != "style" && k != "srcdoc", "{a} -> {out}");
                    let v = v.to_lowercase();
                    assert!(!v.starts_with("javascript:") && !v.starts_with("data:"), "{a} -> {out}");
                }
            }
        }
    }

    #[test]
    fn resolves_relative_urls_and_hardens_links() {
        let out = clean("<a href='/hakkinda'>x</a><img src='g/1.png' alt='Bir &amp; iki'>", B);
        assert!(out.contains(r#"href="https://ornek.com/hakkinda" rel="noopener noreferrer""#), "{out}");
        assert!(out.contains(r#"<img src="https://ornek.com/blog/g/1.png" loading="lazy" alt="Bir &amp; iki">"#), "{out}");
    }

    #[test]
    fn drops_tracking_pixels_only() {
        let out = clean(
            r#"<img src="https://a.com/p.gif" width="1" height="1"><img src="https://pixel.wp.com/b.gif?x=1"><img src="https://a.com/foto.jpg?a=1&b=2" width="800">"#,
            B,
        );
        assert_eq!(out.matches("<img").count(), 1);
        assert_eq!(first_image(&out).unwrap(), "https://a.com/foto.jpg?a=1&b=2");
    }

    #[test]
    fn lazy_images_and_embeds() {
        let out = clean(r#"<img src="data:image/gif;base64,R0" data-src="/a.jpg"><iframe width=1 src="//www.youtube.com/embed/dQw4w9WgXcQ?rel=0"></iframe>"#, B);
        assert!(out.contains("https://ornek.com/a.jpg"), "{out}");
        assert!(out.contains(r#"href="https://www.youtube.com/watch?v=dQw4w9WgXcQ""#), "{out}");
    }

    #[test]
    fn plain_text_becomes_paragraphs() {
        assert_eq!(text_to_html("a < b\nc\n\nhttps://x.com/a?b=1."), "<p>a &lt; b<br>c</p><p><a href=\"https://x.com/a?b=1\">https://x.com/a?b=1</a>.</p>");
    }

    #[test]
    fn deep_nesting_does_not_overflow() {
        let s = "<div>".repeat(50_000) + "x";
        assert!(clean(&s, B).contains('x'));
        assert_eq!(crate::text::html_to_text(&s), "x");
    }
}
