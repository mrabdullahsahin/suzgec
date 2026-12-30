use serde::Serialize;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, MutexGuard,
};
use suzgec_core::{
    engine::Progress,
    profile::Profiles,
    server::{FeedServer, Internal},
    settings::Settings,
    store, Engine, Result,
};
use tauri::{AppHandle, Emitter, Manager};

pub struct App {
    pub engine: Arc<Engine>,
    pub internal: Internal,
    pub profiles: Mutex<Profiles>,
    pub feed_server: Mutex<Option<FeedServer>>,
    pub refreshing: AtomicBool,
    pub has_tray: AtomicBool,
}

pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub added: usize,
}

impl App {
    pub fn settings(&self) -> Settings {
        Settings::load(&self.engine.db().read()).unwrap_or_default()
    }
}

/// Listeyi, sayaçları ve tepsiyi tazeler.
pub fn changed(app: &AppHandle, added: usize) {
    let _ = app.emit("changed", Changed { added });
    crate::tray::update_badge(app);
}

/// Aynı anda tek toplu yenileme; ikinci istek ilkini bekletmeden döner.
pub async fn refresh(app: &AppHandle, only: Option<Vec<i64>>) -> Result<suzgec_core::engine::Summary> {
    let st = app.state::<App>();
    let bulk = only.as_ref().is_none_or(|v| v.len() > 1);
    if bulk && st.refreshing.swap(true, Ordering::SeqCst) {
        return Ok(Default::default());
    }
    // Yenileme yarıda kesilse de bayrak iner; yoksa bir daha hiç yenilenmez.
    let _done = bulk.then(|| Done(&st.refreshing));
    let sum = st
        .engine
        .refresh(only, |p: Progress| {
            let _ = app.emit("progress", p);
        })
        .await?;
    if sum.added > 0 || sum.failed > 0 {
        changed(app, sum.added);
    }
    crate::notify::new_entries(app, &sum);
    Ok(sum)
}

struct Done<'a>(&'a AtomicBool);
impl Drop for Done<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub async fn background(app: AppHandle) {
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    let mut round = 0u64;
    loop {
        if let Err(e) = refresh(&app, None).await {
            log::warn!("scheduled refresh: {e}");
        }
        // Saklama süresi temizliği açılışta ve sonra altı saatte bir.
        if round.is_multiple_of(360) {
            let engine = app.state::<App>().engine.clone();
            match tauri::async_runtime::spawn_blocking(move || engine.purge()).await {
                Ok(Ok(n)) if n > 0 => {
                    log::info!("retention removed {n} entries");
                    changed(&app, 0);
                }
                Ok(Err(e)) => log::warn!("retention: {e}"),
                _ => {}
            }
        }
        round += 1;
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
    }
}

pub async fn apply_feed_server(app: &AppHandle) -> Result<()> {
    let st = app.state::<App>();
    let s = st.settings();
    // Önce eskisi kapansın ki aynı kapı yeniden açılabilsin.
    let old = lock(&st.feed_server).take();
    if old.is_some() {
        drop(old);
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
    if s.feed_server {
        let fs = FeedServer::start(st.engine.clone(), s.feed_server_port, s.feed_server_key).await?;
        *lock(&st.feed_server) = Some(fs);
    }
    Ok(())
}

pub fn unread(app: &AppHandle) -> i64 {
    let st = app.state::<App>();
    let db = st.engine.db();
    let n = store::unread_total(&db.read()).unwrap_or(0);
    n
}
