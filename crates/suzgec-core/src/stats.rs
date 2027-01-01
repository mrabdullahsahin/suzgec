use crate::{error::Result, model::Id, now};
use rusqlite::Connection;
use serde::Serialize;

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FeedStat {
    pub feed_id: Id,
    pub title: String,
    pub total: i64,
    pub last_30: i64,
    pub per_week: f64,
    pub read_ratio: f64,
    pub last_entry_at: Option<i64>,
    pub error_count: i64,
    pub last_error: Option<String>,
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub total: i64,
    pub unread: i64,
    pub starred: i64,
    pub db_bytes: i64,
    /// [gün 0=Pazartesi][saat], yerel saatle, son 90 gün.
    pub heatmap: Vec<[i64; 24]>,
    /// Son 30 gün, eskiden yeniye.
    pub daily: Vec<i64>,
    pub feeds: Vec<FeedStat>,
}

pub fn collect(c: &Connection) -> Result<Stats> {
    let t = now();
    let (total, unread, starred) = c.query_row(
        "SELECT count(*), coalesce(sum(is_read = 0), 0), coalesce(sum(is_starred), 0) FROM entries",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let db_bytes = c.query_row("SELECT page_count * page_size FROM pragma_page_count, pragma_page_size", [], |r| r.get(0))?;

    let mut heatmap = vec![[0i64; 24]; 7];
    let mut s = c.prepare(
        "SELECT (strftime('%w', published_at, 'unixepoch', 'localtime') + 6) % 7, CAST(strftime('%H', published_at, 'unixepoch', 'localtime') AS INTEGER), count(*) \
         FROM entries WHERE published_at > ?1 GROUP BY 1, 2",
    )?;
    for row in s.query_map([t - 90 * 86400], |r| Ok((r.get::<_, u32>(0)? as usize, r.get::<_, u32>(1)? as usize, r.get::<_, i64>(2)?)))? {
        let (d, h, n) = row?;
        heatmap[d][h] = n;
    }

    let mut daily = vec![0i64; 30];
    let mut s = c.prepare(
        "SELECT CAST(julianday('now', 'localtime', 'start of day') - julianday(published_at, 'unixepoch', 'localtime', 'start of day') AS INTEGER) d, count(*) \
         FROM entries WHERE published_at > ?1 GROUP BY 1 HAVING d BETWEEN 0 AND 29",
    )?;
    for row in s.query_map([t - 31 * 86400], |r| Ok((r.get::<_, u32>(0)? as usize, r.get::<_, i64>(1)?)))? {
        let (d, n) = row?;
        daily[29 - d] = n;
    }

    let feeds = c
        .prepare(
            "SELECT f.id, f.title, count(e.id), coalesce(sum(e.published_at > ?1), 0), coalesce(avg(e.is_read), 0), max(e.published_at), \
             f.error_count, f.last_error, min(e.published_at) FROM feeds f LEFT JOIN entries e ON e.feed_id = f.id GROUP BY f.id ORDER BY 4 DESC, fold(f.title)",
        )?
        .query_map([t - 30 * 86400], |r| {
            let last_30: i64 = r.get(3)?;
            // Bir haftalık feed'i 30 güne bölmek sıklığı olduğundan az gösterir.
            let age_days = r.get::<_, Option<i64>>(8)?.map_or(30.0, |m| ((t - m) as f64 / 86400.0).clamp(7.0, 30.0));
            Ok(FeedStat {
                feed_id: r.get(0)?,
                title: r.get(1)?,
                total: r.get(2)?,
                last_30,
                per_week: last_30 as f64 / age_days * 7.0,
                read_ratio: r.get(4)?,
                last_entry_at: r.get(5)?,
                error_count: r.get(6)?,
                last_error: r.get(7)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(Stats { total, unread, starred, db_bytes, heatmap, daily, feeds })
}
