//! examples/plugin'in derlenmiş hali gerçekten çalışıyor mu?
use suzgec_core::plugin::{Hook, Input, Plugin};

#[test]
fn example_plugin_runs() {
    let p = Plugin::load("ornek", include_bytes!("fixtures/ornek_eklenti.wasm")).unwrap();
    let input = |title| Input { title, author: "", link: "https://a.com", content: "<p>ğüş</p>", categories: &[], feed_title: "F" };
    let out = p.call(Hook::Entry, &input("SON DAKİKA: iskele açıldı")).unwrap().unwrap();
    assert_eq!(out.title.as_deref(), Some("iskele açıldı"));
    assert_eq!(out.labels, ["son dakika"]);
    assert!(p.call(Hook::Entry, &input("sıradan")).unwrap().is_none());
}
