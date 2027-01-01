# Eklenti yazma

Eklenti, tek bir WebAssembly modülüdür. Yalıtılmış çalışır: dosya, ağ, saat ve ortam erişimi yoktur; içe aktarım
(import) isteyen modül yüklenmez. Her çağrıda en çok 64 MB bellek ve sınırlı işlem süresi alır.

Hazır örnek `examples/plugin` klasöründedir:

```bash
rustup target add wasm32-unknown-unknown
cd examples/plugin && cargo build --release --target wasm32-unknown-unknown
```

Çıkan `.wasm` dosyasını **Ayarlar → Eklentiler → Eklenti yükle** ile ekle.

## Dışa aktarımlar

| İşlev | Görevi |
|---|---|
| `memory` | Doğrusal bellek |
| `alloc(len: i32) -> i32` | Girdi için yer ayırır |
| `on_entry(ptr: i32, len: i32) -> i64` | Haber geldiğinde; başlığı, içeriği ve durumunu değiştirebilir |
| `on_render(ptr: i32, len: i32) -> i64` | Haber açıldığında; yalnızca gösterilen içeriği değiştirir |

`on_entry` ve `on_render`dan en az biri gerekir. Dönüş değeri `(ptr << 32) | len`, "değişiklik yok" için `0`dır.

**Girdi (UTF-8 JSON):** `title`, `author`, `link`, `content` (temizlenmiş HTML), `categories` (dizi), `feedTitle`

**Çıktı (hepsi isteğe bağlı):** `title`, `content`, `markRead`, `star`, `labels` (dizi). `on_render` yalnızca `content` kullanır.

Dönen HTML, kaynaktan gelen içerik gibi temizlenir: betik, form ve çerçeveler atılır.
`on_entry` aynı habere her yenilemede yeniden uygulanır; aynı girdiye hep aynı çıktıyı ver.
