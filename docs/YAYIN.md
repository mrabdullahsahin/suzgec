# Sürüm yayınlama

`main` dalına itilen her commit `release.yml`i çalıştırır. `Cargo.toml`daki sürüm GitHub'da yayınlanmamışsa testler
koşarken üç sistem için paketler derlenir ve açılış denetiminden geçer; hepsi geçerse sürüm yayınlanır. Yayınlanmışsa
hiçbir şey olmaz. Etiketi elle atmak gerekmez.

Bir iş macOS kuyruğuna takılır ya da geçici bir nedenle düşerse Actions sayfasında "Re-run failed jobs" yeter, biten
paketler yeniden derlenmez. Hata koddaysa düzeltmeyi `main`e it; sürüm numarasını değiştirmek gerekmez.

## İlk kurulum (bir kez)

1. Repo **herkese açık** olmalı. Gizli repoda sürüm dosyaları giriş yapmamış ziyaretçiye 404 döner, ücretsiz planda Pages de çalışmaz.
2. **Settings → Pages → Source:** "GitHub Actions" seç.
3. `main`e it.

## Yeni sürüm

```bash
node scripts/version.mjs set 1.1.0     # Cargo.toml ve package.json
# CHANGELOG.md'ye "## 1.1.0" başlığı ekle; içeriği sürüm notu olur
npm run notices                        # bağımlılıklar değiştiyse; cargo-about ister
cargo check && git commit -am "chore(release): 1.1.0"
git switch main && git merge --ff-only dev && git push
```

Sayfadaki indirme bağlantıları `releases/latest/download/Suzgec-….` biçimindedir ve sürümle değişmez. Yayından sonra
sayfa yeni sürüm numarası ve dosya boyutlarıyla kendiliğinden yenilenir.

## İmzalama (isteğe bağlı)

Hiçbiri tanımlı değilse paketler imzasız çıkar; kullanıcı ilk açılışta uyarı görür.

**macOS:** Apple Developer hesabı gerekir. Repo sırları: `APPLE_CERTIFICATE` (base64 .p12), `APPLE_CERTIFICATE_PASSWORD`,
`APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` (uygulamaya özel parola), `APPLE_TEAM_ID`.

**Uygulama içi güncelleme:** Anahtarı kendi bilgisayarında üret:

```bash
npx tauri signer generate -w ~/.tauri/suzgec.key
```

Gizli anahtarın içeriğini `TAURI_SIGNING_PRIVATE_KEY`, parolasını `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` sırrına; açık
anahtarı `UPDATER_PUBKEY` **değişkenine** (Variables) yaz. Gizli anahtarı kaybedersen kurulu uygulamalar bir daha
kendini güncelleyemez; yedekle. Anahtar tanımlı değilken uygulama yeni sürümü haber verir ve indirme sayfasını açar.

İmza eklediğinde `site/content/*.mjs` içindeki "onaylatılmadı / imzalı değil" notlarını da kaldır.
