use crate::state::App;
use suzgec_core::{engine::Summary, store};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

/// Arayüz dilinden bağımsız üretilen tek metinler bunlar.
pub struct Texts {
    pub show: &'static str,
    pub refresh: &'static str,
    pub quit: &'static str,
    new_one: &'static str,
    new_many: &'static str,
    pub personal: &'static str,
}

pub fn texts(lang: &str) -> Texts {
    let lang = if lang == "system" { system_lang() } else { lang.to_owned() };
    match lang.as_str() {
        "tr" => Texts { show: "Süzgeç'i göster", refresh: "Şimdi yenile", quit: "Çıkış", new_one: "yeni haber", new_many: "yeni haber", personal: "Kişisel" },
        "de" => Texts { show: "Süzgeç anzeigen", refresh: "Jetzt aktualisieren", quit: "Beenden", new_one: "neuer Artikel", new_many: "neue Artikel", personal: "Privat" },
        _ => Texts { show: "Show Süzgeç", refresh: "Refresh now", quit: "Quit", new_one: "new article", new_many: "new articles", personal: "Personal" },
    }
}

pub fn system_lang() -> String {
    let raw = locale();
    let l = raw.get(..2).unwrap_or("en").to_lowercase();
    if matches!(l.as_str(), "tr" | "en" | "de") { l } else { "en".into() }
}

fn locale() -> String {
    sys_locale::get_locale().unwrap_or_else(|| "en".into())
}

pub fn new_entries(app: &AppHandle, sum: &Summary) {
    let st = app.state::<App>();
    let s = st.settings();
    // Pencere önündeyken bildirim göstermek kullanıcıyı gördüğü şeyle rahatsız etmektir.
    let focused = app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false));
    if focused {
        return;
    }
    let show = |title: String, body: String| {
        if let Err(e) = app.notification().builder().title(title).body(body).show() {
            log::warn!("notification: {e}");
        }
    };
    // Kuralla istenen bildirimler tek tek, en çok üç tane; fazlası özetlenir.
    let db = st.engine.db();
    if !sum.notify.is_empty() {
        for id in sum.notify.iter().take(3) {
            if let Ok(e) = store::entry(&db.read(), *id) {
                show(e.row.feed_title, e.row.title);
            }
        }
    }
    let rest = if s.notify_new { sum.audible.saturating_sub(sum.notify.len().min(3)) } else { sum.notify.len().saturating_sub(3) };
    if rest > 0 {
        let t = texts(&s.lang);
        show("Süzgeç".into(), format!("{rest} {}", if rest == 1 { t.new_one } else { t.new_many }));
    }
}
