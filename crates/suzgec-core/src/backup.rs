//! Tek dosyalık yedek alma ve geri yükleme.

use crate::{
    db::{self, Db},
    error::{Error, Result},
};
use rusqlite::{backup::Backup, Connection, OpenFlags};
use std::{path::Path, time::Duration};

pub fn create(db: &Db, target: &Path) -> Result<()> {
    if same_file(db.path(), target) {
        return Err(Error::Backup("sameFile".into()));
    }
    // Yarım kalan yedek eskisinin üzerine yazmasın: önce geçici dosya, sonra taşıma.
    let tmp = target.with_extension("suzgec-tmp");
    let _ = std::fs::remove_file(&tmp);
    let res = (|| {
        let src = db.read();
        let mut dst = Connection::open(&tmp)?;
        Backup::new(&src, &mut dst)?.run_to_completion(1000, Duration::ZERO, None)?;
        dst.pragma_update(None, "journal_mode", "DELETE")?;
        dst.close().map_err(|(_, e)| e)?;
        Ok(())
    })();
    match res {
        Ok(()) => Ok(std::fs::rename(&tmp, target)?),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Dosya bizim yedeğimiz değilse ya da bozuksa mevcut veriye dokunmadan hata döner.
pub fn restore(db: &Db, source: &Path) -> Result<()> {
    if same_file(db.path(), source) {
        return Err(Error::Backup("sameFile".into()));
    }
    let src = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    validate(&src)?;
    let mut live = db.write();
    Backup::new(&src, &mut live)?.run_to_completion(1000, Duration::ZERO, None)?;
    db.replaced();
    live.pragma_update(None, "journal_mode", "WAL")?;
    db::migrate(&mut live)?;
    drop(live);
    db.reload_plugins();
    Ok(())
}

fn validate(src: &Connection) -> Result<()> {
    let bad = |m: &str| Error::Backup(m.into());
    let app: i32 = src.pragma_query_value(None, "application_id", |r| r.get(0)).map_err(|_| bad("notABackup"))?;
    if app != db::APPLICATION_ID {
        return Err(bad("notABackup"));
    }
    let version: i64 = src.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version > db::schema_version() || version < 1 {
        return Err(bad("newerVersion"));
    }
    let check: String = src.query_row("PRAGMA quick_check(1)", [], |r| r.get(0)).map_err(|_| bad("corrupt"))?;
    if check != "ok" {
        return Err(bad("corrupt"));
    }
    // Yedek başka birinden gelmiş olabilir. Şemaya gizlenmiş tetikleyici ya da görünüm kabul edilmez.
    let mut fresh = Connection::open_in_memory()?;
    db::register_functions(&fresh)?;
    db::migrate_to(&mut fresh, version as usize)?;
    if schema(src)? != schema(&fresh)? {
        return Err(bad("unexpectedSchema"));
    }
    Ok(())
}

fn schema(c: &Connection) -> Result<Vec<(String, String, String)>> {
    let v = c
        .prepare("SELECT type, name, coalesce(sql, '') FROM sqlite_master WHERE substr(name, 1, 7) <> 'sqlite_' ORDER BY type, name")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}
