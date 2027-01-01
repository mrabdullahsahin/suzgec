//! Veritabanı işlemleri. Tüm fonksiyonlar bağlantı alır; kilitleme çağıranın işidir.

use crate::{
    error::{Error, Result},
    feed::hash,
    model::*,
    now, query,
    text::{excerpt, html_to_text},
};
use rusqlite::{params, params_from_iter, types::Value, Connection, OptionalExtension, Row};
use serde::{de::DeserializeOwned, Serialize};

fn unique(e: rusqlite::Error, name: &str) -> Error {
    match &e {
        rusqlite::Error::SqliteFailure(f, _) if f.code == rusqlite::ErrorCode::ConstraintViolation => Error::Duplicate(name.into()),
        _ => Error::Db(e),
    }
}

fn required(name: &str) -> Result<&str> {
    let n = name.trim();
    if n.is_empty() {
        return Err(Error::Invalid("emptyName".into()));
    }
    Ok(n)
}

fn affected(n: usize) -> Result<()> {
    if n == 0 {
        Err(Error::NotFound)
    } else {
        Ok(())
    }
}

// ---------------------------------------------------------------- ayarlar

pub fn get_setting<T: DeserializeOwned>(c: &Connection, key: &str) -> Result<Option<T>> {
    let raw: Option<String> = c.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).optional()?;
    // Eski sürümden kalan, artık okunamayan ayar varsayılana döner.
    Ok(raw.and_then(|r| serde_json::from_str(&r).ok()))
}

pub fn set_setting<T: Serialize>(c: &Connection, key: &str, value: &T) -> Result<()> {
    c.execute(
        "INSERT INTO settings(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, serde_json::to_string(value)?],
    )?;
    Ok(())
}

// ------------------------------------------------------------ kategoriler

pub fn categories(c: &Connection) -> Result<Vec<Category>> {
    let mut s = c.prepare_cached("SELECT id, name, sort FROM categories ORDER BY sort, fold(name)")?;
    let v = s.query_map([], |r| Ok(Category { id: r.get(0)?, name: r.get(1)?, sort: r.get(2)? }))?.collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn add_category(c: &Connection, name: &str) -> Result<Id> {
    let name = required(name)?;
    c.execute("INSERT INTO categories(name) VALUES (?1)", [name]).map_err(|e| unique(e, name))?;
    Ok(c.last_insert_rowid())
}

pub fn ensure_category(c: &Connection, name: &str) -> Result<Id> {
    let name = required(name)?;
    c.execute("INSERT OR IGNORE INTO categories(name) VALUES (?1)", [name])?;
    Ok(c.query_row("SELECT id FROM categories WHERE name = ?1", [name], |r| r.get(0))?)
}

pub fn rename_category(c: &Connection, id: Id, name: &str) -> Result<()> {
    let name = required(name)?;
    affected(c.execute("UPDATE categories SET name = ?2 WHERE id = ?1", params![id, name]).map_err(|e| unique(e, name))?)
}

/// Feed'ler silinmez, kategorisiz kalır.
pub fn delete_category(c: &Connection, id: Id) -> Result<()> {
    affected(c.execute("DELETE FROM categories WHERE id = ?1", [id])?)
}

// ---------------------------------------------------------------- feed'ler

const FEED_COLS: &str = "f.id, f.category_id, f.url, f.site_url, f.title, f.description, f.kind, f.scrape_config, f.icon, \
    f.refresh_sec, f.next_fetch_at, f.last_fetch_at, f.error_count, f.last_error, f.keep_days, f.keep_max, f.fetch_full, f.muted";

fn feed_row(r: &Row) -> rusqlite::Result<Feed> {
    Ok(Feed {
        id: r.get(0)?,
        category_id: r.get(1)?,
        url: r.get(2)?,
        site_url: r.get(3)?,
        title: r.get(4)?,
        description: r.get(5)?,
        kind: FeedKind::parse(&r.get::<_, String>(6)?),
        scrape: r.get::<_, Option<String>>(7)?.and_then(|s| serde_json::from_str(&s).ok()),
        icon: r.get(8)?,
        refresh_sec: r.get(9)?,
        next_fetch_at: r.get(10)?,
        last_fetch_at: r.get(11)?,
        error_count: r.get(12)?,
        last_error: r.get(13)?,
        keep_days: r.get(14)?,
        keep_max: r.get(15)?,
        fetch_full: r.get(16)?,
        muted: r.get(17)?,
        unread: r.get(18)?,
    })
}

pub fn feeds(c: &Connection) -> Result<Vec<Feed>> {
    let mut s = c.prepare_cached(&format!(
        "SELECT {FEED_COLS}, coalesce(u.n, 0) FROM feeds f \
         LEFT JOIN (SELECT feed_id, count(*) n FROM entries WHERE is_read = 0 GROUP BY feed_id) u ON u.feed_id = f.id \
         ORDER BY fold(f.title), f.id"
    ))?;
    let v = s.query_map([], feed_row)?.collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn feed(c: &Connection, id: Id) -> Result<Feed> {
    c.query_row(
        &format!("SELECT {FEED_COLS}, (SELECT count(*) FROM entries WHERE feed_id = f.id AND is_read = 0) FROM feeds f WHERE f.id = ?1"),
        [id],
        feed_row,
    )
    .optional()?
    .ok_or(Error::NotFound)
}

pub fn add_feed(c: &Connection, f: &NewFeed) -> Result<Id> {
    let title = if f.title.trim().is_empty() { host(&f.url) } else { f.title.trim().to_owned() };
    c.execute(
        "INSERT INTO feeds(category_id, url, site_url, title, kind, scrape_config) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![f.category_id, f.url, f.site_url, title, f.kind.as_str(), f.scrape.as_ref().map(serde_json::to_string).transpose()?],
    )
    .map_err(|e| unique(e, &f.url))?;
    Ok(c.last_insert_rowid())
}

fn host(url: &str) -> String {
    url::Url::parse(url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_owned())).unwrap_or_else(|| url.to_owned())
}

pub fn edit_feed(c: &Connection, id: Id, e: &FeedEdit) -> Result<()> {
    let title = required(&e.title)?;
    let url = crate::net::parse_url(&e.url)?.to_string();
    let scrape = e.scrape.as_ref().map(serde_json::to_string).transpose()?;
    let positive = |v: Option<i64>| v.filter(|n| *n > 0);
    // Adres ya da kazıma kuralı değiştiyse eski ETag yeni kaynağı "değişmedi" gösterebilir.
    affected(
        c.execute(
            "UPDATE feeds SET \
               title_locked = title_locked OR title <> ?2, title = ?2, \
               etag = CASE WHEN url = ?3 AND scrape_config IS ?4 THEN etag END, \
               last_modified = CASE WHEN url = ?3 AND scrape_config IS ?4 THEN last_modified END, \
               next_fetch_at = CASE WHEN url = ?3 AND scrape_config IS ?4 AND refresh_sec IS ?6 THEN next_fetch_at ELSE 0 END, \
               url = ?3, scrape_config = ?4, category_id = ?5, refresh_sec = ?6, keep_days = ?7, keep_max = ?8, fetch_full = ?9, muted = ?10 \
             WHERE id = ?1",
            params![
                id, title, url, scrape, e.category_id, positive(e.refresh_sec).map(|s| s.max(60)), positive(e.keep_days),
                positive(e.keep_max), e.fetch_full, e.muted
            ],
        )
        .map_err(|x| unique(x, &url))?,
    )
}

pub fn move_feed(c: &Connection, id: Id, category_id: Option<Id>) -> Result<()> {
    affected(c.execute("UPDATE feeds SET category_id = ?2 WHERE id = ?1", params![id, category_id])?)
}

pub fn delete_feed(c: &Connection, id: Id) -> Result<()> {
    affected(c.execute("DELETE FROM feeds WHERE id = ?1", [id])?)
}

// --------------------------------------------------------------- makaleler

const ROW_COLS: &str = "e.id, e.feed_id, f.title, e.title, e.author, e.link, substr(e.text, 1, 400), e.image, e.published_at, e.is_read, \
    e.is_starred, coalesce(e.enclosure ->> '$.mime', '') LIKE 'audio/%', e.video_id, \
    (SELECT group_concat(label_id) FROM entry_labels WHERE entry_id = e.id)";

fn entry_row(r: &Row) -> rusqlite::Result<EntryRow> {
    Ok(EntryRow {
        id: r.get(0)?,
        feed_id: r.get(1)?,
        feed_title: r.get(2)?,
        title: r.get(3)?,
        author: r.get(4)?,
        link: r.get(5)?,
        excerpt: excerpt(&r.get::<_, String>(6)?, 180),
        image: r.get(7)?,
        published_at: r.get(8)?,
        is_read: r.get(9)?,
        is_starred: r.get(10)?,
        has_audio: r.get(11)?,
        video_id: r.get(12)?,
        labels: r.get::<_, Option<String>>(13)?.map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default(),
    })
}

pub fn lookup_saved(c: &Connection, name: &str) -> Result<Option<String>> {
    let by_id = name.parse::<Id>().ok();
    Ok(c.query_row("SELECT query FROM saved_queries WHERE id = ?1 OR fold(name) = fold(?2) LIMIT 1", params![by_id, name], |r| r.get(0)).optional()?)
}

fn conditions(c: &Connection, f: &EntryFilter) -> Result<(String, Vec<Value>)> {
    let q = query::compile(&f.query, &|n| lookup_saved(c, n))?;
    let (mut sql, mut p) = (q.sql, q.params);
    let mut and = |s: &str, v: Option<Value>| {
        sql.push_str(" AND ");
        sql.push_str(s);
        p.extend(v);
    };
    if let Some(id) = f.feed_id {
        and("e.feed_id = ?", Some(id.into()));
    }
    if let Some(id) = f.category_id {
        // 0: kategorisiz feed'ler
        if id == 0 {
            and("e.feed_id IN (SELECT id FROM feeds WHERE category_id IS NULL)", None);
        } else {
            and("e.feed_id IN (SELECT id FROM feeds WHERE category_id = ?)", Some(id.into()));
        }
    }
    if let Some(id) = f.label_id {
        and("e.id IN (SELECT entry_id FROM entry_labels WHERE label_id = ?)", Some(id.into()));
    }
    match f.view {
        View::All => {}
        View::Unread => and("e.is_read = 0", None),
        View::Starred => and("e.is_starred = 1", None),
    }
    Ok((sql, p))
}

pub fn list_entries(c: &Connection, f: &EntryFilter) -> Result<EntryPage> {
    let (mut sql, mut p) = conditions(c, f)?;
    let limit = f.limit.unwrap_or(100).clamp(1, 1000) as usize;
    let (cmp, dir) = match f.sort {
        Sort::Newest => ("<", "DESC"),
        Sort::Oldest => (">", "ASC"),
    };
    if let Some(cur) = f.cursor {
        sql.push_str(&format!(" AND (e.published_at, e.id) {cmp} (?, ?)"));
        p.extend([Value::from(cur.at), Value::from(cur.id)]);
    }
    p.push(Value::from(limit as i64 + 1));
    let mut s = c.prepare_cached(&format!(
        "SELECT {ROW_COLS} FROM entries e JOIN feeds f ON f.id = e.feed_id WHERE {sql} \
         ORDER BY e.published_at {dir}, e.id {dir} LIMIT ?"
    ))?;
    let mut entries = s.query_map(params_from_iter(p), entry_row)?.collect::<Result<Vec<_>, _>>()?;
    let next = (entries.len() > limit).then(|| {
        entries.truncate(limit);
        let last = &entries[limit - 1];
        Cursor { at: last.published_at, id: last.id }
    });
    Ok(EntryPage { entries, next })
}

pub fn count_entries(c: &Connection, f: &EntryFilter) -> Result<i64> {
    let (sql, p) = conditions(c, f)?;
    Ok(c.query_row(&format!("SELECT count(*) FROM entries e WHERE {sql}"), params_from_iter(p), |r| r.get(0))?)
}

pub fn entry(c: &Connection, id: Id) -> Result<Entry> {
    c.query_row(
        &format!(
            "SELECT {ROW_COLS}, e.content, e.full_content, e.categories, e.enclosure, e.play_pos \
             FROM entries e JOIN feeds f ON f.id = e.feed_id WHERE e.id = ?1"
        ),
        [id],
        |r| {
            Ok(Entry {
                row: entry_row(r)?,
                content: r.get(14)?,
                full_content: r.get(15)?,
                categories: serde_json::from_str(&r.get::<_, String>(16)?).unwrap_or_default(),
                enclosure: r.get::<_, Option<String>>(17)?.and_then(|s| serde_json::from_str(&s).ok()),
                play_pos: r.get(18)?,
            })
        },
    )
    .optional()?
    .ok_or(Error::NotFound)
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Upsert {
    pub added: Vec<Id>,
    pub updated: usize,
}

/// Aynı kayıt ikinci kez gelirse kopyalanmaz; içeriği değiştiyse yerinde güncellenir,
/// okundu/favori durumu ve (bağlantı aynıysa) çekilmiş tam metin korunur. İşlem (transaction) çağıranındır.
pub fn upsert_entries(c: &Connection, feed_id: Id, entries: &[ParsedEntry], seen_at: i64) -> Result<Upsert> {
    let mut out = Upsert::default();
    let mut find = c.prepare_cached("SELECT id, content_hash FROM entries WHERE feed_id = ?1 AND guid = ?2")?;
    let mut touch = c.prepare_cached("UPDATE entries SET last_seen_at = ?2 WHERE id = ?1")?;
    let mut update = c.prepare_cached(
        "UPDATE entries SET title = ?2, author = ?3, link = ?4, content = ?5, \
         text = CASE WHEN link = ?4 AND full_content IS NOT NULL THEN text ELSE ?6 END, categories = ?7, image = ?8, content_hash = ?9, \
         updated_at = ?10, last_seen_at = ?10, enclosure = ?11, video_id = ?12, \
         full_content = CASE WHEN link = ?4 THEN full_content END WHERE id = ?1",
    )?;
    let mut insert = c.prepare_cached(
        "INSERT INTO entries(feed_id, guid, title, author, link, content, text, categories, image, published_at, fetched_at, updated_at, \
         last_seen_at, content_hash, enclosure, video_id) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11,?11,?12,?13,?14)",
    )?;
    // Kaynak yeniden eskiye sıralar; tersten eklemek aynı tarihli kayıtlarda sırayı korur.
    for (i, e) in entries.iter().rev().enumerate() {
        let cats = serde_json::to_string(&e.categories)?;
        let enc = e.enclosure.as_ref().map(serde_json::to_string).transpose()?;
        let h = hash(&[&e.title, &e.author, &e.link, &e.content, &cats, enc.as_deref().unwrap_or("")]);
        let known: Option<(Id, String)> = find.query_row(params![feed_id, e.guid], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        match known {
            Some((id, old)) if old == h => {
                touch.execute(params![id, seen_at])?;
            }
            Some((id, _)) => {
                let text = html_to_text(&e.content);
                update.execute(params![id, e.title, e.author, e.link, e.content, text, cats, e.image, h, seen_at, enc, e.video_id])?;
                out.updated += 1;
            }
            None => {
                let text = html_to_text(&e.content);
                // Gelecekteki tarih kaydı listenin başına çiviler; tarihsiz kayıtlar bulunma anını alır.
                let at = e.published_at.filter(|t| *t > 0).unwrap_or(seen_at - (entries.len() - i) as i64 + 1).min(seen_at);
                insert.execute(params![feed_id, e.guid, e.title, e.author, e.link, e.content, text, cats, e.image, at, seen_at, h, enc, e.video_id])?;
                out.added.push(c.last_insert_rowid());
            }
        }
    }
    Ok(out)
}

fn id_list(ids: &[Id]) -> String {
    ids.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
}

pub fn set_read(c: &Connection, ids: &[Id], read: bool) -> Result<usize> {
    Ok(c.execute(
        &format!("UPDATE entries SET is_read = ?1, user_at = ?2 WHERE id IN ({}) AND is_read <> ?1", id_list(ids)),
        params![read, now()],
    )?)
}

pub fn set_starred(c: &Connection, ids: &[Id], starred: bool) -> Result<usize> {
    Ok(c.execute(
        &format!("UPDATE entries SET is_starred = ?1, user_at = ?2 WHERE id IN ({}) AND is_starred <> ?1", id_list(ids)),
        params![starred, now()],
    )?)
}

/// Görünümdeki her şeyi okundu yapar. `up_to`, kullanıcı listeyi görürken arka planda gelen
/// ve henüz görmediği kayıtların da okundu sayılmasını engeller. Geri almak için kimlikler döner.
pub fn mark_all_read(c: &Connection, f: &EntryFilter, up_to: i64) -> Result<Vec<Id>> {
    let (sql, mut p) = conditions(c, f)?;
    p.push(up_to.into());
    let ids: Vec<Id> = c
        .prepare(&format!("SELECT e.id FROM entries e WHERE {sql} AND e.is_read = 0 AND e.id <= ?"))?
        .query_map(params_from_iter(p), |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for chunk in ids.chunks(5000) {
        set_read(c, chunk, true)?;
    }
    Ok(ids)
}

pub fn max_entry_id(c: &Connection) -> Result<Id> {
    Ok(c.query_row("SELECT coalesce(max(id), 0) FROM entries", [], |r| r.get(0))?)
}

pub fn set_play_pos(c: &Connection, id: Id, pos: f64) -> Result<()> {
    if !pos.is_finite() || pos < 0.0 {
        return Err(Error::Invalid("position".into()));
    }
    affected(c.execute("UPDATE entries SET play_pos = ?2 WHERE id = ?1", params![id, pos])?)
}

pub fn set_full_content(c: &Connection, id: Id, html: &str) -> Result<()> {
    // Arama tam metni de kapsasın.
    affected(c.execute("UPDATE entries SET full_content = ?2, text = ?3 WHERE id = ?1", params![id, html, html_to_text(html)])?)
}

pub fn unread_total(c: &Connection) -> Result<i64> {
    Ok(c.query_row("SELECT count(*) FROM entries WHERE is_read = 0", [], |r| r.get(0))?)
}

// --------------------------------------------------------------- etiketler

pub fn labels(c: &Connection) -> Result<Vec<Label>> {
    let mut s = c.prepare_cached(
        "SELECT l.id, l.name, count(el.entry_id) FROM labels l LEFT JOIN entry_labels el ON el.label_id = l.id GROUP BY l.id ORDER BY fold(l.name)",
    )?;
    let v = s.query_map([], |r| Ok(Label { id: r.get(0)?, name: r.get(1)?, count: r.get(2)? }))?.collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn ensure_label(c: &Connection, name: &str) -> Result<Id> {
    let name = required(name)?;
    c.execute("INSERT OR IGNORE INTO labels(name) VALUES (?1)", [name])?;
    Ok(c.query_row("SELECT id FROM labels WHERE name = ?1", [name], |r| r.get(0))?)
}

pub fn rename_label(c: &Connection, id: Id, name: &str) -> Result<()> {
    let name = required(name)?;
    affected(c.execute("UPDATE labels SET name = ?2 WHERE id = ?1", params![id, name]).map_err(|e| unique(e, name))?)
}

pub fn delete_label(c: &Connection, id: Id) -> Result<()> {
    affected(c.execute("DELETE FROM labels WHERE id = ?1", [id])?)
}

pub fn set_label(c: &Connection, entry_id: Id, label_id: Id, on: bool) -> Result<()> {
    if on {
        c.execute("INSERT OR IGNORE INTO entry_labels(entry_id, label_id) VALUES (?1, ?2)", [entry_id, label_id])?;
    } else {
        c.execute("DELETE FROM entry_labels WHERE entry_id = ?1 AND label_id = ?2", [entry_id, label_id])?;
    }
    c.execute("UPDATE entries SET user_at = ?2 WHERE id = ?1", [entry_id, now()])?;
    Ok(())
}

// ------------------------------------------------------- kayıtlı sorgular

/// Bozuk ya da silinmiş bir sorguya başvuran kayıt listeyi düşürmez, sayacı 0 olur.
pub fn saved_queries(c: &Connection) -> Result<Vec<SavedQuery>> {
    let rows: Vec<(Id, String, String)> = c
        .prepare_cached("SELECT id, name, query FROM saved_queries ORDER BY sort, fold(name)")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .map(|(id, name, query)| {
            let unread = count_entries(c, &EntryFilter { query: query.clone(), view: View::Unread, ..Default::default() }).unwrap_or(0);
            SavedQuery { id, name, query, unread }
        })
        .collect())
}

/// `id` 0 ise ekler, değilse günceller.
pub fn save_query(c: &mut Connection, id: Id, name: &str, q: &str) -> Result<Id> {
    let name = required(name)?;
    let tx = c.transaction()?;
    let id = if id == 0 {
        tx.execute("INSERT INTO saved_queries(name, query) VALUES (?1, ?2)", [name, q]).map_err(|e| unique(e, name))?;
        tx.last_insert_rowid()
    } else {
        affected(tx.execute("UPDATE saved_queries SET name = ?2, query = ?3 WHERE id = ?1", params![id, name, q]).map_err(|e| unique(e, name))?)?;
        id
    };
    // Kaydettikten sonra derle: kendine başvuru ancak kayıt varken görünür.
    query::compile(&format!("S:{id}"), &|n| lookup_saved(&tx, n))?;
    tx.commit()?;
    Ok(id)
}

pub fn delete_query(c: &Connection, id: Id) -> Result<()> {
    affected(c.execute("DELETE FROM saved_queries WHERE id = ?1", [id])?)
}

// ---------------------------------------------------------------- kurallar

pub fn rules(c: &Connection) -> Result<Vec<Rule>> {
    let mut s = c.prepare_cached("SELECT id, name, query, actions, enabled FROM rules ORDER BY sort, id")?;
    let v = s
        .query_map([], |r| {
            Ok(Rule {
                id: r.get(0)?,
                name: r.get(1)?,
                query: r.get(2)?,
                actions: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
                enabled: r.get(4)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

pub fn save_rule(c: &Connection, r: &Rule) -> Result<Id> {
    let name = required(&r.name)?;
    if r.query.trim().is_empty() {
        // Boş sorgu her şeyle eşleşir; yanlışlıkla bütün haberleri okundu yapmasın.
        return Err(Error::Invalid("emptyQuery".into()));
    }
    query::compile(&r.query, &|n| lookup_saved(c, n))?;
    let actions = serde_json::to_string(&r.actions)?;
    if r.id == 0 {
        c.execute("INSERT INTO rules(name, query, actions, enabled) VALUES (?1,?2,?3,?4)", params![name, r.query, actions, r.enabled])?;
        return Ok(c.last_insert_rowid());
    }
    affected(c.execute("UPDATE rules SET name=?2, query=?3, actions=?4, enabled=?5 WHERE id=?1", params![r.id, name, r.query, actions, r.enabled])?)?;
    Ok(r.id)
}

pub fn delete_rule(c: &Connection, id: Id) -> Result<()> {
    affected(c.execute("DELETE FROM rules WHERE id = ?1", [id])?)
}

/// Kuralın kimleri etkileyeceğini kaydetmeden gösterir.
pub fn matching(c: &Connection, q: &str, within: Option<&[Id]>) -> Result<Vec<Id>> {
    let k = query::compile(q, &|n| lookup_saved(c, n))?;
    let scope = within.map(|w| format!("e.id IN ({}) AND ", id_list(w))).unwrap_or_default();
    let v = c
        .prepare(&format!("SELECT e.id FROM entries e WHERE {scope}{}", k.sql))?
        .query_map(params_from_iter(k.params), |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

/// Etkin kuralları verilen kayıtlara uygular; bildirim isteyen kayıtların kimliklerini döner.
pub fn apply_rules(c: &Connection, ids: &[Id]) -> Result<Vec<Id>> {
    let mut notify = Vec::new();
    if ids.is_empty() {
        return Ok(notify);
    }
    for rule in rules(c)?.into_iter().filter(|r| r.enabled) {
        // Tek bir bozuk kural yenilemeyi durdurmasın.
        let hit = match matching(c, &rule.query, Some(ids)) {
            Ok(h) => h,
            Err(e) => {
                log::warn!("rule {} skipped: {e}", rule.id);
                continue;
            }
        };
        run_actions(c, &rule.actions, &hit)?;
        if rule.actions.notify {
            notify.extend(hit);
        }
    }
    notify.sort_unstable();
    notify.dedup();
    Ok(notify)
}

/// Feed'in kuraldan geçmemiş bütün kayıtlarına kuralları bir kez uygular.
pub fn apply_pending(c: &Connection, feed_id: Id) -> Result<Vec<Id>> {
    let ids = c
        .prepare_cached("SELECT id FROM entries WHERE feed_id = ?1 AND rules_pending = 1 ORDER BY id")?
        .query_map([feed_id], |r| r.get(0))?
        .collect::<Result<Vec<Id>, _>>()?;
    let notify = apply_rules(c, &ids)?;
    c.prepare_cached("UPDATE entries SET rules_pending = 0 WHERE feed_id = ?1 AND rules_pending = 1")?.execute([feed_id])?;
    Ok(notify)
}

pub fn run_actions(c: &Connection, a: &RuleActions, ids: &[Id]) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let list = id_list(ids);
    if a.mark_read {
        c.execute(&format!("UPDATE entries SET is_read = 1 WHERE id IN ({list})"), [])?;
    }
    if a.star {
        c.execute(&format!("UPDATE entries SET is_starred = 1 WHERE id IN ({list})"), [])?;
    }
    for l in a.labels.iter().filter(|l| !l.trim().is_empty()) {
        let id = ensure_label(c, l)?;
        c.execute(&format!("INSERT OR IGNORE INTO entry_labels(entry_id, label_id) SELECT id, ?1 FROM entries WHERE id IN ({list})"), [id])?;
    }
    Ok(())
}

// ------------------------------------------------------------- saklama

/// Eski kayıtları siler. Favori, etiketli ve okunmamış kayıtlara dokunmaz. Kaynakta hâlâ
/// duran kayıtlar da kalır; silinselerdi bir sonraki yenilemede "yeni" diye geri gelirlerdi.
pub fn purge(c: &Connection, default_days: Option<i64>, default_max: Option<i64>) -> Result<usize> {
    let safe = "e.is_starred = 0 AND e.is_read = 1 AND NOT EXISTS(SELECT 1 FROM entry_labels WHERE entry_id = e.id) \
                AND e.last_seen_at < coalesce(f.last_content_at, 0)";
    let mut n = c.execute(
        &format!(
            "DELETE FROM entries WHERE id IN (SELECT e.id FROM entries e JOIN feeds f ON f.id = e.feed_id \
             WHERE {safe} AND e.published_at < ?1 - 86400 * coalesce(f.keep_days, ?2))"
        ),
        params![now(), default_days],
    )?;
    n += c.execute(
        &format!(
            "DELETE FROM entries WHERE id IN (SELECT id FROM (SELECT e.id, {safe} AS ok, coalesce(f.keep_max, ?1) AS lim, \
             row_number() OVER (PARTITION BY e.feed_id ORDER BY e.published_at DESC, e.id DESC) AS rn \
             FROM entries e JOIN feeds f ON f.id = e.feed_id) WHERE ok AND rn > lim)"
        ),
        params![default_max],
    )?;
    Ok(n)
}
