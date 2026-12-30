//! Arayüzün çağırabildiği her şey. Dosya yolları arayüzden alınmaz; seçim pencereleri burada açılır.

use crate::{
    notify,
    state::{self, changed, lock, App},
    tray, updates,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use suzgec_core::{
    backup, discover, export, feed,
    model::*,
    net::parse_url,
    opml, plugin,
    profile::{Profile, Profiles},
    query, scrape,
    settings::Settings,
    stats, store, Error, Result,
};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

type S<'a> = State<'a, App>;

pub fn all_feed_ids(app: &AppHandle) -> Vec<Id> {
    let db = app.state::<App>().engine.db();
    let v = store::feeds(&db.read()).unwrap_or_default();
    v.into_iter().map(|f| f.id).collect()
}

// ------------------------------------------------------------- genel durum

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sidebar {
    feeds: Vec<Feed>,
    categories: Vec<Category>,
    labels: Vec<Label>,
    queries: Vec<SavedQuery>,
    unread: i64,
    starred: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Boot {
    settings: Settings,
    system_lang: String,
    version: String,
    platform: &'static str,
    profiles: Vec<Profile>,
    active_profile: String,
}

#[tauri::command(async)]
pub fn boot(app: AppHandle, st: S) -> Boot {
    let p = lock(&st.profiles);
    Boot {
        settings: st.settings(),
        system_lang: notify::system_lang(),
        version: app.package_info().version.to_string(),
        platform: std::env::consts::OS,
        profiles: p.list.clone(),
        active_profile: p.active.clone(),
    }
}

/// Arayüz ilk kez boyandığında çağırır.
#[tauri::command(async)]
pub fn ready(app: AppHandle, st: S) {
    if std::env::var_os("SUZGEC_SMOKE").is_some() {
        // Derleme denetimi (scripts/smoke.mjs): arayüz, komut köprüsü ve veritabanı çalışıyorsa kapan.
        let ok = Settings::load(&st.engine.db().read()).and_then(|s| s.save(&st.engine.db().write())).is_ok();
        std::process::exit(i32::from(!ok));
    }
    if !std::env::args().any(|a| a == "--hidden") {
        tray::show(&app);
    }
}

#[tauri::command(async)]
pub fn sidebar(st: S) -> Result<Sidebar> {
    let db = st.engine.db();
    let c = db.read();
    Ok(Sidebar {
        feeds: store::feeds(&c)?,
        categories: store::categories(&c)?,
        labels: store::labels(&c)?,
        queries: store::saved_queries(&c)?,
        unread: store::unread_total(&c)?,
        starred: store::count_entries(&c, &EntryFilter { view: View::Starred, ..Default::default() })?,
    })
}

#[tauri::command]
pub async fn settings_save(app: AppHandle, st: S<'_>, settings: Settings) -> Result<Settings> {
    let old = st.settings();
    let new = settings.save(&st.engine.db().write())?;
    if old.lang != new.lang {
        tray::relabel(&app);
    }
    if old.refresh_min != new.refresh_min {
        // Yeni aralık bir sonraki turda geçerli olsun diye beklemeyi sıfırla.
        st.engine.db().write().execute("UPDATE feeds SET next_fetch_at = 0 WHERE refresh_sec IS NULL", [])?;
    }
    if old.feed_server != new.feed_server || (new.feed_server && (old.feed_server_port, &old.feed_server_key) != (new.feed_server_port, &new.feed_server_key)) {
        if let Err(e) = state::apply_feed_server(&app).await {
            // Kapı doluysa ayar "açık" görünüp çalışmıyor olmasın.
            Settings { feed_server: false, ..new }.save(&st.engine.db().write())?;
            return Err(e);
        }
    }
    Ok(new)
}

// --------------------------------------------------------------- makaleler

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    #[serde(flatten)]
    page: EntryPage,
    max_id: Id,
}

#[tauri::command(async)]
pub fn entries(st: S, filter: EntryFilter) -> Result<Page> {
    let db = st.engine.db();
    let c = db.read();
    let max_id = store::max_entry_id(&c)?;
    Ok(Page { page: store::list_entries(&c, &filter)?, max_id })
}

#[tauri::command(async)]
pub fn entries_count(st: S, filter: EntryFilter) -> Result<i64> {
    store::count_entries(&st.engine.db().read(), &filter)
}

#[tauri::command(async)]
pub fn entry_open(st: S, id: Id) -> Result<Entry> {
    st.engine.open_entry(id)
}

#[tauri::command]
pub async fn entry_full(st: S<'_>, id: Id) -> Result<String> {
    st.engine.fetch_full(id).await
}

#[tauri::command(async)]
pub fn entries_read(app: AppHandle, st: S, ids: Vec<Id>, read: bool) -> Result<()> {
    store::set_read(&st.engine.db().write(), &ids, read)?;
    tray::update_badge(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn entries_star(st: S, ids: Vec<Id>, starred: bool) -> Result<()> {
    store::set_starred(&st.engine.db().write(), &ids, starred)?;
    Ok(())
}

#[tauri::command(async)]
pub fn entries_read_all(app: AppHandle, st: S, filter: EntryFilter, up_to: Id) -> Result<Vec<Id>> {
    let ids = store::mark_all_read(&st.engine.db().write(), &filter, up_to)?;
    tray::update_badge(&app);
    Ok(ids)
}

#[tauri::command(async)]
pub fn entry_play_pos(st: S, id: Id, pos: f64) -> Result<()> {
    store::set_play_pos(&st.engine.db().write(), id, pos)
}

#[tauri::command]
pub fn player_url(st: S, video: String) -> Result<String> {
    st.internal.player_url(&video)
}

/// Yazarken doğrulama; hata varsa konumu ve nedeni döner.
#[tauri::command(async)]
pub fn query_check(st: S, q: String) -> Result<()> {
    let db = st.engine.db();
    let c = db.read();
    query::compile(&q, &|n| store::lookup_saved(&c, n)).map(|_| ())
}

// ----------------------------------------------------------------- feed'ler

#[tauri::command]
pub async fn feed_discover(st: S<'_>, url: String) -> Result<Vec<discover::Candidate>> {
    discover::discover(&st.engine.http, &url).await
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddFeed {
    url: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    site_url: String,
    category_id: Option<Id>,
    #[serde(default)]
    new_category: String,
    #[serde(default)]
    kind: FeedKind,
    scrape: Option<ScrapeConfig>,
}

/// Ekler ve ilk içeriği hemen çeker. İlk çekiş başarısız olursa feed yine de durur, hatası görünür.
#[tauri::command]
pub async fn feed_add(app: AppHandle, st: S<'_>, feed: AddFeed) -> Result<Id> {
    let db = st.engine.db();
    let id = {
        let c = db.write();
        let category_id = if feed.new_category.trim().is_empty() { feed.category_id } else { Some(store::ensure_category(&c, &feed.new_category)?) };
        store::add_feed(
            &c,
            &NewFeed { url: parse_url(&feed.url)?.into(), title: feed.title, site_url: feed.site_url, category_id, kind: feed.kind, scrape: feed.scrape },
        )?
    };
    let _ = st.engine.refresh_feed(id).await;
    changed(&app, 0);
    Ok(id)
}

#[tauri::command(async)]
pub fn feed_edit(app: AppHandle, st: S, id: Id, mut feed: FeedEdit, new_category: String) -> Result<()> {
    let db = st.engine.db();
    let mut c = db.write();
    // Tek işlem: adres hatalıysa yeni kategori de oluşmaz.
    let tx = c.transaction()?;
    if !new_category.trim().is_empty() {
        feed.category_id = Some(store::ensure_category(&tx, &new_category)?);
    }
    store::edit_feed(&tx, id, &feed)?;
    tx.commit()?;
    drop(c);
    changed(&app, 0);
    Ok(())
}

#[tauri::command(async)]
pub fn feed_move(app: AppHandle, st: S, id: Id, category_id: Option<Id>) -> Result<()> {
    store::move_feed(&st.engine.db().write(), id, category_id)?;
    changed(&app, 0);
    Ok(())
}

#[tauri::command(async)]
pub fn feed_delete(app: AppHandle, st: S, id: Id) -> Result<()> {
    store::delete_feed(&st.engine.db().write(), id)?;
    changed(&app, 0);
    Ok(())
}

#[tauri::command]
pub async fn feeds_refresh(app: AppHandle, ids: Option<Vec<Id>>) -> Result<suzgec_core::engine::Summary> {
    let ids = ids.unwrap_or_else(|| all_feed_ids(&app));
    state::refresh(&app, Some(ids)).await
}

// ------------------------------------------- kategori, etiket, sorgu, kural

#[tauri::command(async)]
pub fn category_save(app: AppHandle, st: S, id: Id, name: String) -> Result<Id> {
    let db = st.engine.db();
    let id = if id == 0 { store::add_category(&db.write(), &name)? } else { store::rename_category(&db.write(), id, &name).map(|()| id)? };
    changed(&app, 0);
    Ok(id)
}

#[tauri::command(async)]
pub fn category_delete(app: AppHandle, st: S, id: Id) -> Result<()> {
    store::delete_category(&st.engine.db().write(), id)?;
    changed(&app, 0);
    Ok(())
}

#[tauri::command(async)]
pub fn label_toggle(app: AppHandle, st: S, entry_id: Id, name: String, on: bool) -> Result<Id> {
    let db = st.engine.db();
    let c = db.write();
    let id = store::ensure_label(&c, &name)?;
    store::set_label(&c, entry_id, id, on)?;
    drop(c);
    changed(&app, 0);
    Ok(id)
}

#[tauri::command(async)]
pub fn label_rename(app: AppHandle, st: S, id: Id, name: String) -> Result<()> {
    store::rename_label(&st.engine.db().write(), id, &name)?;
    changed(&app, 0);
    Ok(())
}

#[tauri::command(async)]
pub fn label_delete(app: AppHandle, st: S, id: Id) -> Result<()> {
    store::delete_label(&st.engine.db().write(), id)?;
    changed(&app, 0);
    Ok(())
}

#[tauri::command(async)]
pub fn search_save(app: AppHandle, st: S, id: Id, name: String, query: String) -> Result<Id> {
    let id = store::save_query(&mut st.engine.db().write(), id, &name, &query)?;
    changed(&app, 0);
    Ok(id)
}

#[tauri::command(async)]
pub fn search_delete(app: AppHandle, st: S, id: Id) -> Result<()> {
    store::delete_query(&st.engine.db().write(), id)?;
    changed(&app, 0);
    Ok(())
}

#[tauri::command(async)]
pub fn rules(st: S) -> Result<Vec<Rule>> {
    store::rules(&st.engine.db().read())
}

#[tauri::command(async)]
pub fn rule_save(st: S, rule: Rule) -> Result<Id> {
    store::save_rule(&st.engine.db().write(), &rule)
}

#[tauri::command(async)]
pub fn rule_delete(st: S, id: Id) -> Result<()> {
    store::delete_rule(&st.engine.db().write(), id)
}

/// Kuralı eldeki bütün kayıtlara bir kez uygular.
#[tauri::command(async)]
pub fn rule_run(app: AppHandle, st: S, id: Id) -> Result<usize> {
    let db = st.engine.db();
    let mut c = db.write();
    let tx = c.transaction()?;
    let rule = store::rules(&tx)?.into_iter().find(|r| r.id == id).ok_or(Error::NotFound)?;
    let ids = store::matching(&tx, &rule.query, None)?;
    store::run_actions(&tx, &rule.actions, &ids)?;
    tx.commit()?;
    drop(c);
    changed(&app, 0);
    Ok(ids.len())
}

// ------------------------------------------------------------------ kazıma

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    title: String,
    count: usize,
    entries: Vec<ParsedEntry>,
}

#[tauri::command]
pub async fn scrape_preview(st: S<'_>, url: String, kind: FeedKind, config: ScrapeConfig) -> Result<Preview> {
    let got = st.engine.http.get(&url).await?;
    let f = tauri::async_runtime::spawn_blocking(move || scrape::run(kind, &config, &got.body, got.content_type.as_deref(), &got.url))
        .await
        .map_err(|e| Error::Scrape(e.to_string()))??;
    Ok(Preview { title: f.title, count: f.entries.len(), entries: f.entries.into_iter().take(8).collect() })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Picker {
    url: String,
    /// Sayfa JSON döndürdüyse seçici yerine ham örnek gösterilir.
    json: Option<String>,
}

#[tauri::command]
pub async fn picker_open(st: S<'_>, url: String) -> Result<Picker> {
    let got = st.engine.http.get(parse_url(&url)?.as_str()).await?;
    let text = feed::decode(&got.body, got.content_type.as_deref());
    if text.trim_start().starts_with(['{', '[']) {
        let v: serde_json::Value = serde_json::from_str(&text)?;
        let pretty = serde_json::to_string_pretty(&v)?;
        return Ok(Picker { url: String::new(), json: Some(pretty.chars().take(20_000).collect()) });
    }
    Ok(Picker { url: st.internal.picker_url(&text, &got.url), json: None })
}

// -------------------------------------------------- dosyalar ve paylaşım

fn stamp() -> String {
    // Dosya adı için yerel tarih yeterli.
    let days = suzgec_core::now() / 86400;
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Howard Hinnant'ın gün -> takvim dönüşümü.
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

fn ask_save(app: &AppHandle, name: &str, ext: &str) -> Option<PathBuf> {
    app.dialog().file().set_file_name(name).add_filter(ext.to_uppercase(), &[ext]).blocking_save_file()?.into_path().ok()
}

fn ask_open(app: &AppHandle, label: &str, ext: &[&str]) -> Option<PathBuf> {
    app.dialog().file().add_filter(label, ext).blocking_pick_file()?.into_path().ok()
}

fn read_limited(p: &PathBuf, max: u64) -> Result<Vec<u8>> {
    if std::fs::metadata(p)?.len() > max {
        return Err(Error::TooLarge);
    }
    Ok(std::fs::read(p)?)
}

/// Kullanıcı seçim penceresini kapatırsa `None`.
#[tauri::command(async)]
pub fn opml_import(app: AppHandle, st: S) -> Result<Option<opml::ImportReport>> {
    let Some(p) = ask_open(&app, "OPML", &["opml", "xml"]) else { return Ok(None) };
    let r = opml::import(&mut st.engine.db().write(), &read_limited(&p, 50 << 20)?)?;
    changed(&app, 0);
    let a = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = state::refresh(&a, None).await;
    });
    Ok(Some(r))
}

#[tauri::command(async)]
pub fn opml_export(app: AppHandle, st: S) -> Result<bool> {
    let Some(p) = ask_save(&app, &format!("suzgec-{}.opml", stamp()), "opml") else { return Ok(false) };
    std::fs::write(p, opml::export(&st.engine.db().read())?)?;
    Ok(true)
}

#[tauri::command(async)]
pub fn entries_export(app: AppHandle, st: S, format: String, name: String, filter: EntryFilter) -> Result<bool> {
    let ext = match format.as_str() {
        "rss" => "xml",
        "html" => "html",
        _ => return Err(Error::Invalid("format".into())),
    };
    let Some(p) = ask_save(&app, &format!("suzgec-{}.{ext}", stamp()), ext) else { return Ok(false) };
    let db = st.engine.db();
    let c = db.read();
    let out = if ext == "xml" { export::rss(&c, &name, &filter)? } else { export::html(&c, &name, &filter)? };
    std::fs::write(p, out)?;
    Ok(true)
}

#[tauri::command(async)]
pub fn backup_create(app: AppHandle, st: S) -> Result<bool> {
    let Some(p) = ask_save(&app, &format!("suzgec-{}.szg", stamp()), "szg") else { return Ok(false) };
    backup::create(&st.engine.db(), &p)?;
    Ok(true)
}

#[tauri::command]
pub async fn backup_restore(app: AppHandle, st: S<'_>) -> Result<bool> {
    let Some(p) = ask_open(&app, "Süzgeç", &["szg"]) else { return Ok(false) };
    backup::restore(&st.engine.db(), &p)?;
    if let Err(e) = state::apply_feed_server(&app).await {
        log::warn!("feed server: {e}");
    }
    tray::relabel(&app);
    changed(&app, 0);
    Ok(true)
}

fn open_url(app: &AppHandle, url: &str) -> Result<()> {
    let bad = || Error::InvalidUrl(url.to_owned());
    let u = url::Url::parse(url).map_err(|_| bad())?;
    // file:, javascript: ya da uygulama şemaları içerikten açılamaz.
    if !matches!(u.scheme(), "http" | "https" | "mailto" | "tel") {
        return Err(bad());
    }
    app.opener().open_url(u.as_str(), None::<&str>).map_err(|e| Error::Invalid(e.to_string()))
}

#[tauri::command(async)]
pub fn open_external(app: AppHandle, url: String) -> Result<()> {
    open_url(&app, &url)
}

pub fn share_link(template: &str, title: &str, link: &str) -> String {
    let enc = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>().replace('+', "%20");
    template.replace("{title}", &enc(title)).replace("{link}", &enc(link))
}

#[tauri::command(async)]
pub fn share(app: AppHandle, st: S, id: Id, target: usize) -> Result<()> {
    let e = store::entry(&st.engine.db().read(), id)?;
    let t = st.settings().share.into_iter().nth(target).ok_or(Error::NotFound)?;
    open_url(&app, &share_link(&t.url, &e.row.title, &e.row.link))
}

#[tauri::command(async)]
pub fn statistics(st: S) -> Result<stats::Stats> {
    stats::collect(&st.engine.db().read())
}

// ------------------------------------------------- profiller ve eklentiler

#[tauri::command(async)]
pub fn profile_save(st: S, id: String, name: String) -> Result<Vec<Profile>> {
    let mut p = lock(&st.profiles);
    if id.is_empty() {
        p.create(&name)?;
    } else {
        p.rename(&id, &name)?;
    }
    Ok(p.list.clone())
}

#[tauri::command(async)]
pub fn profile_delete(st: S, id: String) -> Result<Vec<Profile>> {
    let mut p = lock(&st.profiles);
    p.delete(&id)?;
    Ok(p.list.clone())
}

#[tauri::command]
pub async fn profile_switch(app: AppHandle, st: S<'_>, id: String) -> Result<()> {
    let db = Profiles::switch(&mut lock(&st.profiles), &id)?;
    st.engine.swap_db(db);
    if let Err(e) = state::apply_feed_server(&app).await {
        log::warn!("feed server: {e}");
    }
    tray::relabel(&app);
    changed(&app, 0);
    Ok(())
}

#[tauri::command(async)]
pub fn plugins(st: S) -> Result<Vec<plugin::PluginInfo>> {
    plugin::list(&st.engine.db().read())
}

#[tauri::command(async)]
pub fn plugin_install(app: AppHandle, st: S) -> Result<bool> {
    let Some(p) = ask_open(&app, "WebAssembly", &["wasm"]) else { return Ok(false) };
    let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("plugin").to_owned();
    plugin::install(&st.engine.db().write(), &name, &read_limited(&p, 8 << 20)?)?;
    st.engine.db().reload_plugins();
    Ok(true)
}

#[tauri::command(async)]
pub fn plugin_enable(st: S, id: String, on: bool) -> Result<()> {
    plugin::set_enabled(&st.engine.db().write(), &id, on)?;
    st.engine.db().reload_plugins();
    Ok(())
}

#[tauri::command(async)]
pub fn plugin_delete(st: S, id: String) -> Result<()> {
    plugin::remove(&st.engine.db().write(), &id)?;
    st.engine.db().reload_plugins();
    Ok(())
}

#[tauri::command]
pub async fn update_check(app: AppHandle, st: S<'_>) -> Result<Option<updates::Update>> {
    updates::check(&app, &st.engine.http).await
}

#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<()> {
    updates::install(&app).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_links_are_encoded() {
        assert_eq!(
            share_link("https://x.com/?t={title}&u={link}", "A & B #1 {link}", "https://a.com/?q=ş&b=1"),
            "https://x.com/?t=A%20%26%20B%20%231%20%7Blink%7D&u=https%3A%2F%2Fa.com%2F%3Fq%3D%C5%9F%26b%3D1"
        );
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_817), (2026, 12, 30));
        assert_eq!(civil(19_782), (2024, 2, 29));
    }
}
