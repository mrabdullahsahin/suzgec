<p align="center"><img src="brand/wordmark.svg" alt="Süzgeç" height="96"></p>

Süzgeç (/syzˈɟetʃ/), hesap istemeyen bir masaüstü RSS okuyucudur. Siteleri, podcast'leri ve YouTube
kanallarını tek listede toplar, yazdığın kurala göre süzer. Haberlerin yalnızca bilgisayarında durur.

**[İndir](https://mrabdullahsahin.github.io/suzgec/#indir)** · [Sorgu dili](docs/SORGU-DILI.md) · [Eklenti yazma](docs/EKLENTI.md) · [Yol haritası](ROADMAP.md) · [English](README.md)

## Neler yapar

- RSS, Atom ve JSON Feed okur; site adresinden feed'i kendisi bulur, OPML alır ve verir.
- FreshRSS'inkine benzer sorgu diliyle arar: `intitle:`, `author:`, `#etiket`, `pubdate:P1W`, `OR`, `-`, `/regex/`.
- Aramaları kaydeder, kurallarla yeni haberleri okundu sayar, etiketler ya da bildirir.
- RSS'i olmayan sayfadan, haber başlığına tıklayarak feed oluşturur (XPath); JSON kaynaklarını da okur.
- YouTube kanallarını API anahtarı olmadan takip eder, istersen Shorts'suz.
- Podcast çalar ve kaldığın yeri saklar.
- Yalıtılmış WebAssembly eklentileri çalıştırır.

## Kaynaktan derleme ve katkı

Kurulum, kod düzeni ve denetimler [CONTRIBUTING.md](CONTRIBUTING.md) dosyasında. Sürüm adımları [docs/YAYIN.md](docs/YAYIN.md) içinde.
Güvenlik açıklarını herkese açık kayıtlarda değil, [SECURITY.md](SECURITY.md)'de anlatılan yoldan bildir.

## Lisans

[PolyForm Shield 1.0.0](LICENSE.md). Özetle: Süzgeç'i iş dahil her yerde kullan, değiştir, paylaş; ama onu ya da ondan
türettiğin bir ürünü Süzgeç'e rakip olarak sunma. Bağlayıcı olan bu özet değil, lisans metnidir.

Rakip ürünleri kısıtladığı için OSI tanımına göre açık kaynak lisansı değildir; kaynak kodu herkese açıktır.

Ad ve logo için [TRADEMARKS.md](TRADEMARKS.md) geçerlidir. Kullanılan kitaplıkların lisansları
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) dosyasındadır.
