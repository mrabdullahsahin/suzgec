mod commands;
mod notify;
mod state;
mod tray;
mod updates;

use state::{lock, App};
use std::sync::{atomic::Ordering, Arc};
use suzgec_core::{profile::Profiles, server::Internal, Engine};
use tauri::{Manager, RunEvent, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // Testler ve taşınabilir kullanım için veri klasörü değiştirilebilir.
    let dir = match std::env::var_os("SUZGEC_DATA_DIR") {
        Some(d) => d.into(),
        None => app.path().app_data_dir()?,
    };
    let profiles = Profiles::load(&dir.join("profiles"), notify::texts("system").personal)?;
    let engine = Arc::new(Engine::new(profiles.open_active()?)?);
    let internal = tauri::async_runtime::block_on(Internal::start())?;
    app.manage(App {
        engine,
        internal,
        profiles: profiles.into(),
        feed_server: Default::default(),
        refreshing: Default::default(),
        has_tray: Default::default(),
    });
    let handle = app.handle().clone();
    if app.config().plugins.0.contains_key("updater") {
        handle.plugin(tauri_plugin_updater::Builder::new().build())?;
    }
    tray::create(&handle);
    if std::env::var_os("SUZGEC_NO_BACKGROUND").is_none() {
        tauri::async_runtime::spawn(state::background(handle.clone()));
    }
    tauri::async_runtime::spawn(async move {
        if let Err(e) = state::apply_feed_server(&handle).await {
            log::warn!("feed server: {e}");
        }
        // Pencere arayüz boyanınca görünür; arayüz bir hatayla açılamazsa gizli kalmasın.
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        if let Some(w) = handle.get_webview_window("main").filter(|w| !w.is_visible().unwrap_or(true)) {
            if !std::env::args().any(|a| a == "--hidden") {
                let _ = w.show();
            }
        }
    });
    Ok(())
}

pub fn run() {
    use commands::*;
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| tray::show(app)))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .level_for("html5ever", log::LevelFilter::Error)
                .max_file_size(1_000_000)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepOne)
                .build(),
        )
        .plugin(tauri_plugin_window_state::Builder::new().with_state_flags(tauri_plugin_window_state::StateFlags::all() - tauri_plugin_window_state::StateFlags::VISIBLE).build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            if let Err(e) = setup(app) {
                log::error!("startup failed: {e}");
                app.dialog().message(e.to_string()).title("Süzgeç").kind(MessageDialogKind::Error).blocking_show();
                return Err(e);
            }
            Ok(())
        })
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                let st = w.state::<App>();
                if st.has_tray.load(Ordering::SeqCst) && st.settings().close_to_tray {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            boot, ready, sidebar, settings_save, entries, entries_count, entry_open, entry_full, entries_read, entries_star, entries_read_all,
            entry_play_pos, player_url, query_check, feed_discover, feed_add, feed_edit, feed_move, feed_delete, feeds_refresh, category_save,
            category_delete, label_toggle, label_rename, label_delete, search_save, search_delete, rules, rule_save, rule_delete, rule_run,
            scrape_preview, picker_open, opml_import, opml_export, entries_export, backup_create, backup_restore, open_external, share, statistics,
            profile_save, profile_delete, profile_switch, plugins, plugin_install, plugin_enable, plugin_delete, update_check, update_install
        ])
        .build(tauri::generate_context!())
        .expect("Süzgeç başlatılamadı");
    app.run(|app, e| match e {
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => tray::show(app),
        RunEvent::Exit => {
            // WAL dosyasını ana dosyaya işle ki kullanıcı klasörü kopyalarsa eksik kalmasın.
            if let Some(st) = app.try_state::<App>() {
                let _ = lock(&st.feed_server).take();
                let _ = st.engine.db().write().execute_batch("PRAGMA optimize; PRAGMA wal_checkpoint(TRUNCATE);");
            }
        }
        _ => {}
    });
}
