//! `cargo test --release -p suzgec-core --test perf -- --ignored --nocapture`
use std::time::Instant;
use suzgec_core::{db::Db, model::*, now, stats, store};

#[test]
#[ignore = "büyük veri kümesi; sürüm öncesi elle çalıştırılır"]
fn stays_fast_with_many_entries() {
    let n: usize = std::env::var("SUZGEC_PERF_N").ok().and_then(|v| v.parse().ok()).unwrap_or(200_000);
    let feeds = 500;
    let dir = tempfile::tempdir().unwrap();
    let db = Db::open(&dir.path().join("p.db")).unwrap();
    let t = Instant::now();
    {
        let mut c = db.write();
        let tx = c.transaction().unwrap();
        for f in 0..feeds {
            let id = store::add_feed(&tx, &NewFeed { url: format!("https://{f}.com/rss"), ..Default::default() }).unwrap();
            let v: Vec<_> = (0..n / feeds)
                .map(|i| ParsedEntry {
                    guid: i.to_string(),
                    title: format!("Başlık {i} konu{} İstanbul", i % 97),
                    content: format!("<p>{}</p>", format!("kelime{} gövde metni ışık {i} ", (f * i) % 5000).repeat(20)),
                    published_at: Some(now() - (i * 3600 + f * 7) as i64),
                    ..Default::default()
                })
                .collect();
            let ids = store::upsert_entries(&tx, id, &v, now()).unwrap().added;
            store::set_read(&tx, &ids[..ids.len() * 9 / 10], true).unwrap();
        }
        tx.commit().unwrap();
    }
    println!("{n} kayıt eklendi: {:?}", t.elapsed());
    let c = db.read();
    let mut slow = Vec::new();
    let mut time = |name: &str, limit_ms: u128, f: &dyn Fn()| {
        f();
        let t = Instant::now();
        f();
        let e = t.elapsed();
        println!("{name:<34}{e:?}");
        if e.as_millis() > limit_ms {
            slow.push(name.to_owned());
        }
    };
    let list = |q: &str, view: View, feed: Option<i64>| {
        let f = EntryFilter { query: q.into(), view, feed_id: feed, ..Default::default() };
        store::list_entries(&c, &f).unwrap();
    };
    time("tümü", 50, &|| list("", View::All, None));
    time("okunmamış", 50, &|| list("", View::Unread, None));
    time("tek feed", 50, &|| list("", View::All, Some(250)));
    time("derin sayfa", 50, &|| {
        store::list_entries(&c, &EntryFilter { cursor: Some(Cursor { at: now() - 300 * 3600, id: 1 }), ..Default::default() }).unwrap();
    });
    time("nadir kelime", 150, &|| list("kelime4999", View::All, None));
    time("çok yaygın kelime", 1500, &|| list("ışık", View::All, None));
    time("başlıkta", 300, &|| list("intitle:konu42", View::All, None));
    time("bulunmayan kelime", 100, &|| list("yokböylebirkelime", View::All, None));
    time("feed listesi + sayaçlar", 150, &|| drop(store::feeds(&c).unwrap()));
    time("toplam okunmamış", 60, &|| drop(store::unread_total(&c)));
    time("istatistik", 4000, &|| drop(stats::collect(&c).unwrap()));
    assert!(slow.is_empty(), "yavaş: {slow:?}");
}
