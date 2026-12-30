//! Örnek Süzgeç eklentisi: başlıktaki "SON DAKİKA:" önekini atar ve haberi etiketler.
//!
//! cargo build --release --target wasm32-unknown-unknown

use serde_json::{json, Value};

/// Uygulama, girdiyi yazacağı yeri buradan ister.
#[no_mangle]
pub extern "C" fn alloc(len: i32) -> i32 {
    let mut buf = Vec::<u8>::with_capacity(len as usize);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr as i32
}

fn reply(v: &Value) -> i64 {
    let bytes = v.to_string().into_bytes().leak();
    ((bytes.as_ptr() as i64) << 32) | bytes.len() as i64
}

/// Yeni bir haber geldiğinde çağrılır. 0 dönmek "değiştirme" demektir.
#[no_mangle]
pub extern "C" fn on_entry(ptr: i32, len: i32) -> i64 {
    let input = unsafe { std::slice::from_raw_parts(ptr as *const u8, len as usize) };
    let Ok(entry) = serde_json::from_slice::<Value>(input) else { return 0 };
    let title = entry["title"].as_str().unwrap_or_default();
    match title.strip_prefix("SON DAKİKA:") {
        Some(rest) => reply(&json!({ "title": rest.trim(), "labels": ["son dakika"] })),
        None => 0,
    }
}
