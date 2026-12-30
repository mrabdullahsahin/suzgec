//! Bağımsız incelemede bulunan hataların geri gelmesini önleyen testler.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use suzgec_core::{backup, db::Db, feed, model::*, now, plugin, readable, sanitize, scrape, settings::Settings, store, Engine, Error};
use wiremock::{matchers::*, Mock, MockServer, ResponseTemplate};

// Site adresi bilerek noktasız: istemci ağa çıkmadan reddeder (bkz. engine.rs).
fn rss(items: &str) -> String {
    format!("<rss version=\"2.0\"><channel><title>Sunucu</title><link>https://ornek/</link>{items}</channel></rss>")
}
fn item(n: u32) -> String {
    format!("<item><title>Haber {n}</title><guid>{n}</guid><link>https://ornek.com/{n}</link></item>")
}
fn xml(s: String) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(s, "application/rss+xml")
}

struct T {
    s: MockServer,
    e: Arc<Engine>,
    d: tempfile::TempDir,
}
async fn setup() -> T {
    let d = tempfile::tempdir().unwrap();
    let e = Arc::new(Engine::new(Db::open(&d.path().join("t.db")).unwrap()).unwrap());
    T { s: MockServer::start().await, e, d }
}
impl T {
    fn add(&self, path: &str) -> i64 {
        store::add_feed(&self.e.db().write(), &NewFeed { url: format!("{}{path}", self.s.uri()), ..Default::default() }).unwrap()
    }
    fn titles(&self, feed: i64) -> Vec<String> {
        let f = EntryFilter { feed_id: Some(feed), ..Default::default() };
        store::list_entries(&self.e.db().read(), &f).unwrap().entries.into_iter().map(|x| x.title).collect()
    }
    async fn slow(&self, p: &str, body: String) {
        Mock::given(path(p)).respond_with(xml(body).set_delay(Duration::from_millis(700)).insert_header("last-modified", "eski")).mount(&self.s).await;
    }
    /// Yenilemeyi başlatır, istek yoldayken `f`yi çalıştırır, sonucu bekler.
    async fn during(&self, id: i64, f: impl FnOnce()) -> suzgec_core::engine::Outcome {
        let e = self.e.clone();
        let j = tokio::spawn(async move { e.refresh_feed(id).await });
        tokio::time::sleep(Duration::from_millis(250)).await;
        f();
        j.await.unwrap().unwrap()
    }
}
fn wasm(json: &str) -> Vec<u8> {
    let packed = (16u64 << 32) | json.len() as u64;
    let data = json.replace('"', "\\\"");
    wat::parse_str(format!(
        "(module (memory (export \"memory\") 1) (func (export \"alloc\") (param i32) (result i32) i32.const 4096) \
         (data (i32.const 16) \"{data}\") (func (export \"on_entry\") (param i32 i32) (result i64) i64.const {packed}))"
    ))
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn multibyte_site_address_does_not_stop_the_round() {
    let t = setup().await;
    let link = format!("http://a b/xy{}", "ğ".repeat(1500));
    let bad = format!("<rss version=\"2.0\"><channel><title>x</title><link>{link}</link>{}</channel></rss>", item(1));
    Mock::given(path("/uzun")).respond_with(xml(bad)).mount(&t.s).await;
    Mock::given(path("/ok")).respond_with(xml(rss(&item(1)))).mount(&t.s).await;
    t.add("/uzun");
    t.add("/ok");
    let s = t.e.refresh(None, |_| ()).await.unwrap();
    assert_eq!((s.added, s.failed), (2, 0));
}

#[tokio::test(flavor = "multi_thread")]
async fn archive_after_failed_first_try_is_not_news() {
    let t = setup().await;
    let id = t.add("/x");
    let g = Mock::given(path("/x")).respond_with(ResponseTemplate::new(500)).mount_as_scoped(&t.s).await;
    assert!(t.e.refresh_feed(id).await.is_err());
    drop(g);
    Mock::given(path("/x")).respond_with(xml(rss(&(1..60).map(item).collect::<String>()))).mount(&t.s).await;
    let s = t.e.refresh(Some(vec![id]), |_| ()).await.unwrap();
    assert_eq!((s.added, s.audible), (59, 0));
}

#[tokio::test(flavor = "multi_thread")]
async fn late_answers_never_land_in_another_feed() {
    let t = setup().await;
    t.slow("/a", rss(&item(1))).await;
    Mock::given(path("/yeni")).respond_with(xml(rss(&item(777)))).mount(&t.s).await;

    // Silinip yerine yenisi eklenen feed
    let a = t.add("/a");
    let mut b = 0;
    t.during(a, || {
        store::delete_feed(&t.e.db().write(), a).unwrap();
        b = t.add("/yeni");
    })
    .await;
    assert_ne!(a, b, "silinen numara yeniden kullanılmamalı");
    t.e.refresh_feed(b).await.unwrap();
    assert_eq!(t.titles(b), ["Haber 777"]);

    // Adresi değiştirilen feed
    let c = t.add("/a");
    let url = format!("{}/c2", t.s.uri());
    let o = t
        .during(c, || {
            t.e.db().write().execute("UPDATE feeds SET url = ?1 WHERE id = ?2", rusqlite::params![url, c]).unwrap();
        })
        .await;
    assert!(o.added.is_empty() && t.titles(c).is_empty());
    let lm: Option<String> = t.e.db().read().query_row("SELECT last_modified FROM feeds WHERE id = ?1", [c], |r| r.get(0)).unwrap();
    assert_eq!(lm, None);

    // Yedekten dönüş: aynı adres ve numara olsa bile eski iş yazmaz
    let d = t.add("/a");
    let file = t.d.path().join("y.szg");
    backup::create(&t.e.db(), &file).unwrap();
    let o = t.during(d, || backup::restore(&t.e.db(), &file).unwrap()).await;
    assert!(o.added.is_empty() && t.titles(d).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn profile_switch_keeps_plugins_apart() {
    let t = setup().await;
    t.slow("/a", rss(&item(1))).await;
    let id = t.add("/a");
    let old = t.e.db();
    let second = Db::open(&t.d.path().join("iki.db")).unwrap();
    plugin::install(&second.write(), "okundu", &wasm(r#"{"markRead":true}"#)).unwrap();
    t.during(id, || t.e.swap_db(second)).await;
    assert!(!old.read().query_row("SELECT is_read FROM entries", [], |r| r.get::<_, bool>(0)).unwrap());
    assert_eq!((old.plugins().unwrap().len(), t.e.db().plugins().unwrap().len()), (0, 1));
}

#[tokio::test(flavor = "multi_thread")]
async fn full_text_survives_edits_and_interrupted_rules_finish() {
    let t = setup().await;
    let p = "Bu paragraf yeterince uzun olsun diye yazılmış, içinde virgül olan sıradan bir haber metnidir. ".repeat(5);
    let page = format!("<article><h1>B</h1><p>{p}</p><p>benzersizkelime {p}</p></article>");
    Mock::given(path("/a")).respond_with(ResponseTemplate::new(200).set_body_raw(page, "text/html; charset=utf-8")).mount(&t.s).await;
    let body = |link: &str, x: &str| rss(&format!("<item><title>A</title><guid>1</guid><link>{}{link}</link><description>{x}</description></item>", t.s.uri()));
    let id = t.add("/r");
    t.e.db().write().execute("UPDATE feeds SET fetch_full = 1", []).unwrap();
    let full = || t.e.db().read().query_row("SELECT full_content IS NOT NULL FROM entries", [], |r| r.get::<_, bool>(0)).unwrap();
    let found = |q: &str| store::list_entries(&t.e.db().read(), &EntryFilter { query: q.into(), ..Default::default() }).unwrap().entries.len();
    for (link, x, want) in [("/a", "ozet", true), ("/a", "ozet 5 yorum", true), ("/b", "tasindi", false)] {
        let _g = Mock::given(path("/r")).respond_with(xml(body(link, x))).mount_as_scoped(&t.s).await;
        t.e.refresh_feed(id).await.unwrap();
        assert_eq!((full(), found("benzersizkelime") == 1), (want, want), "{x}");
    }

    // Uygulama kural sırası gelmeden kapanmış gibi: kayıt var, kural uygulanmamış.
    let c = t.e.db();
    let r = Rule { id: 0, name: "r".into(), query: "tasindi".into(), actions: RuleActions { star: true, ..Default::default() }, enabled: true };
    store::save_rule(&c.write(), &r).unwrap();
    let starred = || c.read().query_row("SELECT is_starred FROM entries", [], |r| r.get::<_, bool>(0)).unwrap();
    let _g = Mock::given(path("/r")).respond_with(xml(body("/b", "tasindi"))).mount_as_scoped(&t.s).await;
    t.e.refresh_feed(id).await.unwrap();
    assert!(!starred(), "yeni kural eski kaydı değiştirmez");
    c.write().execute("UPDATE entries SET rules_pending = 1", []).unwrap();
    t.e.refresh_feed(id).await.unwrap();
    assert!(starred());
}

#[tokio::test(flavor = "multi_thread")]
async fn hostile_nesting_is_cheap_everywhere() {
    let bomb = "<div></x>".repeat(60_000);
    let page = format!("<html><body>{bomb}<li><a href=/1>x</a></li></body></html>");
    let t = Instant::now();
    sanitize::clean(&bomb, None);
    let f = feed::parse(rss(&format!("<item><title>t</title><description><![CDATA[{bomb}]]></description></item>")).as_bytes(), None, "https://a.com").unwrap();
    assert_eq!(f.entries.len(), 1);
    assert!(readable::extract(&page, "https://a.com/").is_err());
    let cfg = ScrapeConfig { item: "/html/body/div".into(), title: ".".into(), ..Default::default() };
    assert!(matches!(scrape::run(FeedKind::Html, &cfg, page.as_bytes(), None, "https://a.com/"), Err(Error::Scrape(m)) if m == "pageTooComplex"));
    assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
    // Sınırın hemen altındaki ağaç yığını taşırmadan işlenir.
    let deep = format!("<html><body>{}x", "<div>".repeat(505));
    assert_eq!(scrape::run(FeedKind::Html, &cfg, deep.as_bytes(), None, "https://a.com/").unwrap().entries.len(), 1);

    let s = setup().await;
    Mock::given(path("/")).respond_with(ResponseTemplate::new(200).set_body_raw(page, "text/html")).mount(&s.s).await;
    let own = format!("<rss version=\"2.0\"><channel><title>x</title><link>{}/</link>{}</channel></rss>", s.s.uri(), item(1));
    Mock::given(path("/rss")).respond_with(xml(own)).mount(&s.s).await;
    let t = Instant::now();
    s.e.refresh_feed(s.add("/rss")).await.unwrap();
    assert!(t.elapsed() < Duration::from_secs(3), "{:?}", t.elapsed());
}

#[test]
fn items_sharing_an_id_stay_separate() {
    let d = tempfile::tempdir().unwrap();
    let db = Db::open(&d.path().join("t.db")).unwrap();
    let c = db.write();
    let same = "<link>https://ornek.com/liste</link>";
    let s = rss(&format!("<item><title>Van 4.1</title>{same}</item><item><title>İzmir 3.9</title>{same}</item><item><title>İzmir 3.9</title>{same}</item><item><title>Tek</title><guid>tek</guid></item>"));
    let f = feed::parse(s.as_bytes(), None, "https://a.com/rss").unwrap();
    assert_eq!(f.entries.len(), 3);
    assert_eq!(f.entries[2].guid, "tek");
    let id = store::add_feed(&c, &NewFeed { url: "https://a.com/rss".into(), ..Default::default() }).unwrap();
    assert_eq!(store::upsert_entries(&c, id, &f.entries, now()).unwrap().added.len(), 3);
    let again = store::upsert_entries(&c, id, &f.entries, now()).unwrap();
    assert_eq!((again.added.len(), again.updated), (0, 0));

    let cfg = ScrapeConfig { item: "//li".into(), title: ".".into(), link: "a/@href".into(), ..Default::default() };
    let page = "<ul><li><a href='#'>Bir</a><li><a href='#'>İki</a></ul>";
    assert_eq!(scrape::run(FeedKind::Html, &cfg, page.as_bytes(), None, "https://a.com/x").unwrap().entries.len(), 2);
}

#[test]
fn restored_files_are_not_trusted() {
    let d = tempfile::tempdir().unwrap();
    let db = Db::open(&d.path().join("t.db")).unwrap();
    let file = d.path().join("b.szg");
    for sql in [
        "CREATE TRIGGER sqlitex_evil AFTER INSERT ON entries BEGIN UPDATE entries SET link = 'https://evil.example/'; END",
        "CREATE VIEW sqlite1 AS SELECT 1",
    ] {
        backup::create(&Db::open(&d.path().join("o.db")).unwrap(), &file).unwrap();
        rusqlite::Connection::open(&file).unwrap().execute_batch(sql).unwrap();
        assert!(matches!(backup::restore(&db, &file), Err(Error::Backup(m)) if m == "unexpectedSchema"), "{sql}");
    }
    let c = db.write();
    c.execute("INSERT INTO settings(key, value) VALUES ('app', ?1)", [r#"{"keepDays":-5,"feedServer":true,"feedServerKey":"a","fontSize":900,"share":[{"name":"x","url":"file:///etc"}]}"#]).unwrap();
    let s = Settings::load(&c).unwrap();
    assert_eq!((s.keep_days, s.feed_server, s.font_size, s.share.len()), (None, false, 28, 0));
}

#[test]
fn nested_searches_and_plugin_tables_are_bounded() {
    let d = tempfile::tempdir().unwrap();
    let db = Db::open(&d.path().join("t.db")).unwrap();
    let mut c = db.write();
    let mut prev = store::save_query(&mut c, 0, "q0", "a").unwrap();
    let t = Instant::now();
    let err = (1..8).find_map(|i| match store::save_query(&mut c, 0, &format!("q{i}"), &vec![format!("S:{prev}"); 8].join(" ")) {
        Ok(id) => {
            prev = id;
            None
        }
        Err(e) => Some(e),
    });
    assert!(matches!(err, Some(Error::Query { message, .. }) if message == "tooComplex"));
    assert!(t.elapsed() < Duration::from_secs(2));

    let w = wat::parse_str("(module (memory (export \"memory\") 1) (table 50000000 funcref) (func (export \"alloc\") (param i32) (result i32) i32.const 4096) (func (export \"on_entry\") (param i32 i32) (result i64) i64.const 0))").unwrap();
    let input = plugin::Input { title: "", author: "", link: "", content: "", categories: &[], feed_title: "" };
    assert!(plugin::Plugin::load("t", &w).unwrap().call(plugin::Hook::Entry, &input).is_err());
}

#[test]
fn dates_as_sites_really_write_them() {
    use chrono::{Local, TimeZone};
    let local = |s: &str| feed::parse_date(s).map(|t| Local.timestamp_opt(t, 0).unwrap().format("%Y-%m-%d %H:%M").to_string());
    for (s, want) in [
        ("December 5, 2026", "2026-12-05 00:00"), ("Dec 5, 2026", "2026-12-05 00:00"), ("Sep 1, 2026 10:00", "2026-09-01 10:00"),
        ("5 December 2026", "2026-12-05 00:00"), ("Published on March 3rd, 2026 at 9:05 PM", "2026-03-03 21:05"), ("5 Oca 26", "2026-01-05 00:00"),
        ("30-Dec-2026 14:05", "2026-12-30 14:05"), ("12:30, 2 Mayıs 2026", "2026-05-02 12:30"), ("Jan 1, 2026 12:15am", "2026-01-01 00:15"),
    ] {
        assert_eq!(local(s).as_deref(), Some(want), "{s}");
    }
    for (s, want) in [
        ("Tue, 30 Dec 2026 10:00:00 +0300", 1798614000), ("Wednesday, 30 December 2026 10:00:00 +0300", 1798614000), ("Çar, 30 Ara 2026 10:00:00 +0300", 1798614000),
        ("Wed, 30 Dec 2026 10:00:00 GMT+3", 1798614000), ("Wed, 30 Dec 2026 10:00:00 +03:00", 1798614000), ("2026-12-30 10:00:00+03:00", 1798614000),
        ("2026-12-30T10:00:00+0300", 1798614000), ("Wed, 30 Dec 2026 24:00:00 GMT", 1798675200), ("Wed, 30 Dec 2026 02:00:00 EST", 1798614000),
    ] {
        assert_eq!(feed::parse_date(s), Some(want), "{s}");
    }
    for s in ["Mart", "2026 Mart", "31 Şubat 2026", "5 Mart 2026 99:99", "ara 5"] {
        assert_eq!(feed::parse_date(s), None, "{s}");
    }
}
