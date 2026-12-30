//! Yenileme motoru: neyin ne zaman çekileceği, saklanması, kurallar ve eklentiler.

use crate::{
    db::Db,
    error::{Error, Result},
    feed,
    model::*,
    net::{Http, Reply, Validators},
    now, plugin, readable, sanitize, scrape,
    settings::Settings,
    store,
    text::{html_to_text, page_head},
};
use futures_util::{stream, FutureExt, StreamExt};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::{
    collections::HashSet,
    panic::AssertUnwindSafe,
    sync::{Arc, Mutex, RwLock},
};

const CONCURRENCY: usize = 8;
const MIN_INTERVAL: i64 = 15 * 60;
const MAX_INTERVAL: i64 = 24 * 3600;
/// Tek yenilemede en çok bu kadar kaydın tam metni çekilir; siteye yüklenmemek için.
const FULL_PER_REFRESH: usize = 15;
pub const HEADLINES: usize = 3;

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub added: usize,
    pub failed: usize,
    pub notify: Vec<Id>,
    /// Sessize alınmamış feed'lerden gelen yeni kayıt sayısı.
    pub audible: usize,
    /// Bildirimde gösterilecek (kaynak, başlık) çiftleri. Profil bu arada değişmiş olabileceği
    /// için numaralar sonradan aranmaz.
    #[serde(skip)]
    pub headlines: Vec<(String, String)>,
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub added: Vec<Id>,
    pub updated: usize,
    pub notify: Vec<Id>,
    pub first: bool,
    pub muted: bool,
}

pub struct Engine {
    db: RwLock<Arc<Db>>,
    pub http: Http,
    busy: Mutex<HashSet<(String, Id)>>,
}

impl Engine {
    pub fn new(db: Db) -> Result<Self> {
        Ok(Engine { db: RwLock::new(Arc::new(db)), http: Http::new()?, busy: Mutex::default() })
    }

    /// Süren iş kendi profilinde bitsin diye çağıranlar Arc'ı baştan alıp saklar.
    pub fn db(&self) -> Arc<Db> {
        self.db.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn swap_db(&self, db: Db) {
        *self.db.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(db);
    }

    /// Vakti gelenleri (ya da `only` verilirse onları, vakti gelmese de) yeniler.
    pub async fn refresh(&self, only: Option<Vec<Id>>, on_progress: impl Fn(Progress)) -> Result<Summary> {
        let db = self.db();
        let ids = match only {
            Some(v) => v,
            None => db
                .read()
                .prepare("SELECT id FROM feeds WHERE next_fetch_at <= ?1 ORDER BY next_fetch_at LIMIT 500")?
                .query_map([now()], |r| r.get(0))?
                .collect::<Result<Vec<Id>, _>>()?,
        };
        let total = ids.len();
        let mut sum = Summary::default();
        if total == 0 {
            return Ok(sum);
        }
        on_progress(Progress { done: 0, total });
        let mut jobs = stream::iter(ids).map(|id| self.refresh_guarded(db.clone(), id)).buffer_unordered(CONCURRENCY);
        let mut done = 0;
        while let Some(r) = jobs.next().await {
            done += 1;
            match r {
                Ok(o) => {
                    sum.added += o.added.len();
                    // İlk eklemede gelen onlarca eski kayıt "yeni haber" değildir.
                    if !o.first && !o.muted {
                        sum.audible += o.added.len();
                        sum.notify.extend(o.notify);
                    }
                }
                Err(_) => sum.failed += 1,
            }
            on_progress(Progress { done, total });
        }
        let c = db.read();
        for id in sum.notify.iter().take(HEADLINES) {
            if let Ok(e) = store::entry(&c, *id) {
                sum.headlines.push((e.row.feed_title, e.row.title));
            }
        }
        Ok(sum)
    }

    pub async fn refresh_feed(&self, id: Id) -> Result<Outcome> {
        self.refresh_guarded(self.db(), id).await
    }

    /// Tek bir bozuk kaynak yüzünden panikleyen kütüphane bütün yenilemeyi durdurmasın.
    async fn refresh_guarded(&self, db: Arc<Db>, id: Id) -> Result<Outcome> {
        let generation = db.generation();
        match AssertUnwindSafe(self.refresh_in(db.clone(), id)).catch_unwind().await {
            Ok(r) => r,
            Err(_) => {
                log::error!("feed {id}: panicked");
                let e = Error::NotAFeed("internal".into());
                self.record_error(&db, generation, id, &e)?;
                Err(e)
            }
        }
    }

    fn record_error(&self, db: &Db, generation: u64, id: Id, e: &Error) -> Result<()> {
        let detail = serde_json::to_string(e).unwrap_or_default();
        // Okuma kilidi yazma kilidinden önce alınıp bırakılır; iç içe kilit yok.
        let wait = backoff(&db.read(), id, e);
        let c = db.write();
        if db.generation() == generation {
            c.execute(
                "UPDATE feeds SET error_count = error_count + 1, last_error = ?2, last_fetch_at = ?3, next_fetch_at = ?3 + ?4 WHERE id = ?1",
                params![id, detail, now(), wait],
            )?;
        }
        Ok(())
    }

    async fn refresh_in(&self, db: Arc<Db>, id: Id) -> Result<Outcome> {
        // Elle ve zamanlanmış yenileme çakışırsa ikincisi sessizce geçilir.
        let key = (db.path().to_string_lossy().into_owned(), id);
        if !self.busy.lock().unwrap_or_else(|e| e.into_inner()).insert(key.clone()) {
            return Ok(Outcome::default());
        }
        let _guard = Release(&self.busy, key);
        let generation = db.generation();
        let res = self.fetch_and_store(&db, generation, id).await;
        if let Err(e) = &res {
            if !matches!(e, Error::NotFound) {
                log::info!("feed {id}: {e}");
                self.record_error(&db, generation, id, e)?;
            }
        }
        res
    }

    async fn fetch_and_store(&self, db: &Arc<Db>, generation: u64, id: Id) -> Result<Outcome> {
        // İlk deneme başarısız olduysa sonraki başarı hâlâ "ilk yükleme"dir.
        let (feed, v, first, settings) = {
            let c = db.read();
            let (v, first) = c.query_row("SELECT etag, last_modified, last_content_at IS NULL FROM feeds WHERE id = ?1", [id], |r| {
                Ok((Validators { etag: r.get(0)?, last_modified: r.get(1)? }, r.get(2)?))
            })?;
            (store::feed(&c, id)?, v, first, Settings::load(&c)?)
        };
        // Ağdayken feed silinmiş, düzenlenmiş ya da yedekten dönülmüş olabilir; o zaman sonuç atılır.
        let same = |c: &Connection| {
            db.generation() == generation && store::feed(c, id).is_ok_and(|n| n.url == feed.url && n.kind == feed.kind && n.scrape == feed.scrape)
        };
        let t = now();
        let got = match self.http.get_if_changed(&feed.url, &v).await? {
            Reply::Ok(f) => *f,
            Reply::NotModified => {
                let mut c = db.write();
                if !same(&c) {
                    return Ok(Outcome::default());
                }
                let tx = c.transaction()?;
                let next = t + interval(&tx, &feed, &settings)?;
                let notify = store::apply_pending(&tx, id)?;
                tx.execute("UPDATE feeds SET error_count = 0, last_error = NULL, last_fetch_at = ?2, next_fetch_at = ?3 WHERE id = ?1", [id, t, next])?;
                tx.commit()?;
                return Ok(Outcome { notify, muted: feed.muted, ..Default::default() });
            }
            Reply::Backoff { status, after } => return Err(Error::RetryLater { status, after }),
        };

        let plugins = db.plugins()?;
        let (kind, cfg, title) = (feed.kind, feed.scrape.clone().unwrap_or_default(), feed.title.clone());
        let validators = got.validators.clone();
        // Ayrıştırma ve eklentiler işlemciyi yorar; ağ iş parçacıklarını kilitlemesin.
        let (mut parsed, extra) = tokio::task::spawn_blocking(move || -> Result<_> {
            let mut p = match kind {
                FeedKind::Rss => feed::parse(&got.body, got.content_type.as_deref(), &got.url)?,
                k => scrape::run(k, &cfg, &got.body, got.content_type.as_deref(), &got.url)?,
            };
            let extra = run_plugins(&plugins, &title, &mut p.entries);
            Ok((p, extra))
        })
        .await
        .map_err(|e| Error::NotAFeed(e.to_string()))??;
        if kind != FeedKind::Rss && parsed.entries.is_empty() {
            // Site düzeni değişmiş olabilir; sessizce boş kalmak yerine kullanıcıya göster.
            return Err(Error::Scrape("noItems".into()));
        }
        parsed.site_url = feed::truncate(&parsed.site_url, 2000).to_owned();

        let up = {
            let mut c = db.write();
            if !same(&c) {
                return Ok(Outcome::default());
            }
            let tx = c.transaction()?;
            let up = store::upsert_entries(&tx, id, &parsed.entries, t)?;
            tx.execute(
                "UPDATE feeds SET etag = ?2, last_modified = ?3, last_fetch_at = ?4, last_content_at = ?4, error_count = 0, last_error = NULL, \
                 title = CASE WHEN title_locked OR ?5 = '' THEN title ELSE ?5 END, \
                 site_url = CASE WHEN ?6 = '' THEN site_url ELSE ?6 END, description = ?7 WHERE id = ?1",
                params![id, validators.etag, validators.last_modified, t, parsed.title, parsed.site_url, parsed.description],
            )?;
            for (guid, o) in &extra {
                let hit: Option<Id> =
                    tx.query_row("SELECT id FROM entries WHERE feed_id = ?1 AND guid = ?2", params![id, guid], |r| r.get(0)).ok().filter(|i| up.added.contains(i));
                if let Some(e) = hit {
                    let a = RuleActions { mark_read: o.mark_read, star: o.star, notify: false, labels: o.labels.clone() };
                    store::run_actions(&tx, &a, &[e])?;
                }
            }
            let mut next = interval(&tx, &feed, &settings)?;
            if let Some(ttl) = parsed.ttl_min.filter(|_| feed.refresh_sec.is_none()) {
                next = next.max((ttl * 60).clamp(0, 6 * 3600));
            }
            tx.execute("UPDATE feeds SET next_fetch_at = ?2 WHERE id = ?1", [id, t + next])?;
            tx.commit()?;
            up
        };

        if feed.fetch_full {
            self.fill_full(db, generation, &up.added).await;
        }
        let notify = {
            let mut c = db.write();
            if !same(&c) {
                return Ok(Outcome::default());
            }
            let tx = c.transaction()?;
            let n = store::apply_pending(&tx, id)?;
            tx.commit()?;
            n
        };
        if feed.icon.is_none() {
            let site = if parsed.site_url.is_empty() { feed.url.clone() } else { parsed.site_url.clone() };
            if let Some(i) = self.icon(&site, parsed.icon.as_deref()).await {
                let c = db.write();
                if same(&c) {
                    c.execute("UPDATE feeds SET icon = ?2 WHERE id = ?1", params![id, i])?;
                }
            }
        }
        Ok(Outcome { added: up.added, updated: up.updated, notify, first, muted: feed.muted })
    }

    async fn fill_full(&self, db: &Arc<Db>, generation: u64, ids: &[Id]) {
        for id in ids.iter().rev().take(FULL_PER_REFRESH) {
            if let Err(e) = self.fetch_full_in(db, generation, *id).await {
                log::debug!("full text {id}: {e}");
            }
        }
    }

    pub async fn fetch_full(&self, id: Id) -> Result<String> {
        let db = self.db();
        let generation = db.generation();
        self.fetch_full_in(&db, generation, id).await
    }

    async fn fetch_full_in(&self, db: &Arc<Db>, generation: u64, id: Id) -> Result<String> {
        let link = store::entry(&db.read(), id)?.row.link;
        if link.is_empty() {
            return Err(Error::Invalid("noLink".into()));
        }
        let html = readable::fetch(&self.http, &link).await?;
        let c = db.write();
        if db.generation() != generation || store::entry(&c, id)?.row.link != link {
            return Err(Error::NotFound);
        }
        store::set_full_content(&c, id, &html)?;
        Ok(html)
    }

    /// Küçük site simgesi, veri adresi olarak. Bulunamazsa boş dize döner ki her yenilemede denenmesin.
    async fn icon(&self, site: &str, hint: Option<&str>) -> Option<String> {
        let base = url::Url::parse(site).ok()?;
        let mut tries: Vec<String> = Vec::new();
        if let Ok(page) = self.http.get(base.as_str()).await {
            if page.content_type.as_deref().is_some_and(|c| c.contains("html")) {
                let b = url::Url::parse(&page.url).ok()?;
                let found = tokio::task::spawn_blocking(move || icon_links(page_head(&String::from_utf8_lossy(&page.body)), &b)).await;
                tries.extend(found.unwrap_or_default());
            }
        } else {
            return None; // çevrimdışıysak sonra yeniden dene
        }
        tries.extend(base.join("/favicon.ico").ok().map(String::from));
        tries.extend(hint.map(str::to_owned));
        for u in tries.into_iter().take(4) {
            let Ok(f) = self.http.get(&u).await else { continue };
            if f.body.is_empty() || f.body.len() > 64 * 1024 {
                continue;
            }
            if let Some(mime) = sniff_image(&f.body) {
                return Some(format!("data:{mime};base64,{}", base64(&f.body)));
            }
        }
        Some(String::new())
    }

    pub fn purge(&self) -> Result<usize> {
        let db = self.db();
        let c = db.write();
        let s = Settings::load(&c)?;
        store::purge(&c, s.keep_days, s.keep_max)
    }

    /// Okuyucuda gösterilecek içerik. Veritabanı yedekten gelmiş olabileceği için yeniden temizlenir.
    pub fn open_entry(&self, id: Id) -> Result<Entry> {
        let db = self.db();
        let mut e = store::entry(&db.read(), id)?;
        for p in db.plugins()?.iter().filter(|p| p.handles(plugin::Hook::Render)) {
            let input = plugin::Input {
                title: &e.row.title,
                author: &e.row.author,
                link: &e.row.link,
                content: e.full_content.as_deref().unwrap_or(&e.content),
                categories: &e.categories,
                feed_title: &e.row.feed_title,
            };
            match p.call(plugin::Hook::Render, &input) {
                Ok(Some(o)) => {
                    if let Some(h) = o.content {
                        if e.full_content.is_some() {
                            e.full_content = Some(h);
                        } else {
                            e.content = h;
                        }
                    }
                }
                Ok(None) => {}
                Err(x) => log::warn!("plugin {}: {x}", p.id),
            }
        }
        let base = (!e.row.link.is_empty()).then_some(e.row.link.as_str());
        e.content = sanitize::clean(&e.content, base);
        e.full_content = e.full_content.map(|h| sanitize::clean(&h, base));
        Ok(e)
    }
}

struct Release<'a>(&'a Mutex<HashSet<(String, Id)>>, (String, Id));
impl Drop for Release<'_> {
    fn drop(&mut self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.1);
    }
}

fn run_plugins(plugins: &[plugin::Plugin], feed_title: &str, entries: &mut [ParsedEntry]) -> Vec<(String, plugin::Output)> {
    let mut extra = Vec::new();
    for p in plugins.iter().filter(|p| p.handles(plugin::Hook::Entry)) {
        for e in entries.iter_mut() {
            let input =
                plugin::Input { title: &e.title, author: &e.author, link: &e.link, content: &e.content, categories: &e.categories, feed_title };
            match p.call(plugin::Hook::Entry, &input) {
                Ok(Some(o)) => {
                    if let Some(t) = &o.title {
                        e.title = html_to_text(t);
                    }
                    if let Some(h) = &o.content {
                        e.content = sanitize::clean(h, Some(&e.link).filter(|l| !l.is_empty()).map(|l| l.as_str()));
                    }
                    if o.mark_read || o.star || !o.labels.is_empty() {
                        extra.push((e.guid.clone(), o));
                    }
                }
                Ok(None) => {}
                Err(x) => {
                    log::warn!("plugin {}: {x}", p.id);
                    break; // bozuk eklentiyi her kayıtta yeniden deneme
                }
            }
        }
    }
    extra
}

/// Yayın sıklığına uyan aralık: günde bir yazan blog 15 dakikada bir yoklanmaz.
fn interval(c: &Connection, f: &Feed, s: &Settings) -> Result<i64> {
    let base = match f.refresh_sec.or(s.refresh_min.map(|m| m * 60)) {
        Some(sec) => sec.max(60),
        None => {
            let (n, newest, oldest): (i64, Option<i64>, Option<i64>) = c.query_row(
                "SELECT count(*), max(published_at), min(published_at) FROM (SELECT published_at FROM entries WHERE feed_id = ?1 ORDER BY published_at DESC LIMIT 20)",
                [f.id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            match (n, newest, oldest) {
                (2.., Some(a), Some(b)) => {
                    let gap = (a - b) / (n - 1);
                    // Uzun süredir susan kaynak giderek seyrek yoklanır.
                    let quiet = (now() - a) / 10;
                    (gap / 3).max(quiet).clamp(MIN_INTERVAL, MAX_INTERVAL)
                }
                _ => 3600,
            }
        }
    };
    // Yüzlerce feed aynı anda vakti gelmesin: kimliğe bağlı ±%10 kaydırma.
    Ok(base + base * (f.id * 37 % 21 - 10) / 100)
}

fn backoff(c: &Connection, id: Id, e: &Error) -> i64 {
    if let Error::RetryLater { after: Some(s), .. } = e {
        return (*s).clamp(60, MAX_INTERVAL);
    }
    let n: u32 = c.query_row("SELECT error_count FROM feeds WHERE id = ?1", [id], |r| r.get(0)).unwrap_or(0);
    let wait = MIN_INTERVAL.saturating_mul(1 << n.min(10));
    match e {
        // Bağlantı hatası çoğu zaman bizim internetimizdir; dönünce bir gün beklenmesin.
        Error::Network(_) => wait.min(30 * 60),
        _ => wait.min(MAX_INTERVAL),
    }
}

fn icon_links(html: &str, base: &url::Url) -> Vec<String> {
    let doc = scraper::Html::parse_document(html);
    let sel = scraper::Selector::parse("link[rel~=icon][href], link[rel='apple-touch-icon'][href]").unwrap();
    doc.select(&sel).filter_map(|l| base.join(l.attr("href")?).ok()).filter(|u| matches!(u.scheme(), "http" | "https")).map(String::from).collect()
}

fn sniff_image(b: &[u8]) -> Option<&'static str> {
    match b {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0, 0, 1, 0, ..] => Some("image/x-icon"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => {
            let head = String::from_utf8_lossy(&b[..b.len().min(512)]).to_lowercase();
            head.contains("<svg").then_some("image/svg+xml")
        }
    }
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = u32::from(c[0]) << 16 | u32::from(*c.get(1).unwrap_or(&0)) << 8 | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            out.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_rfc4648() {
        for (a, b) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] {
            assert_eq!(super::base64(a.as_bytes()), b);
        }
    }
}
