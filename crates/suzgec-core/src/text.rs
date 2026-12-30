//! Arama ve karşılaştırma için metin yardımcıları.

use ego_tree::iter::Edge;
use scraper::Node;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Metni aramaya uygun hale getirir: küçük harf, aksansız ve Türkçe i/ı/İ/I eşlenmiş.
///
/// SQLite'ın `unicode61` ayırıcısı "IŞIK" ile "ışık" kelimelerini farklı sayar;
/// bu yüzden hem dizine yazarken hem sorgularken aynı katlama uygulanır.
pub fn fold(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.nfd() {
        match c {
            'ı' | 'I' | 'İ' => out.push('i'),
            'ß' => out.push_str("ss"),
            c if is_combining_mark(c) => {}
            c if c.is_ascii() => out.push(c.to_ascii_lowercase()),
            c => out.extend(c.to_lowercase().filter(|c| !is_combining_mark(*c))),
        }
    }
    out
}

/// Katlanmış metnin harf ve rakamdan oluşan parçaları.
pub fn tokens(input: &str) -> Vec<String> {
    fold(input)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn collapse_ws(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// HTML'i düz metne çevirir. Blok etiketleri kelimeleri birbirine yapıştırmasın diye boşluk olur.
pub fn html_to_text(html: &str) -> String {
    if !html.contains(['<', '&']) {
        return collapse_ws(html);
    }
    if too_deep(html) {
        return collapse_ws(&strip_tags(html));
    }
    let doc = scraper::Html::parse_fragment(html);
    let mut out = String::with_capacity(html.len() / 2);
    let mut hidden = 0usize;
    // Özyineleme yok: kötü niyetli derin iç içelik yığını taşıramaz.
    for edge in doc.tree.root().traverse() {
        let (node, open) = match edge {
            Edge::Open(n) => (n, true),
            Edge::Close(n) => (n, false),
        };
        match node.value() {
            Node::Text(t) if open && hidden == 0 => out.push_str(t),
            Node::Element(e) if matches!(e.name(), "script" | "style" | "noscript" | "template") => {
                if open { hidden += 1 } else { hidden -= 1 }
            }
            Node::Element(e) if is_block(e.name()) => out.push(' '),
            _ => {}
        }
    }
    collapse_ws(&out)
}

/// HTML ayrıştırıcısı iç içe etikette karesel yavaşlar; on binlerce açık `<div>` uygulamayı
/// dakikalarca kilitleyebilir. Gerçek makaleler bu sınırın çok altındadır.
pub fn too_deep(html: &str) -> bool {
    const LIMIT: i64 = 1_000;
    let b = html.as_bytes();
    let mut depth = 0i64;
    for (i, _) in html.match_indices('<') {
        match b.get(i + 1) {
            Some(b'/') => depth = (depth - 1).max(0),
            Some(c) if c.is_ascii_alphabetic() => {
                let name = &html[i + 1..];
                let end = name.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(name.len());
                let void = matches!(
                    name[..end].to_ascii_lowercase().as_str(),
                    "br" | "img" | "hr" | "input" | "meta" | "link" | "source" | "wbr" | "p" | "li" | "td" | "tr" | "option"
                );
                if !void {
                    depth += 1;
                }
            }
            _ => {}
        }
        if depth > LIMIT {
            return true;
        }
    }
    false
}

pub fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len() / 2);
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                out.push(' ');
            }
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

fn is_block(name: &str) -> bool {
    matches!(
        name,
        "p" | "div" | "br" | "li" | "ul" | "ol" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "tr" | "td" | "th"
            | "table" | "blockquote" | "pre" | "figure" | "figcaption" | "section" | "article" | "hr" | "dt" | "dd"
    )
}

/// Karakter sınırında keser; kelimeyi ortadan bölmemeye çalışır.
pub fn excerpt(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let cut: String = text.chars().take(max).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > cut.len() / 2 => &cut[..i],
        _ => &cut,
    };
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_turkish_case_pairs_together() {
        for (a, b) in [("IŞIK", "ışık"), ("İSTANBUL", "istanbul"), ("ÇAĞRI", "çağrı"), ("Isı", "isi"), ("GÜRÜLTÜ", "gurultu")] {
            assert_eq!(fold(a), fold(b), "{a} / {b}");
        }
        assert_eq!(fold("Café Ünlü"), "cafe unlu");
        assert_eq!(fold("Straße"), "strasse");
        assert_eq!(fold("日本語 Привет"), "日本語 привет");
    }

    #[test]
    fn tokenizes_punctuation() {
        assert_eq!(tokens("node.js, C++!"), ["node", "js", "c"]);
        assert!(tokens("!!! …").is_empty());
    }

    #[test]
    fn strips_html() {
        assert_eq!(html_to_text("<p>Bir</p><p>iki <b>üç</b></p>dört &amp; beş"), "Bir iki üç dört & beş");
        assert_eq!(html_to_text("a<script>alert(1)</script><style>b{}</style>b"), "ab");
        assert_eq!(html_to_text("düz  metin"), "düz metin");
    }

    #[test]
    fn excerpt_respects_char_boundaries() {
        assert_eq!(excerpt("kısa", 10), "kısa");
        let e = excerpt(&"çok uzun şey ".repeat(30), 40);
        assert!(e.ends_with('…') && e.chars().count() <= 41);
        assert_eq!(excerpt("ğğğğğğğğ", 3), "ğğğ…");
    }
}
