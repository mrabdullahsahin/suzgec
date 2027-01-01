use std::sync::Arc;
use suzgec_core::{db::Db, discover::discover, model::*, now, plugin, server, store, Engine, Error};
use wiremock::{matchers::*, Mock, MockServer, ResponseTemplate};

// Site adresi bilerek noktasız: istemci ağa çıkmadan reddeder. Gerçek bir alan adı olsa simge araması
// internete çıkar ve yanıt vermeyen ağlarda testler dakikalarca bekler.
fn feed(items: &str) -> String {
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
    _d: tempfile::TempDir,
}
async fn setup() -> T {
    let d = tempfile::tempdir().unwrap();
    let e = Arc::new(Engine::new(Db::open(&d.path().join("t.db")).unwrap()).unwrap());
    T { s: MockServer::start().await, e, _d: d }
}
impl T {
    fn add(&self, path: &str) -> i64 {
        store::add_feed(&self.e.db().write(), &NewFeed { url: format!("{}{path}", self.s.uri()), ..Default::default() }).unwrap()
    }
    fn get(&self, id: i64) -> Feed {
        store::feed(&self.e.db().read(), id).unwrap()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn conditional_requests_and_new_items() {
    let t = setup().await;
    Mock::given(path("/rss")).and(header("if-none-match", "\"v1\"")).respond_with(ResponseTemplate::new(304)).with_priority(1).expect(1).mount(&t.s).await;
    Mock::given(path("/rss")).respond_with(xml(feed(&(item(1) + &item(2)))).insert_header("etag", "\"v1\"")).up_to_n_times(1).mount(&t.s).await;
    let id = t.add("/rss");
    let o = t.e.refresh_feed(id).await.unwrap();
    assert!(o.first && o.added.len() == 2);
    let f = t.get(id);
    assert_eq!((f.title.as_str(), f.unread, f.error_count), ("Sunucu", 2, 0));
    assert!(f.next_fetch_at > now() + 600);
    let o = t.e.refresh_feed(id).await.unwrap();
    assert!(!o.first && o.added.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn errors_back_off_and_recover() {
    let t = setup().await;
    let id = t.add("/x");
    let g = Mock::given(path("/x")).respond_with(ResponseTemplate::new(500)).mount_as_scoped(&t.s).await;
    let mut waits = Vec::new();
    for _ in 0..3 {
        assert!(matches!(t.e.refresh_feed(id).await, Err(Error::HttpStatus(500))));
        waits.push(t.get(id).next_fetch_at - now());
    }
    assert!(waits[0] < waits[1] && waits[1] < waits[2], "{waits:?}");
    assert!(t.get(id).last_error.unwrap().contains("500"));
    drop(g);
    let g = Mock::given(path("/x")).respond_with(ResponseTemplate::new(429).insert_header("retry-after", "7200")).mount_as_scoped(&t.s).await;
    assert!(t.e.refresh_feed(id).await.is_err());
    assert!((7190..=7200).contains(&(t.get(id).next_fetch_at - now())));
    drop(g);
    let g = Mock::given(path("/x")).respond_with(ResponseTemplate::new(200).set_body_raw("<html>bakım</html>", "text/html")).mount_as_scoped(&t.s).await;
    assert!(matches!(t.e.refresh_feed(id).await, Err(Error::NotAFeed(_))));
    drop(g);
    Mock::given(path("/x")).respond_with(xml(feed(&item(1)))).mount(&t.s).await;
    t.e.refresh_feed(id).await.unwrap();
    let f = t.get(id);
    assert_eq!((f.error_count, f.last_error), (0, None));
}

#[tokio::test(flavor = "multi_thread")]
async fn unreachable_host_is_retried_soon() {
    let t = setup().await;
    let id = store::add_feed(&t.e.db().write(), &NewFeed { url: "http://127.0.0.1:1/rss".into(), ..Default::default() }).unwrap();
    for _ in 0..8 {
        assert!(matches!(t.e.refresh_feed(id).await, Err(Error::Network(_))));
    }
    assert!(t.get(id).next_fetch_at - now() <= 1800);
}

#[tokio::test(flavor = "multi_thread")]
async fn bulk_refresh_applies_rules_and_ignores_first_load_in_notifications() {
    let t = setup().await;
    store::save_rule(&t.e.db().write(), &Rule { id: 0, name: "r".into(), query: "haber".into(), actions: RuleActions { notify: true, ..Default::default() }, enabled: true }).unwrap();
    for i in 0..12 {
        Mock::given(path(format!("/{i}"))).respond_with(xml(feed(&item(1)))).up_to_n_times(1).mount(&t.s).await;
        Mock::given(path(format!("/{i}"))).respond_with(xml(feed(&(item(2) + &item(1))))).mount(&t.s).await;
        t.add(&format!("/{i}"));
    }
    t.add("/yok");
    let last = std::sync::Mutex::new((0, 0));
    let s = t.e.refresh(None, |p| *last.lock().unwrap() = (p.done, p.total)).await.unwrap();
    assert_eq!((s.added, s.failed, s.audible, s.notify.len()), (12, 1, 0, 0));
    assert_eq!(*last.lock().unwrap(), (13, 13));
    // Vakti gelmediği için ikinci tur boş
    assert_eq!(t.e.refresh(None, |_| ()).await.unwrap().added, 0);
    let ids = store::feeds(&t.e.db().read()).unwrap().iter().map(|f| f.id).collect();
    let s = t.e.refresh(Some(ids), |_| ()).await.unwrap();
    assert_eq!((s.added, s.audible, s.notify.len()), (12, 12, 12));
}

#[tokio::test(flavor = "multi_thread")]
async fn oversized_and_redirected_responses() {
    let t = setup().await;
    Mock::given(path("/big")).respond_with(ResponseTemplate::new(200).set_body_bytes(vec![b'a'; suzgec_core::net::MAX_BODY + 1])).mount(&t.s).await;
    let id = t.add("/big");
    assert!(matches!(t.e.refresh_feed(id).await, Err(Error::TooLarge)));
    Mock::given(path("/old")).respond_with(ResponseTemplate::new(301).insert_header("location", "/new")).mount(&t.s).await;
    Mock::given(path("/new")).respond_with(xml(feed(&item(1)))).mount(&t.s).await;
    assert_eq!(t.e.refresh_feed(t.add("/old")).await.unwrap().added.len(), 1);
    Mock::given(path("/loop")).respond_with(ResponseTemplate::new(302).insert_header("location", "/loop")).mount(&t.s).await;
    assert!(matches!(t.e.refresh_feed(t.add("/loop")).await, Err(Error::Network(_))));
}

#[tokio::test(flavor = "multi_thread")]
async fn discovery() {
    let t = setup().await;
    let html = |b: &str| ResponseTemplate::new(200).set_body_raw(b.to_owned(), "text/html");
    Mock::given(path("/blog")).respond_with(html("<head><title>Blog</title><link rel=alternate type=application/rss+xml href=/blog/feed></head>")).mount(&t.s).await;
    Mock::given(path("/feed.xml")).respond_with(xml(feed(""))).mount(&t.s).await;
    Mock::given(path("/")).respond_with(html("<p>ilan yok</p>")).mount(&t.s).await;
    let u = t.s.uri();
    let c = discover(&t.e.http, &format!("{u}/blog")).await.unwrap();
    assert_eq!((c[0].url.as_str(), c[0].title.as_str()), (format!("{u}/blog/feed").as_str(), "Blog"));
    assert_eq!(discover(&t.e.http, &format!("{u}/feed.xml")).await.unwrap()[0].title, "Sunucu");
    assert_eq!(discover(&t.e.http, &u).await.unwrap()[0].url, format!("{u}/feed.xml"));
    let bos = MockServer::start().await;
    Mock::given(path("/")).respond_with(html("x")).mount(&bos).await;
    assert!(matches!(discover(&t.e.http, &bos.uri()).await, Err(Error::NoFeedFound)));
}

#[tokio::test(flavor = "multi_thread")]
async fn scraped_feed_full_text_and_plugins() {
    let t = setup().await;
    let p = "Bu paragraf yeterince uzun olsun diye yazılmış, içinde virgül olan sıradan bir haber metnidir. ".repeat(5);
    Mock::given(path("/liste")).respond_with(ResponseTemplate::new(200).set_body_raw("<ul><li><a href=/a>Birinci</a></li><li><a href=/b>İkinci</a></li></ul>", "text/html")).mount(&t.s).await;
    Mock::given(path("/a")).respond_with(ResponseTemplate::new(200).set_body_raw(format!("<article><h1>B</h1><p>{p}</p><p>benzersizkelime {p}</p></article>"), "text/html; charset=utf-8")).mount(&t.s).await;
    let wasm = wat::parse_str(r#"(module (memory (export "memory") 1) (func (export "alloc") (param i32) (result i32) i32.const 4096)
        (data (i32.const 16) "{\"star\":true,\"content\":\"<b>x</b><script>1</script>\"}") (func (export "on_entry") (param i32 i32) (result i64) i64.const 68719476788))"#).unwrap();
    plugin::install(&t.e.db().write(), "Yıldızcı", &wasm).unwrap();
    let scrape = ScrapeConfig { item: "//li".into(), title: ".//a".into(), link: ".//a/@href".into(), ..Default::default() };
    let id = store::add_feed(&t.e.db().write(), &NewFeed { url: format!("{}/liste", t.s.uri()), kind: FeedKind::Html, scrape: Some(scrape), ..Default::default() }).unwrap();
    t.e.db().write().execute("UPDATE feeds SET fetch_full = 1", []).unwrap();
    let o = t.e.refresh_feed(id).await.unwrap();
    assert_eq!(o.added.len(), 2);
    let f = |q: &str| store::list_entries(&t.e.db().read(), &EntryFilter { query: q.into(), ..Default::default() }).unwrap().entries;
    assert_eq!(f("is:starred").len(), 2);
    let hit = f("benzersizkelime");
    assert_eq!(hit[0].title, "Birinci", "çekilen tam metin aranabilir olmalı");
    let full = t.e.open_entry(hit[0].id).unwrap();
    assert!(full.full_content.unwrap().contains("benzersizkelime"));
    assert_eq!(full.content, "<b>x</b>");

    // Düzen değişirse sessizce boş kalmaz, hata görünür.
    t.e.db().write().execute("UPDATE feeds SET scrape_config = '{\"item\":\"//section\",\"title\":\".\"}'", []).unwrap();
    assert!(matches!(t.e.refresh_feed(id).await, Err(Error::Scrape(m)) if m == "noItems"));
}

#[tokio::test(flavor = "multi_thread")]
async fn local_servers() {
    let t = setup().await;
    let c = reqwest::Client::builder().no_proxy().build().unwrap();
    let i = server::Internal::start().await.unwrap();
    let u = i.player_url("dQw4w9WgXcQ").unwrap();
    let r = c.get(&u).send().await.unwrap();
    assert_eq!(r.headers()["referrer-policy"], "strict-origin-when-cross-origin");
    assert!(r.text().await.unwrap().contains("youtube-nocookie.com/embed/dQw4w9WgXcQ"));
    assert!(i.player_url("\"><script>").is_err());
    assert_eq!(c.get(u.replace(&i.token, "yanlis")).send().await.unwrap().status(), 404);
    assert_eq!(c.get(&u).header("host", "evil.com").send().await.unwrap().status(), 403);

    let p = i.picker_url("<html><head><base href=//evil><meta http-equiv=refresh content=0></head><script>alert(1)</script><li>x</li>", "https://a.com/?a=1&b=\"");
    let r = c.get(&p).send().await.unwrap();
    assert!(r.headers()["content-security-policy"].to_str().unwrap().contains("sandbox allow-scripts"));
    let b = r.text().await.unwrap();
    assert!(b.contains("<base href=\"https://a.com/?a=1&amp;b=&quot;\">") && !b.contains("alert(1)") && !b.contains("evil") && !b.contains("refresh"));

    let id = t.add("/r");
    store::upsert_entries(&t.e.db().write(), id, &[ParsedEntry { guid: "1".into(), title: "Yayınlanan".into(), ..Default::default() }], now()).unwrap();
    let q = store::save_query(&mut t.e.db().write(), 0, "Q", "yayınlanan").unwrap();
    let s = server::FeedServer::start(t.e.clone(), 0, "gizli".into()).await.unwrap();
    let base = format!("http://127.0.0.1:{}/feed", s.port);
    assert!(c.get(format!("{base}/gizli/{q}.xml")).send().await.unwrap().text().await.unwrap().contains("Yayınlanan"));
    for bad in [format!("{base}/x/{q}.xml"), format!("{base}/gizli/999.xml"), format!("{base}/gizli/{q}.exe"), format!("{base}/gizli/a")] {
        assert_eq!(c.get(bad).send().await.unwrap().status(), 404);
    }
    drop(s);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert!(c.get(format!("{base}/gizli/{q}.xml")).send().await.is_err());
}
