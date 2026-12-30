use crate::{
    notify,
    state::{self, App},
};
use std::sync::atomic::Ordering;
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

const ID: &str = "suzgec";

pub fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let t = notify::texts(&app.state::<App>().settings().lang);
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "show", t.show, true, None::<&str>)?,
            &MenuItem::with_id(app, "refresh", t.refresh, true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", t.quit, true, None::<&str>)?,
        ],
    )
}

/// Tepsi kurulamazsa (bazı Linux masaüstleri) uygulama yine çalışır; o zaman pencereyi
/// kapatmak gizlemek yerine çıkmak demektir.
pub fn create(app: &AppHandle) {
    let build = || -> tauri::Result<()> {
        let mac = cfg!(target_os = "macos");
        let icon = Image::from_bytes(if mac { include_bytes!("../icons/tray-template.png").as_slice() } else { include_bytes!("../icons/tray.png").as_slice() })?;
        let b = TrayIconBuilder::with_id(ID);
        let b = if mac { b.icon_templated(icon) } else { b.icon(icon) };
        b.tooltip("Süzgeç")
            .menu(&menu(app)?)
            .show_menu_on_left_click(mac)
            .on_menu_event(|app, e| match e.id().as_ref() {
                "show" => show(app),
                "refresh" => {
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let ids = crate::commands::all_feed_ids(&app);
                        let _ = state::refresh(&app, Some(ids)).await;
                    });
                }
                "quit" => app.exit(0),
                _ => {}
            })
            .on_tray_icon_event(|tray, e| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                    if !cfg!(target_os = "macos") {
                        show(tray.app_handle());
                    }
                }
            })
            .build(app)?;
        Ok(())
    };
    match build() {
        Ok(()) => app.state::<App>().has_tray.store(true, Ordering::SeqCst),
        Err(e) => log::warn!("tray unavailable: {e}"),
    }
    update_badge(app);
}

/// Dil değişince menü yeniden kurulur.
pub fn relabel(app: &AppHandle) {
    if let (Some(t), Ok(m)) = (app.tray_by_id(ID), menu(app)) {
        let _ = t.set_menu(Some(m));
    }
}

pub fn update_badge(app: &AppHandle) {
    let n = state::unread(app);
    if let Some(t) = app.tray_by_id(ID) {
        let _ = t.set_tooltip(Some(if n > 0 { format!("Süzgeç ({n})") } else { "Süzgeç".into() }));
        #[cfg(target_os = "macos")]
        let _ = t.set_title(if n > 0 { Some(n.to_string()) } else { None });
    }
    #[cfg(not(target_os = "windows"))]
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_badge_count((n > 0).then_some(n));
    }
}
