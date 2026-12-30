<p align="center"><img src="brand/wordmark.svg" alt="Süzgeç" height="96"></p>

Süzgeç (/syzˈɟetʃ/), hesap istemeyen bir masaüstü RSS okuyucudur. Siteleri, podcast'leri ve YouTube
kanallarını tek listede toplar, yazdığın kurala göre süzer. Haberlerin yalnızca bilgisayarında durur.

**[İndir](https://mrabdullahsahin.github.io/suzgec/#indir)** · [Sorgu dili](docs/SORGU-DILI.md) · [Eklenti yazma](docs/EKLENTI.md) · [Yol haritası](docs/YAPILACAKLAR.md) · [Sürüm yayınlama](docs/YAYIN.md)

> **English:** Süzgeç is a local-first desktop RSS reader for Mac, Windows and Linux. No account, no server.
> See the [English site](https://mrabdullahsahin.github.io/suzgec/en/). The app speaks Turkish, English and German.

## Neler yapar

- RSS, Atom ve JSON Feed okur; site adresinden feed'i kendisi bulur, OPML alır ve verir.
- FreshRSS'inkine benzer sorgu diliyle arar: `intitle:`, `author:`, `#etiket`, `pubdate:P1W`, `OR`, `-`, `/regex/`.
- Aramaları kaydeder, kurallarla yeni haberleri okundu sayar, etiketler ya da bildirir.
- RSS'i olmayan sayfadan, haber başlığına tıklayarak feed oluşturur (XPath); JSON kaynaklarını da okur.
- YouTube kanallarını API anahtarı olmadan takip eder, istersen Shorts'suz.
- Podcast çalar ve kaldığın yeri saklar.
- Yalıtılmış WebAssembly eklentileri çalıştırır.

## Geliştirme

Gerekenler: Node 22, rustup (Rust sürümünü `rust-toolchain.toml` belirler) ve [Tauri'nin sistem bağımlılıkları](https://v2.tauri.app/start/prerequisites/)
(Ubuntu için `scripts/linux-deps.sh`).

```bash
npm install
npm run dev            # uygulamayı geliştirme kipinde açar
npm run check          # Svelte ve TypeScript denetimi
npm test               # arayüz birim testleri
npm run test:scripts   # yayın betikleri ve tanıtım sayfası
cargo test             # çekirdek ve kabuk
node site/build.mjs    # tanıtım sayfasını site/dist içine üretir
```

Uçtan uca testler derlenmiş uygulamayı sürer; Linux'ta `cargo install tauri-driver` ve `webkit2gtk-driver` ister:

```bash
npm run build:ui && cargo build -p suzgec --features tauri/custom-protocol
scripts/headless.sh npm run test:e2e
```

| Klasör | İçerik |
|---|---|
| `crates/suzgec-core` | Veritabanı, yenileme, sorgu dili, kurallar, kazıma, eklentiler. Arayüzden bağımsız |
| `src-tauri` | Pencere, tepsi, bildirim, dosya pencereleri, güncelleme |
| `src` | Svelte arayüzü ve çeviriler |
| `site` | Tanıtım sayfası |
| `e2e` | Uçtan uca testler ve örnek kaynaklar |
| `brand` | Logo |

`dev` geliştirme, `main` üretim dalıdır. Sürüm ve tanıtım sayfası `main`den yayınlanır.
