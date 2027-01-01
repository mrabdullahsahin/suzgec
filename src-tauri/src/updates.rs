//! Güncelleme denetimi.
//!
//! İki katmanlıdır. Her derleme GitHub'daki son sürümü sorar ve indirme sayfasını açabilir.
//! Derleme sırasında imza anahtarı verildiyse (bkz. docs/YAYIN.md) uygulama kendini de günceller.

use serde::Serialize;
use suzgec_core::{net::Http, Error, Result};
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::UpdaterExt;

const LATEST: &str = "https://api.github.com/repos/mrabdullahsahin/suzgec/releases/latest";

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub version: String,
    pub url: String,
    pub notes: String,
    pub can_install: bool,
}

pub fn can_install(app: &AppHandle) -> bool {
    app.config().plugins.0.contains_key("updater")
}

fn newer(current: &str, body: &[u8]) -> Result<Option<(String, String, String)>> {
    let v: serde_json::Value = serde_json::from_slice(body)?;
    let s = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
    let parse = |t: &str| semver::Version::parse(t.trim_start_matches('v')).ok();
    match (parse(&s("tag_name")), parse(current)) {
        (Some(a), Some(b)) if a > b => {
            let url = s("html_url");
            // Yanıt ne derse desin yalnızca kendi depomuzun sayfası açılır.
            let url = if url.starts_with("https://github.com/mrabdullahsahin/suzgec/") { url } else { "https://github.com/mrabdullahsahin/suzgec/releases/latest".into() };
            Ok(Some((a.to_string(), url, s("body"))))
        }
        _ => Ok(None),
    }
}

pub async fn check(app: &AppHandle, http: &Http) -> Result<Option<Update>> {
    let res = match http.get(LATEST).await {
        // Henüz hiç sürüm yayınlanmamış.
        Err(Error::HttpStatus(404)) => return Ok(None),
        r => r?,
    };
    let current = app.package_info().version.to_string();
    Ok(newer(&current, &res.body)?.map(|(version, url, notes)| Update { version, url, notes, can_install: can_install(app) }))
}

pub async fn install(app: &AppHandle) -> Result<()> {
    if !can_install(app) {
        return Err(Error::Invalid("updaterDisabled".into()));
    }
    let net = |e: tauri_plugin_updater::Error| Error::Network(e.to_string());
    let up = app.updater().map_err(net)?.check().await.map_err(net)?.ok_or(Error::NotFound)?;
    up.download_and_install(|_, _| (), || ()).await.map_err(net)?;
    // Açık yazma işlemi kalmasın.
    drop(app.state::<crate::state::App>().engine.db().write());
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        let r = |t: &str, u: &str| newer("1.2.0", format!(r#"{{"tag_name":"{t}","html_url":"{u}","body":"n"}}"#).as_bytes()).unwrap();
        assert_eq!(r("v1.10.0", "https://github.com/mrabdullahsahin/suzgec/releases/tag/v1.10.0").unwrap().0, "1.10.0");
        assert!(r("v1.2.0", "").is_none() && r("v1.1.9", "").is_none() && r("abc", "").is_none());
        assert_eq!(r("v2.0.0", "https://evil.com").unwrap().1, "https://github.com/mrabdullahsahin/suzgec/releases/latest");
        assert!(newer("1.0.0", b"<html>").is_err());
    }
}
