//! SQLite bağlantıları, şema ve özel SQL fonksiyonları.

use crate::{
    error::{Error, Result},
    plugin::{self, Plugin},
    text::fold,
};
use rusqlite::{functions::FunctionFlags, Connection, OpenFlags};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::Duration,
};

/// "SZGC": yedek dosyasının gerçekten bize ait olduğunu anlamak için.
pub const APPLICATION_ID: i32 = 0x535A_4743;

const MIGRATIONS: &[&str] = &[include_str!("schema/001_init.sql")];

pub struct Db {
    path: PathBuf,
    write: Mutex<Connection>,
    read: Mutex<Connection>,
    /// Yedekten dönülünce artar; o sırada ağda olan işler eski kimliklerle yazmasın.
    generation: AtomicU64,
    plugins: Mutex<Option<Arc<Vec<Plugin>>>>,
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut write = Connection::open(path)?;
        write.busy_timeout(Duration::from_secs(10))?;
        write.pragma_update(None, "journal_mode", "WAL")?;
        write.pragma_update(None, "synchronous", "NORMAL")?;
        write.pragma_update(None, "foreign_keys", true)?;
        write.pragma_update(None, "temp_store", "MEMORY")?;
        register_functions(&write)?;
        migrate(&mut write)?;

        let read = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        read.busy_timeout(Duration::from_secs(10))?;
        read.pragma_update(None, "temp_store", "MEMORY")?;
        register_functions(&read)?;

        Ok(Db { path: path.to_owned(), write: Mutex::new(write), read: Mutex::new(read), generation: AtomicU64::new(0), plugins: Mutex::default() })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Bir iş parçacığı kilidi tutarken çökerse veri bozulmaz (SQLite işlemi geri alır),
    /// o yüzden zehirlenmiş kilit yok sayılır.
    pub fn write(&self) -> MutexGuard<'_, Connection> {
        self.write.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn read(&self) -> MutexGuard<'_, Connection> {
        self.read.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    /// Yazma kilidi tutulurken çağrılır.
    pub(crate) fn replaced(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    /// Etkin eklentiler; her profilin kendi listesi vardır. Okuma kilidi tutulurken çağrılmaz.
    pub fn plugins(&self) -> Result<Arc<Vec<Plugin>>> {
        let mut cache = self.plugins.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = cache.as_ref() {
            return Ok(p.clone());
        }
        let loaded = Arc::new(plugin::load_enabled(&self.read())?);
        *cache = Some(loaded.clone());
        Ok(loaded)
    }

    pub fn reload_plugins(&self) {
        *self.plugins.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

pub fn migrate(conn: &mut Connection) -> Result<()> {
    migrate_to(conn, MIGRATIONS.len())
}

pub fn migrate_to(conn: &mut Connection, target: usize) -> Result<()> {
    let version: usize = conn.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))? as usize;
    if version > MIGRATIONS.len() {
        return Err(Error::Backup(format!("newer schema version {version}")));
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().take(target).skip(version) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.pragma_update(None, "application_id", APPLICATION_ID)?;
        tx.commit()?;
    }
    Ok(())
}

pub fn schema_version() -> i64 {
    MIGRATIONS.len() as i64
}

pub fn register_functions(conn: &Connection) -> Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC | FunctionFlags::SQLITE_INNOCUOUS;
    conn.create_scalar_function("fold", 1, flags, |ctx| {
        Ok(ctx.get::<Option<String>>(0)?.map(|s| fold(&s)))
    })?;
    // `X REGEXP Y`, SQLite'ta regexp(Y, X) çağrısıdır.
    conn.create_scalar_function("regexp", 2, flags, |ctx| {
        let re = ctx.get_or_create_aux(0, |v| -> std::result::Result<_, Box<dyn std::error::Error + Send + Sync>> {
            Ok(regex::Regex::new(v.as_str()?)?)
        })?;
        Ok(ctx.get::<Option<String>>(1)?.is_some_and(|text| re.is_match(&text)))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_twice_and_keeps_data() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("alt/x.db");
        {
            let db = Db::open(&p).unwrap();
            db.write().execute("INSERT INTO categories(name) VALUES ('a')", []).unwrap();
        }
        let db = Db::open(&p).unwrap();
        let n: i64 = db.read().query_row("SELECT count(*) FROM categories", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
        let app: i32 = db.read().pragma_query_value(None, "application_id", |r| r.get(0)).unwrap();
        assert_eq!(app, APPLICATION_ID);
    }

    #[test]
    fn refuses_a_newer_schema() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.db");
        Connection::open(&p).unwrap().pragma_update(None, "user_version", 999).unwrap();
        assert!(Db::open(&p).is_err());
    }

    #[test]
    fn regexp_function_works() {
        let c = Connection::open_in_memory().unwrap();
        register_functions(&c).unwrap();
        let m = |p: &str, t: &str| -> bool { c.query_row("SELECT ?1 REGEXP ?2", [t, p], |r| r.get(0)).unwrap() };
        assert!(m("(?i)rust", "Learning RUST"));
        assert!(!m("^rust", "Learning rust"));
        assert!(c.query_row("SELECT 'a' REGEXP '('", [], |r| r.get::<_, bool>(0)).is_err());
    }
}
