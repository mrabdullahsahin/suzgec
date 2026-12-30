use suzgec_core::{backup, db::Db, export, model::*, now, opml, settings::Settings, stats, store, Error};
use tempfile::TempDir;

struct T {
    db: Db,
    dir: TempDir,
    feed: i64,
}

fn setup() -> T {
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("t.db")).unwrap();
    let feed = store::add_feed(&db.write(), &NewFeed { url: "https://ornek.com/rss".into(), title: "Örnek".into(), ..Default::default() }).unwrap();
    T { db, dir, feed }
}

fn e(guid: &str, title: &str) -> ParsedEntry {
    ParsedEntry { guid: guid.into(), title: title.into(), link: format!("https://ornek.com/{guid}"), content: format!("<p>{title} gövdesi</p>"), ..Default::default() }
}

impl T {
    fn put(&self, v: &[ParsedEntry]) -> Vec<i64> {
        store::upsert_entries(&self.db.write(), self.feed, v, now()).unwrap().added
    }
    fn find(&self, q: &str) -> Vec<String> {
        self.try_find(q).unwrap()
    }
    fn try_find(&self, q: &str) -> Result<Vec<String>, Error> {
        let f = EntryFilter { query: q.into(), ..Default::default() };
        let mut v: Vec<String> = store::list_entries(&self.db.read(), &f)?.entries.into_iter().map(|e| e.title).collect();
        v.sort();
        Ok(v)
    }
}

#[test]
fn entries_are_deduplicated_and_updated_in_place() {
    let t = setup();
    let ids = t.put(&[e("1", "Bir"), e("2", "İki")]);
    assert_eq!(ids.len(), 2);
    store::set_read(&t.db.write(), &ids, true).unwrap();
    let up = store::upsert_entries(&t.db.write(), t.feed, &[e("1", "Bir (düzeltildi)"), e("2", "İki")], now()).unwrap();
    assert_eq!((up.added.len(), up.updated), (0, 1));
    assert_eq!(t.find("düzeltildi"), ["Bir (düzeltildi)"]);
    assert_eq!(store::unread_total(&t.db.read()).unwrap(), 0, "güncelleme okundu bilgisini silmemeli");
    // Eski başlık dizinden de çıkmış olmalı
    assert_eq!(t.find("intitle:\"bir gövdesi\""), Vec::<String>::new());
}

#[test]
fn search_language_end_to_end() {
    let t = setup();
    let day = 86400;
    let mk = |g: &str, ti: &str, au: &str, days: i64, cats: &[&str]| ParsedEntry {
        author: au.into(),
        published_at: Some(now() - days * day),
        categories: cats.iter().map(|s| s.to_string()).collect(),
        ..e(g, ti)
    };
    let ids = t.put(&[
        mk("a", "IŞIK hızı ölçüldü", "Ayşe Yılmaz", 1, &["Bilim"]),
        mk("b", "Rust 2.0 çıktı", "Ada", 10, &["Yazılım", "yapay zeka"]),
        mk("c", "C++ ve Rust karşılaştırması", "Ada", 40, &["yazilim"]),
        mk("d", "Sponsorlu: indirim %50", "", 2, &[]),
    ]);
    // Eklenme sırası kaynağın tersidir.
    let by = |ti: &str| *ids.iter().find(|i| store::entry(&t.db.read(), **i).unwrap().row.title == ti).unwrap();
    let (a, b, c, d) = ("IŞIK hızı ölçüldü", "Rust 2.0 çıktı", "C++ ve Rust karşılaştırması", "Sponsorlu: indirim %50");
    for (q, want) in [
        ("ışık", vec![a]), ("ISIK", vec![a]), ("rust", vec![c, b]), ("rust -c++", vec![b]), ("c++", vec![c]), ("karşılaş", vec![c]),
        ("\"karşılaş\"", vec![]), ("intitle:rust author:ada pubdate:P2W", vec![b]), ("intext:rust", vec![c, b]), ("#yazılım", vec![c, b]),
        ("#\"yapay zeka\"", vec![b]), ("ışık OR indirim", vec![a, d]), ("author:yılmaz", vec![a]), ("inurl:ornek.com/a", vec![a]),
        ("intitle:/^sponsorlu/i", vec![d]), ("intitle:/^sponsorlu/", vec![]), ("-(rust OR ışık)", vec![d]), ("pubdate:/P1M", vec![c]),
        ("!pubdate:P1M", vec![c]), ("date:P1D", vec![c, a, b, d]), ("userdate:P1D", vec![]), ("!userdate:P1D", vec![c, a, b, d]),
        ("is:unread rust", vec![c, b]), ("%50", vec![d]), ("gövdesi hızı", vec![a]),
    ] {
        let mut want: Vec<String> = want.into_iter().map(String::from).collect();
        want.sort();
        assert_eq!(t.find(q), want, "sorgu: {q}");
    }
    assert_eq!(t.find(&format!("e:{},{}", by(a), by(d))).len(), 2);
    assert_eq!(t.find(&format!("f:{}", t.feed)).len(), 4);
    assert_eq!(t.find("f:999").len(), 0);
    // SQL'e kaçış denemeleri yalnızca metindir.
    for q in ["'; DROP TABLE entries; --", "\"' OR 1=1", "intitle:\"\"\"", "NEAR(a b)", "a* b^ {title}:x", "inurl:%", "inurl:_"] {
        let _ = t.try_find(q);
        assert_eq!(t.find("").len(), 4, "{q}");
    }
    assert_eq!(t.find("inurl:%").len(), 0);

    // Etiketler
    let l = store::ensure_label(&t.db.write(), "Sonra Oku").unwrap();
    store::set_label(&t.db.write(), by(b), l, true).unwrap();
    assert_eq!(t.find("label:\"sonra oku\""), [b]);
    assert_eq!(t.find("#'sonra oku'"), [b]);
    assert_eq!(t.find(&format!("L:{l}")), [b]);
    assert_eq!(t.find("labels:\"x,sonra oku\""), [b]);
    assert_eq!(t.find("userdate:P1D"), [b]);
}

#[test]
fn saved_queries_reference_each_other_without_cycles() {
    let t = setup();
    t.put(&[e("1", "Rust"), e("2", "Go"), e("3", "Zig")]);
    let mut c = t.db.write();
    let a = store::save_query(&mut c, 0, "Diller", "rust OR \"go\"").unwrap();
    let b = store::save_query(&mut c, 0, "B", "search:diller -\"go\"").unwrap();
    assert!(matches!(store::save_query(&mut c, a, "Diller", "S:2"), Err(Error::Query { message, .. }) if message == "circularSearch"));
    assert!(matches!(store::save_query(&mut c, 0, "Kendim", "search:Kendim"), Err(Error::Query { .. })));
    assert!(matches!(store::save_query(&mut c, 0, "diller", "x"), Err(Error::Duplicate(_))));
    assert!(matches!(store::save_query(&mut c, 0, "x", "search:yok"), Err(Error::Query { .. })));
    drop(c);
    assert_eq!(t.find(&format!("S:{b}")), ["Rust"]);
    store::delete_query(&t.db.write(), a).unwrap();
    // Silinen sorguya başvuran kayıt listeyi bozmaz.
    let q = store::saved_queries(&t.db.read()).unwrap();
    assert_eq!((q.len(), q[0].unread), (1, 0));
}

#[test]
fn keyset_paging_visits_everything_once() {
    let t = setup();
    let same = now() - 1000;
    let v: Vec<_> = (0..257).map(|i| ParsedEntry { published_at: Some(same - (i / 10)), ..e(&i.to_string(), &format!("n{i}")) }).collect();
    t.put(&v);
    for sort in [Sort::Newest, Sort::Oldest] {
        let (mut f, mut seen) = (EntryFilter { limit: Some(20), sort, ..Default::default() }, Vec::new());
        loop {
            let p = store::list_entries(&t.db.read(), &f).unwrap();
            seen.extend(p.entries.iter().map(|e| e.id));
            match p.next {
                Some(n) => f.cursor = Some(n),
                None => break,
            }
        }
        assert_eq!(seen.len(), 257);
        let mut u = seen.clone();
        u.sort_unstable();
        u.dedup();
        assert_eq!(u.len(), 257);
    }
}

#[test]
fn mark_all_read_spares_unseen_arrivals() {
    let t = setup();
    t.put(&[e("1", "a"), e("2", "b")]);
    let seen = store::max_entry_id(&t.db.read()).unwrap();
    t.put(&[e("3", "yeni gelen")]);
    let ids = store::mark_all_read(&t.db.write(), &EntryFilter::default(), seen).unwrap();
    assert_eq!(ids.len(), 2);
    assert_eq!(t.find("is:unread"), ["yeni gelen"]);
    store::set_read(&t.db.write(), &ids, false).unwrap();
    assert_eq!(store::unread_total(&t.db.read()).unwrap(), 3);
}

#[test]
fn rules_use_the_query_language() {
    let t = setup();
    let rule = |n: &str, q: &str, a: RuleActions| Rule { id: 0, name: n.into(), query: q.into(), actions: a, enabled: true };
    {
        let c = t.db.write();
        store::save_rule(&c, &rule("reklam", "intitle:sponsorlu", RuleActions { mark_read: true, ..Default::default() })).unwrap();
        store::save_rule(&c, &rule("rust", "rust", RuleActions { star: true, notify: true, labels: vec!["Dil".into()], ..Default::default() })).unwrap();
        assert!(store::save_rule(&c, &rule("boş", "  ", Default::default())).is_err(), "boş kural her şeyi eşler");
        assert!(store::save_rule(&c, &rule("bozuk", "(a", Default::default())).is_err());
    }
    let old = t.put(&[e("0", "Eski rust")]);
    let ids = t.put(&[e("1", "Sponsorlu içerik"), e("2", "Rust haberi"), e("3", "Diğer")]);
    let notify = store::apply_rules(&t.db.write(), &ids).unwrap();
    assert_eq!(notify.len(), 1);
    assert_eq!(t.find("is:read"), ["Sponsorlu içerik"]);
    assert_eq!(t.find("is:starred"), ["Rust haberi"]);
    assert_eq!(t.find("label:dil"), ["Rust haberi"]);
    assert!(!store::entry(&t.db.read(), old[0]).unwrap().row.is_starred, "kural yalnız yeni kayda uygulanır");
}

#[test]
fn retention_keeps_what_matters() {
    let t = setup();
    let old = now() - 200 * 86400;
    let mk = |g: &str| ParsedEntry { published_at: Some(old), ..e(g, g) };
    let c = t.db.write();
    let up = store::upsert_entries(&c, t.feed, &["okunmus", "okunmamis", "favori", "etiketli", "kaynakta"].map(mk), now() - 100).unwrap();
    let id = |n: &str| c.query_row("SELECT id FROM entries WHERE guid = ?1", [n], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(up.added.len(), 5);
    for n in ["okunmus", "favori", "etiketli", "kaynakta"] {
        store::set_read(&c, &[id(n)], true).unwrap();
    }
    store::set_starred(&c, &[id("favori")], true).unwrap();
    let l = store::ensure_label(&c, "x").unwrap();
    store::set_label(&c, id("etiketli"), l, true).unwrap();
    // Son yenilemede yalnızca "kaynakta" hâlâ feed'de
    store::upsert_entries(&c, t.feed, &[mk("kaynakta")], now()).unwrap();
    c.execute("UPDATE feeds SET last_content_at = ?1", [now()]).unwrap();
    assert_eq!(store::purge(&c, None, None).unwrap(), 0);
    assert_eq!(store::purge(&c, Some(90), None).unwrap(), 1);
    let left: Vec<String> = c.prepare("SELECT guid FROM entries ORDER BY guid").unwrap().query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
    assert_eq!(left, ["etiketli", "favori", "kaynakta", "okunmamis"]);
    let fts: i64 = c.query_row("SELECT count(*) FROM entries_fts WHERE entries_fts MATCH 'okunmus'", [], |r| r.get(0)).unwrap();
    assert_eq!(fts, 0, "dizinde artık kalmamalı");
}

#[test]
fn keep_max_limits_each_feed() {
    let t = setup();
    let v: Vec<_> = (0..10).map(|i| ParsedEntry { published_at: Some(now() - 1000 - i), ..e(&i.to_string(), "x") }).collect();
    let c = t.db.write();
    let ids = store::upsert_entries(&c, t.feed, &v, now() - 50).unwrap().added;
    store::set_read(&c, &ids, true).unwrap();
    c.execute("UPDATE feeds SET last_content_at = ?1, keep_max = 3", [now()]).unwrap();
    assert_eq!(store::purge(&c, None, None).unwrap(), 7);
}

#[test]
fn deleting_a_feed_cascades() {
    let t = setup();
    let ids = t.put(&[e("1", "silinecek")]);
    let c = t.db.write();
    let l = store::ensure_label(&c, "x").unwrap();
    store::set_label(&c, ids[0], l, true).unwrap();
    store::delete_feed(&c, t.feed).unwrap();
    for q in ["SELECT count(*) FROM entries", "SELECT count(*) FROM entry_labels", "SELECT count(*) FROM entries_fts WHERE entries_fts MATCH 'silinecek'"] {
        assert_eq!(c.query_row(q, [], |r| r.get::<_, i64>(0)).unwrap(), 0, "{q}");
    }
    assert!(matches!(store::delete_feed(&c, t.feed), Err(Error::NotFound)));
}

#[test]
fn editing_a_feed_url_resets_validators() {
    let t = setup();
    let c = t.db.write();
    c.execute("UPDATE feeds SET etag = 'x', next_fetch_at = 9999999999", []).unwrap();
    let mut ed = FeedEdit { title: "Örnek".into(), url: "https://ornek.com/rss".into(), ..Default::default() };
    store::edit_feed(&c, t.feed, &ed).unwrap();
    let etag = || c.query_row("SELECT etag FROM feeds", [], |r| r.get::<_, Option<String>>(0)).unwrap();
    assert_eq!(etag().as_deref(), Some("x"));
    ed.url = "https://ornek.com/yeni".into();
    store::edit_feed(&c, t.feed, &ed).unwrap();
    assert_eq!(etag(), None);
    assert_eq!(store::feed(&c, t.feed).unwrap().next_fetch_at, 0);
    ed.url = "javascript:alert(1)".into();
    assert!(store::edit_feed(&c, t.feed, &ed).is_err());
}

#[test]
fn opml_round_trip_and_tolerance() {
    let t = setup();
    let sample = r#"<?xml version="1.0"?><opml version="1.0"><body>
      <outline text="Teknoloji &amp; Bilim"><outline type="rss" text="A" xmlUrl="https://a.com/rss?x=1&y=2"/><outline text="B" xmlUrl="https://b.com/rss" htmlUrl="https://b.com"/></outline>
      <outline text="Köksüz" xmlUrl="feed://c.com/rss"/><outline text="Tekrar" xmlUrl="https://ornek.com/rss"/><outline text="Bozuk" xmlUrl="javascript:x"/>
      <outline text="Kazıma" type="HTML+XPath" xmlUrl="https://d.com/" xmlns:frss="https://freshrss.org/opml" frss:xPathItem="//li[@class='x']" frss:xPathItemTitle=".//a"/></body></opml>"#;
    let r = opml::import(&mut t.db.write(), sample.as_bytes()).unwrap();
    assert_eq!((r.added, r.skipped, r.invalid), (4, 1, 1));
    let out = opml::export(&t.db.read()).unwrap();
    let back = opml::parse(out.as_bytes()).unwrap();
    assert_eq!(back.len(), 5);
    let a = back.iter().find(|o| o.title == "A").unwrap();
    assert_eq!((a.category.as_deref(), a.url.as_str()), (Some("Teknoloji & Bilim"), "https://a.com/rss?x=1&y=2"));
    let k = back.iter().find(|o| o.title == "Kazıma").unwrap();
    assert_eq!(k.kind, FeedKind::Html);
    assert_eq!(k.scrape.as_ref().unwrap().item, "//li[@class='x']");
    for bad in ["", "<html></html>", "{}", "<opml"] {
        assert!(opml::import(&mut t.db.write(), bad.as_bytes()).is_err(), "{bad}");
    }
}

#[test]
fn backup_and_restore() {
    let t = setup();
    t.put(&[e("1", "yedeklenen")]);
    let f = t.dir.path().join("yedek.suzgec");
    backup::create(&t.db, &f).unwrap();
    backup::create(&t.db, &f).unwrap(); // üzerine yazabilmeli
    t.put(&[e("2", "sonradan")]);
    assert_eq!(t.find("").len(), 2);
    backup::restore(&t.db, &f).unwrap();
    assert_eq!(t.find(""), ["yedeklenen"]);
    assert_eq!(t.find("yedek"), ["yedeklenen"]);
    t.put(&[e("3", "devam")]);
    assert_eq!(t.find("devam"), ["devam"]);

    assert!(backup::restore(&t.db, t.db.path()).is_err());
    let junk = t.dir.path().join("junk");
    std::fs::write(&junk, b"SQLite degil").unwrap();
    assert!(matches!(backup::restore(&t.db, &junk), Err(Error::Backup(_))));
    // Gizlenmiş tetikleyici taşıyan yedek reddedilir.
    let c = rusqlite::Connection::open(&f).unwrap();
    c.execute_batch("CREATE TRIGGER kotu AFTER INSERT ON labels BEGIN DELETE FROM entries; END").unwrap();
    drop(c);
    assert!(matches!(backup::restore(&t.db, &f), Err(Error::Backup(m)) if m == "unexpectedSchema"));
    assert_eq!(t.find("").len(), 2, "başarısız geri yükleme veriye dokunmaz");
}

#[test]
fn exports_are_valid() {
    let t = setup();
    t.put(&[ParsedEntry { content: "<p>a ]]> b</p>".into(), author: "A & B".into(), categories: vec!["<x>".into()], ..e("1", "Başlık <b> & ]]>") }]);
    let f = EntryFilter::default();
    let rss = export::rss(&t.db.read(), "Sorgu & <x>", &f).unwrap();
    let p = suzgec_core::feed::parse(rss.as_bytes(), None, "http://localhost/").unwrap();
    assert_eq!(p.title, "Sorgu & <x>");
    assert_eq!(p.entries[0].title, "Başlık & ]]>");
    assert_eq!(p.entries[0].categories, ["<x>"]);
    assert!(p.entries[0].content.contains("a ]]&gt; b"), "{}", p.entries[0].content);
    let html = export::html(&t.db.read(), "<script>", &f).unwrap();
    assert!(html.contains("<title>&lt;script&gt;</title>") && html.contains("Başlık &lt;b&gt; &amp;"));
}

#[test]
fn stats_and_settings() {
    let t = setup();
    let ids = t.put(&[e("1", "a"), e("2", "b")]);
    store::set_read(&t.db.write(), &ids[..1], true).unwrap();
    let s = stats::collect(&t.db.read()).unwrap();
    assert_eq!((s.total, s.unread, s.feeds[0].last_30), (2, 1, 2));
    assert_eq!(s.heatmap.iter().flatten().sum::<i64>(), 2);
    assert_eq!(s.daily.iter().sum::<i64>(), 2);

    let c = t.db.write();
    let mut x = Settings::load(&c).unwrap();
    x.font_size = 999;
    x.refresh_min = Some(1);
    x.share.push(suzgec_core::settings::ShareTarget { name: "kötü".into(), url: "javascript:alert(1)".into() });
    let y = x.save(&c).unwrap();
    assert_eq!((y.font_size, y.refresh_min, y.share.len()), (28, Some(5), 6));
    assert_eq!(Settings::load(&c).unwrap(), y);
    assert_eq!(y.feed_server_key.len(), 24);
    store::set_setting(&c, "app", &serde_json::json!({"fontSize": "bozuk"})).unwrap();
    assert_eq!(Settings::load(&c).unwrap(), Settings::default());
}
