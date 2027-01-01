//! WASM eklentileri.
//!
//! Eklentiye hiçbir içe aktarım verilmez: dosya, ağ, saat ve rastgelelik yoktur. Tek yapabildiği
//! kendisine JSON olarak verilen kaydı okuyup değişiklik önermektir. Süre (yakıt) ve bellek sınırlıdır,
//! önerdiği HTML de feed içeriği gibi temizlenir.
//!
//! Beklenen dışa aktarımlar:
//! - `memory`
//! - `alloc(len: i32) -> i32`
//! - `on_entry(ptr: i32, len: i32) -> i64` (isteğe bağlı)
//! - `on_render(ptr: i32, len: i32) -> i64` (isteğe bağlı)
//!
//! Dönüş değeri `(ptr << 32) | len`; 0 "değişiklik yok" demektir.

use crate::error::{Error, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use wasmi::{Config, Engine, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};

const FUEL: u64 = 200_000_000;
const MEMORY: usize = 64 * 1024 * 1024;
const MAX_OUT: usize = 4 * 1024 * 1024;
const MAX_WASM: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hook {
    Entry,
    Render,
}

impl Hook {
    fn export(self) -> &'static str {
        match self {
            Hook::Entry => "on_entry",
            Hook::Render => "on_render",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Input<'a> {
    pub title: &'a str,
    pub author: &'a str,
    pub link: &'a str,
    pub content: &'a str,
    pub categories: &'a [String],
    pub feed_title: &'a str,
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Output {
    pub title: Option<String>,
    pub content: Option<String>,
    pub mark_read: bool,
    pub star: bool,
    pub labels: Vec<String>,
}

pub struct Plugin {
    pub id: String,
    engine: Engine,
    module: Module,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub size: i64,
}

fn err(e: impl std::fmt::Display) -> Error {
    Error::Plugin(e.to_string())
}

impl Plugin {
    pub fn load(id: &str, wasm: &[u8]) -> Result<Self> {
        if wasm.len() > MAX_WASM {
            return Err(Error::TooLarge);
        }
        let mut cfg = Config::default();
        cfg.consume_fuel(true);
        let engine = Engine::new(&cfg);
        let module = Module::new(&engine, wasm).map_err(err)?;
        if let Some(i) = module.imports().next() {
            return Err(Error::Plugin(format!("importsNotAllowed: {}.{}", i.module(), i.name())));
        }
        let names: Vec<String> = module.exports().map(|e| e.name().to_owned()).collect();
        let has = |n: &str| names.iter().any(|x| x == n);
        if !has("memory") || !has("alloc") || !(has("on_entry") || has("on_render")) {
            return Err(Error::Plugin("missingExports".into()));
        }
        Ok(Plugin { id: id.to_owned(), engine, module })
    }

    pub fn handles(&self, h: Hook) -> bool {
        self.module.exports().any(|e| e.name() == h.export())
    }

    /// Her çağrı yeni bir örnekte çalışır; eklenti kayıtlar arasında durum taşıyamaz.
    pub fn call(&self, hook: Hook, input: &Input) -> Result<Option<Output>> {
        if !self.handles(hook) {
            return Ok(None);
        }
        let limits = StoreLimitsBuilder::new().memory_size(MEMORY).instances(1).memories(1).tables(4).table_elements(100_000).build();
        let mut store: Store<StoreLimits> = Store::new(&self.engine, limits);
        store.limiter(|l| l);
        store.set_fuel(FUEL).map_err(err)?;
        let inst = Linker::new(&self.engine).instantiate_and_start(&mut store, &self.module).map_err(err)?;
        let mem = inst.get_memory(&store, "memory").ok_or_else(|| err("missingExports"))?;
        let alloc = inst.get_typed_func::<i32, i32>(&store, "alloc").map_err(err)?;
        let f = inst.get_typed_func::<(i32, i32), i64>(&store, hook.export()).map_err(err)?;

        let json = serde_json::to_vec(input)?;
        let len = i32::try_from(json.len()).map_err(err)?;
        let ptr = alloc.call(&mut store, len).map_err(err)?;
        mem.write(&mut store, ptr as u32 as usize, &json).map_err(err)?;
        let packed = f.call(&mut store, (ptr, len)).map_err(err)? as u64;
        if packed == 0 {
            return Ok(None);
        }
        let (p, n) = ((packed >> 32) as usize, (packed & 0xffff_ffff) as usize);
        if n > MAX_OUT {
            return Err(Error::TooLarge);
        }
        let mut buf = vec![0u8; n];
        mem.read(&store, p, &mut buf).map_err(err)?;
        Ok(Some(serde_json::from_slice(&buf)?))
    }
}

pub fn list(c: &Connection) -> Result<Vec<PluginInfo>> {
    let v = c
        .prepare("SELECT id, name, enabled, length(wasm) FROM plugins ORDER BY fold(name)")?
        .query_map([], |r| Ok(PluginInfo { id: r.get(0)?, name: r.get(1)?, enabled: r.get(2)?, size: r.get(3)? }))?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

/// Aynı adlı eklenti güncellenmiş sayılır.
pub fn install(c: &Connection, name: &str, wasm: &[u8]) -> Result<String> {
    let id: String = crate::text::fold(name).chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let id = id.trim_matches('-').to_owned();
    if id.is_empty() {
        return Err(Error::Invalid("emptyName".into()));
    }
    Plugin::load(&id, wasm)?;
    c.execute(
        "INSERT INTO plugins(id, name, wasm) VALUES (?1, ?2, ?3) ON CONFLICT(id) DO UPDATE SET name = excluded.name, wasm = excluded.wasm",
        params![id, name, wasm],
    )?;
    Ok(id)
}

pub fn set_enabled(c: &Connection, id: &str, on: bool) -> Result<()> {
    if c.execute("UPDATE plugins SET enabled = ?2 WHERE id = ?1", params![id, on])? == 0 {
        return Err(Error::NotFound);
    }
    Ok(())
}

pub fn remove(c: &Connection, id: &str) -> Result<()> {
    c.query_row("DELETE FROM plugins WHERE id = ?1 RETURNING 1", [id], |_| Ok(())).optional()?.ok_or(Error::NotFound)
}

pub fn load_enabled(c: &Connection) -> Result<Vec<Plugin>> {
    let rows: Vec<(String, Vec<u8>)> =
        c.prepare("SELECT id, wasm FROM plugins WHERE enabled = 1 ORDER BY id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(rows
        .into_iter()
        .filter_map(|(id, wasm)| Plugin::load(&id, &wasm).map_err(|e| log::warn!("plugin {id} not loaded: {e}")).ok())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> Input<'static> {
        Input { title: "Reklam: al", author: "", link: "", content: "", categories: &[], feed_title: "F" }
    }
    fn module(body: &str) -> Vec<u8> {
        wat::parse_str(format!("(module (memory (export \"memory\") 1) (func (export \"alloc\") (param i32) (result i32) i32.const 4096) {body})")).unwrap()
    }
    const REPLY: &str = r#"(data (i32.const 16) "{\"markRead\":true,\"labels\":[\"reklam\"]}") (func (export "on_entry") (param i32 i32) (result i64) i64.const 68719476773)"#;

    #[test]
    fn runs_a_plugin() {
        // (16 << 32) | 37
        let p = Plugin::load("t", &module(REPLY)).unwrap();
        let o = p.call(Hook::Entry, &input()).unwrap().unwrap();
        assert!(o.mark_read && o.labels == ["reklam"] && o.title.is_none());
        assert_eq!(p.call(Hook::Render, &input()).unwrap(), None);
    }

    #[test]
    fn hostile_plugins_are_contained() {
        let f = |b: &str| Plugin::load("t", &module(&format!("(func (export \"on_entry\") (param i32 i32) (result i64) {b})")));
        assert!(f("(loop br 0) i64.const 0").unwrap().call(Hook::Entry, &input()).is_err(), "infinite loop");
        assert!(f("i64.const -1").unwrap().call(Hook::Entry, &input()).is_err(), "out of bounds");
        assert!(f("unreachable").unwrap().call(Hook::Entry, &input()).is_err());
        assert!(f("i64.const 17179869185").unwrap().call(Hook::Entry, &input()).is_err(), "not json");
        assert!(f("(drop (memory.grow (i32.const 60000))) i64.const 0").unwrap().call(Hook::Entry, &input()).is_ok());
        let imp = wat::parse_str(r#"(module (import "env" "fetch" (func)) (memory (export "memory") 1))"#).unwrap();
        assert!(matches!(Plugin::load("t", &imp), Err(Error::Plugin(m)) if m.starts_with("importsNotAllowed")));
        assert!(Plugin::load("t", b"not wasm").is_err());
        assert!(Plugin::load("t", &wat::parse_str("(module)").unwrap()).is_err());
    }
}
