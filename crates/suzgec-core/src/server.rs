//! Yalnızca bu bilgisayardan erişilen küçük HTTP sunucusu. Üç işi vardır:
//!
//! 1. YouTube oynatıcısı: gömülü oynatıcı geçerli bir `Referer` ister; `tauri://` kökeni bunu gönderemez.
//! 2. Görsel seçici: yabancı sayfa, uygulamanın kökeninden ayrı ve betikleri kapalı gösterilir.
//! 3. İsteğe bağlı olarak kayıtlı sorguları feed olarak sunmak.

use crate::{
    error::{Error, Result},
    export,
    model::EntryFilter,
    query, random_token, store, youtube, Engine,
};
use axum::{
    body::Body,
    extract::{Path, Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use regex::Regex;
use std::{
    collections::VecDeque,
    future::IntoFuture,
    net::{Ipv4Addr, Ipv6Addr},
    sync::{Arc, LazyLock, Mutex},
};
use tokio::{net::TcpListener, sync::oneshot};

const PICKER_JS: &str = include_str!("../assets/picker.js");

pub struct Internal {
    pub token: String,
    pub port: u16,
    pages: Pages,
}

type Pages = Arc<Mutex<VecDeque<(String, String)>>>;

#[derive(Clone)]
struct InternalState {
    token: String,
    pages: Pages,
}

impl Internal {
    /// Rastgele kapıda, rastgele anahtarla başlar.
    pub async fn start() -> Result<Self> {
        let v4 = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = v4.local_addr()?.port();
        let token = random_token(32);
        let pages = Pages::default();
        let app = Router::new()
            .route("/{token}/player/{video}", get(player))
            .route("/{token}/picker/{page}", get(picker))
            .with_state(InternalState { token: token.clone(), pages: pages.clone() })
            .layer(middleware::from_fn(local_only));
        // "localhost" bazı sistemlerde önce ::1'e çözülür.
        if let Ok(v6) = TcpListener::bind((Ipv6Addr::LOCALHOST, port)).await {
            tokio::spawn(axum::serve(v6, app.clone()).into_future());
        }
        tokio::spawn(axum::serve(v4, app).into_future());
        Ok(Internal { token, port, pages })
    }

    pub fn player_url(&self, video: &str) -> Result<String> {
        if !youtube::valid_video_id(video) {
            return Err(Error::Invalid("video".into()));
        }
        Ok(format!("http://localhost:{}/{}/player/{video}", self.port, self.token))
    }

    pub fn picker_url(&self, html: &str, base: &str) -> String {
        let id = random_token(16);
        let mut p = self.pages.lock().unwrap_or_else(|e| e.into_inner());
        p.push_back((id.clone(), picker_page(html, base)));
        while p.len() > 4 {
            p.pop_front();
        }
        format!("http://localhost:{}/{}/picker/{id}", self.port, self.token)
    }
}

/// DNS yeniden bağlama saldırısında tarayıcı doğru IP'ye ama yanlış Host başlığıyla gelir.
async fn local_only(req: Request, next: Next) -> Response {
    let host = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or_default();
    let name = host.rsplit_once(':').map_or(host, |(h, _)| h);
    if !matches!(name, "localhost" | "127.0.0.1" | "[::1]") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

fn page(html: String, csp: &str, referrer: &'static str) -> Response {
    let mut r = Response::new(Body::from(html));
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static(referrer));
    if let Ok(v) = HeaderValue::from_str(csp) {
        h.insert(header::CONTENT_SECURITY_POLICY, v);
    }
    r
}

/// Süre farkından anahtar tahminini önleyen karşılaştırma.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |x, (a, b)| x | (a ^ b)) == 0
}

async fn player(State(s): State<InternalState>, Path((token, video)): Path<(String, String)>) -> Response {
    if !same(&token, &s.token) || !youtube::valid_video_id(&video) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let html = format!(
        "<!doctype html><meta charset=utf-8><style>html,body,iframe{{margin:0;width:100%;height:100%;border:0;background:#000;overflow:hidden}}</style>\
         <iframe src=\"https://www.youtube-nocookie.com/embed/{video}?rel=0&playsinline=1\" referrerpolicy=\"strict-origin-when-cross-origin\" \
         allow=\"autoplay; encrypted-media; picture-in-picture; fullscreen\" allowfullscreen></iframe>"
    );
    page(html, "default-src 'none'; style-src 'unsafe-inline'; frame-src https://www.youtube-nocookie.com", "strict-origin-when-cross-origin")
}

async fn picker(State(s): State<InternalState>, Path((token, id)): Path<(String, String)>) -> Response {
    if !same(&token, &s.token) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let found = s.pages.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(i, _)| *i == id).map(|(_, h)| h.clone());
    let Some(html) = found else { return StatusCode::NOT_FOUND.into_response() };
    let nonce = random_token(24);
    // Sayfanın kendi betikleri nonce taşımadığı için çalışmaz; form gönderemez, çerçeve açamaz.
    let csp = format!(
        "default-src 'none'; script-src 'nonce-{nonce}'; style-src * 'unsafe-inline'; img-src * data:; font-src * data:; media-src *; form-action 'none'; sandbox allow-scripts"
    );
    let html = format!("{html}\n<script nonce=\"{nonce}\">{PICKER_JS}</script>");
    page(html, &csp, "no-referrer")
}

fn picker_page(html: &str, base: &str) -> String {
    static DROP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?is)<script\b.*?</script\s*>|<meta\b[^>]*http-equiv[^>]*>|<base\b[^>]*>|<iframe\b.*?</iframe\s*>").unwrap());
    static HEAD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<head\b[^>]*>").unwrap());
    let html = DROP.replace_all(html, "");
    let tag = format!("<base href=\"{}\">", crate::sanitize::escape(base));
    match HEAD.find(&html) {
        Some(m) => format!("{}{tag}{}", &html[..m.end()], &html[m.end()..]),
        None => format!("{tag}{html}"),
    }
}

/// Kayıtlı sorguları yayınlayan, kullanıcı açarsa çalışan sunucu. Bırakıldığında kapanır.
pub struct FeedServer {
    _stop: oneshot::Sender<()>,
    pub port: u16,
}

#[derive(Clone)]
struct FeedState {
    engine: Arc<Engine>,
    key: String,
}

impl FeedServer {
    pub async fn start(engine: Arc<Engine>, port: u16, key: String) -> Result<Self> {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
        let port = l.local_addr()?.port();
        let app = Router::new().route("/feed/{key}/{file}", get(serve_feed)).with_state(FeedState { engine, key }).layer(middleware::from_fn(local_only));
        let (tx, rx) = oneshot::channel::<()>();
        tokio::spawn(
            axum::serve(l, app)
                .with_graceful_shutdown(async {
                    let _ = rx.await;
                })
                .into_future(),
        );
        Ok(FeedServer { _stop: tx, port })
    }
}

async fn serve_feed(State(s): State<FeedState>, Path((key, file)): Path<(String, String)>) -> Response {
    if !same(&key, &s.key) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Some((id, ext)) = file.rsplit_once('.').and_then(|(i, e)| Some((i.parse::<i64>().ok()?, e.to_owned()))) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let res = tokio::task::spawn_blocking(move || -> Result<(String, &'static str)> {
        let db = s.engine.db();
        let c = db.read();
        let q = store::saved_queries(&c)?.into_iter().find(|q| q.id == id).ok_or(Error::NotFound)?;
        query::compile(&q.query, &|n| store::lookup_saved(&c, n))?;
        let f = EntryFilter { query: q.query, ..Default::default() };
        match ext.as_str() {
            "xml" | "rss" => Ok((export::rss(&c, &q.name, &f)?, "application/rss+xml; charset=utf-8")),
            "html" => Ok((export::html(&c, &q.name, &f)?, "text/html; charset=utf-8")),
            _ => Err(Error::NotFound),
        }
    })
    .await;
    match res {
        Ok(Ok((body, ct))) => ([(header::CONTENT_TYPE, ct)], body).into_response(),
        Ok(Err(Error::NotFound)) => StatusCode::NOT_FOUND.into_response(),
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
