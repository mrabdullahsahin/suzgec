# Sorgu dili

Arama kutusu, kayıtlı aramalar ve kurallar aynı dili kullanır. FreshRSS'in söz dizimiyle uyumludur.

| Yazım | Anlamı |
|---|---|
| `rust` | Başlık, yazar ya da gövdede "rust" ile **başlayan** kelime |
| `"açık kaynak"` | Tam olarak bu kelimeler, bu sırayla |
| `intitle:` `intext:` `author:` `inurl:` | Yalnızca başlık, gövde, yazar, adres |
| `#bilim` `#"yapay zeka"` | Kaynağın etiketi ya da senin etiketin |
| `label:okunacak` `labels:"a,b"` | Yalnızca senin etiketlerin |
| `pubdate:2026-03` | Yayın tarihi mart 2026 |
| `date:P1W` | Son bir haftada bulunanlar |
| `pubdate:2026-01/2026-03` `date:/P1M` | Aralık; bir aydan eski |
| `userdate:P1D` | Son bir günde okuduğun, favorilediğin ya da etiketlediğin |
| `is:unread` `is:read` `is:starred` `is:video` `is:audio` | Durum ve tür |
| `f:12` `c:3` `e:99` `L:4` | Kaynak, kategori, haber, etiket numarası |
| `search:sabah` `S:2` | Kayıtlı aramayı içine alır |
| `a b` | İkisi de |
| `a OR b` | Biri ya da diğeri |
| `-a` `!a` `-(a b)` | Olumsuz |
| `intitle:/^duyuru/i` | Düzenli ifade; `i` harf ayırmaz, `m` satır satır |

- Büyük/küçük harf, aksan ve Türkçe ı/i farkı aramada önemsizdir: `IŞIK`, `ışık` ve `isik` aynı sonucu verir. Düzenli ifadelerde fark vardır.
- `OR` büyük harfle yazılır ve boşluktan (VE) daha gevşek bağlar: `a b OR c`, `(a b) OR c` demektir.
- Süreler ISO 8601 biçimindedir: `P1D` gün, `P2W` hafta, `P3M` ay, `P1Y` yıl, `PT6H` saat.
