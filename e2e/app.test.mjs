// Derlenmiş uygulamanın kendisini uçtan uca dener. Çalıştırma: npm run test:e2e
import assert from "node:assert/strict";
import { after, before, describe, test } from "node:test";
import { launch } from "./lib/driver.mjs";
import { serve } from "./lib/feeds.mjs";

let f, d;
const ROW = "[role=option]";
const firstTitle = () => d.run(() => document.querySelector("[role=option] h3")?.innerText ?? "");
const add = (path, category = "") => d.invoke("feed_add", { feed: { url: f.base + path, title: "", siteUrl: "", categoryId: null, newCategory: category } });
const save = (patch) => d.runAsync(async (p) => {
  const i = window.__TAURI_INTERNALS__.invoke;
  const b = await i("boot");
  return i("settings_save", { settings: { ...b.settings, ...p } });
}, patch);
const nav = async (name) => {
  await d.run((n) => [...document.querySelectorAll("nav .main")].find((b) => b.innerText.includes(n))?.click(), name);
  // Eski liste ekrandayken basılan tuş yanlış satırı seçmesin.
  await d.until(`${name} listesi`, () => d.run((n) => document.querySelector("section h1")?.innerText.includes(n) && !document.querySelector("section [aria-busy=true]"), name));
};
const goAll = async () => {
  await d.run(() => document.querySelector("nav .main").click());
  await d.waitText("section h1", "Tüm haberler");
};

before(async () => {
  f = await serve();
  d = await launch();
  await save({ lang: "tr", theme: "emaye", closeToTray: false, checkUpdates: false });
  // WebKit yerel deposu çalıştırmalar arasında paylaşılıyor; önceki turun görünümü kalmasın.
  await d.run(() => (localStorage.clear(), location.reload()));
  await d.waitText("section h1", "Tüm haberler");
});
after(async () => {
  await d?.quit();
  f?.close();
});

describe("ilk kullanım", () => {
  test("boş ekran ilk adımı gösterir", async () => {
    await d.waitText(".empty", "İlk kaynağını ekle");
  });

  test("site adresinden kaynak bulup yeni kategoriye ekler", async () => {
    await d.clickText(".empty button", "Kaynak ekle");
    await d.type("dialog input", `${f.base}/kiyi`);
    await d.clickText("dialog button", "Bul");
    await d.waitText("dialog fieldset", "Kıyı Postası");
    await d.run(() => {
      const s = document.querySelector("dialog select");
      s.value = "-1";
      s.dispatchEvent(new Event("change", { bubbles: true }));
    });
    await d.until("yeni kategori alanı", () => d.count("dialog input:not([type=checkbox])").then((n) => n === 2));
    await d.run(() => {
      const i = [...document.querySelectorAll("dialog input:not([type=checkbox])")].at(-1);
      i.value = "Haber";
      i.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await d.clickText("dialog footer button", "Ekle");
    await d.until("pencere kapanır", async () => !(await d.exists("dialog")));
    await d.waitText("nav", "Haber");
    await d.waitText("section", "Sabah vapuru");
    assert.equal(await d.count(ROW), 5);
  });

  test("bulunamayan ve bozuk adreslerde yol gösterir", async () => {
    await d.key("a");
    await d.type("dialog input", "merhaba");
    await d.clickText("dialog button", "Bul");
    await d.waitText("dialog .error", "Geçerli bir adres yaz");
    await d.type("dialog input", `${f.base}/duyurular`);
    await d.clickText("dialog button", "Bul");
    await d.waitText("dialog .nothing", "feed bulunamadı");
    await d.clickText("dialog button", "Vazgeç");
  });

  test("diğer kaynaklar", async () => {
    for (const [k, c] of [["uzay", "Bilim"], ["satir", "Yazılım"], ["mutfak", "Mutfak"], ["vapur", "Dinle"], ["atolye", "Dinle"]]) await add(`/${k}/feed.xml`, c);
    await d.waitText("nav", "Ahşap Atölyesi");
    await assert.rejects(add("/uzay/feed.xml"), /duplicate/);
  });
});

describe("okuma", () => {
  test("klavyeyle gezer, okundu sayar", async () => {
    await goAll();
    await d.until("liste dolar", () => d.count(ROW).then((n) => n > 8));
    const count = () => d.run(() => Number(document.querySelector("nav .count").innerText));
    const before = await d.until("sayaç", count);
    await d.key("j");
    await d.waitText("article", "İskele yönetimi");
    await d.key("j");
    await d.waitText("article", "Üç gecelik gözlemde");
    await d.until("sayaç iner", async () => (await count()) === before - 2);
    await d.key("k");
    await d.waitText("article", "İskele yönetimi");
    await d.key("m");
    await d.until("okunmadı olur", async () => (await count()) === before - 1);
  });

  test("favori, etiket", async () => {
    await d.key("s");
    await d.until("yıldız", () => d.exists(".bar [aria-pressed=true][aria-label='Favorilerden çıkar']"));
    await d.key("l");
    await d.type(".labels input", "sonra oku");
    await d.key("\uE007");
    await d.waitText(".labels", "sonra oku");
    await d.waitText("nav", "Etiketler");
    await d.key("\uE00C");
    await nav("Favoriler");
    await d.waitText("section h1", "Favoriler");
    await d.until("tek favori", () => d.count(ROW).then((n) => n === 1));
  });

  test("tam metin getirir", async () => {
    await d.key("j");
    await d.waitText("article", "İskele yönetimi");
    await d.key("f");
    await d.waitText("article", "TAMMETIN");
    await d.key("f");
    await d.until("kaynak metnine döner", async () => !(await d.text("article")).includes("TAMMETIN"));
  });

  test("hepsini okundu yapar ve geri alır", async () => {
    await nav("Mutfak");
    await d.waitText("section h1", "Mutfak");
    await d.until("2 okunmamış", () => d.count(`${ROW} .drop`).then((n) => n === 2));
    await d.key("\uE008", "A");
    await d.waitText(".toasts", "2 haber okundu yapıldı");
    assert.equal(await d.count(`${ROW} .drop`), 0);
    await d.clickText(".toasts button", "Geri al");
    await d.until("geri geldi", () => d.count(`${ROW} .drop`).then((n) => n === 2));
  });
});

describe("arama ve kurallar", () => {
  const search = async (q) => {
    await d.run((v) => {
      const i = document.querySelector("[role=searchbox]");
      i.value = v;
      i.dispatchEvent(new Event("input", { bubbles: true }));
    }, q);
  };

  test("Türkçe büyük/küçük harf ve işleçler", async () => {
    await goAll();
    await d.key("u");
    await search("IŞIK");
    await d.until("ışık bulunur", async () => (await d.count(ROW)) === 2 && (await d.text("section")).includes("Işık kirliliği"));
    await search("intitle:rust");
    await d.until("tek sonuç", async () => (await d.count(ROW)) === 1 && (await firstTitle()).includes("Rust'ta"));
    await search("#yazılım -intitle:rust");
    await d.until("etiketle", async () => (await d.count(ROW)) === 2);
  });

  test("hatalı aramayı açıklar, listeyi bozmaz", async () => {
    await search("(rust");
    await d.waitText("#query-error", "parantez kapanmamış");
    assert.equal(await d.count(ROW), 2);
    await search("");
    await d.until("hata temizlenir", async () => (await d.text("#query-error")) === "");
  });

  test("aramayı kaydeder", async () => {
    await search("#yazılım");
    await d.until("3 sonuç", () => d.count(ROW).then((n) => n === 3));
    await d.click("[aria-label='Aramayı kaydet']");
    await d.type("dialog input", "Yazılım okumaları");
    await d.clickText("dialog button", "Kaydet");
    await d.waitText("section h1", "Yazılım okumaları");
    await d.waitText("nav", "Kayıtlı aramalar");
    await d.until("3 kayıt", () => d.count(ROW).then((n) => n === 3));
  });

  test("kayıtlı aramayı yerinde düzenler", async () => {
    await d.run(() => [...document.querySelectorAll("nav .item")].find((x) => x.innerText.includes("Yazılım okumaları")).dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true })));
    await d.clickText("[role=menuitem]", "Düzenle");
    await d.until("sorgu kutuda", () => d.run(() => document.querySelector("[role=searchbox]").value === "#yazılım"));
    await search("#yazılım -küçük");
    await d.until("2 sonuç", () => d.count(ROW).then((n) => n === 2));
    await d.click("[aria-label='Kaydet: Yazılım okumaları']");
    await d.waitText("section h1", "Yazılım okumaları");
    const q = (await d.invoke("sidebar")).queries;
    assert.deepEqual([q.length, q[0].query], [1, "#yazılım -küçük"]);
  });

  test("onay penceresi ayarlara geri döner", async () => {
    await d.key(",");
    await d.clickText("[role=tab]", "Profiller");
    await d.clickText("#panel button", "Yeni profil");
    await d.type("dialog input", "Geçici");
    await d.clickText("dialog button", "Kaydet");
    await d.waitText("#panel", "Geçici");
    await d.clickText("#panel button", "Sil");
    await d.waitText("dialog", "geri alınamaz");
    await d.clickText("dialog button", "Vazgeç");
    await d.waitText("#panel", "Geçici");
    await d.clickText("#panel button", "Sil");
    await d.clickText("dialog button", "Sil");
    await d.until("silindi", async () => (await d.exists("#panel")) && !(await d.text("#panel")).includes("Geçici"));
    await d.key("\uE00C");
    await d.until("kapandı", async () => !(await d.exists("dialog")));
  });

  test("kural yeni gelen haberi işler", async () => {
    await d.key(",");
    await d.clickText("[role=tab]", "Kurallar");
    await d.clickText("#panel button", "Yeni kural");
    await d.type("#panel input.code", "intitle:sponsorlu");
    await d.waitText("#panel", "Şu an 1 haberle eşleşiyor");
    await d.clickText("#panel label", "Okundu yap");
    await d.clickText("#panel button", "Kaydet");
    await d.waitText("#panel .rule", "intitle:sponsorlu");
    await d.key("\uE00C");
    await d.until("ayarlar kapanır", async () => !(await d.exists("dialog")));
    f.state.extra.kiyi = `<item><title>Sponsorlu: yeni gelen ilan</title><guid>yeni-1</guid></item><item><title>Son dakika: iskele açıldı</title><guid>yeni-2</guid></item>`;
    await goAll();
    await d.key("r");
    await d.waitText("section", "Son dakika: iskele açıldı", 15000);
    const read = await d.run(() => [...document.querySelectorAll("[role=option]")].filter((r) => /yeni gelen ilan|Son dakika/.test(r.innerText)).map((r) => [r.innerText.includes("ilan"), r.classList.contains("read")]));
    assert.deepEqual(read.sort(), [[false, false], [true, true]]);
  });
});

describe("podcast ve video", () => {
  test("bölümü çalar ve konumu saklar", async () => {
    await nav("Vapur Sohbetleri");
    await d.waitText("section", "Deniz feneri");
    await d.key("j");
    await d.waitText("article .episode", "Bölümü dinle");
    await d.key("p");
    await d.until("ses ilerler", () => d.run(() => { const a = document.querySelector("audio"); return a && !a.paused && a.currentTime > 0.5; }), 15000);
    await d.run(() => (document.querySelector("audio").currentTime = 17));
    await d.key("p");
    await d.until("duraklar", () => d.run(() => document.querySelector("audio").paused));
    await d.waitText("article .episode", "0:17 konumundan");
    await d.click("[aria-label='Oynatıcıyı kapat']");
  });

  test("video, geçerli kökenli yerel sayfada açılır", async () => {
    await nav("Ahşap Atölyesi");
    await d.waitText("section", "Çivisiz");
    await d.key("j");
    await d.click("article .video button");
    const src = await d.until("oynatıcı", () => d.run(() => document.querySelector(".video iframe")?.src));
    assert.match(src, /^http:\/\/localhost:\d+\/\w{32}\/player\/Szgc_Atolye$/);
    assert.match(await (await fetch(src)).text(), /youtube-nocookie\.com\/embed\/Szgc_Atolye/);
  });
});

describe("kazıma", () => {
  test("sayfada başlığa tıklayarak feed oluşturur", async () => {
    await d.key("a");
    await d.type("dialog input", `${f.base}/duyurular`);
    await d.clickText("dialog button", "Bul");
    await d.clickText("dialog button", "Sayfadan feed oluştur");
    await d.until("çerçeve", () => d.exists("dialog iframe"));
    await d.sleep(600);
    await d.frame("dialog iframe");
    assert.notEqual(await d.run(() => document.title), "BETIK CALISTI", "sayfanın betiği çalışmamalı");
    await d.click(".duyuru h2 a");
    assert.equal(await d.count(".szg-item"), 5);
    await d.shot("kazima");
    await d.frame(null);
    await d.waitText("dialog", "5 haber bulundu");
    await d.waitText("dialog li", "Kütüphane pazar");
    const rules = await d.run(() => [...document.querySelectorAll("dialog details input")].map((i) => i.value));
    assert.match(rules[0], /duyuru/);
    assert.match(rules[2], /@href$/);
    assert.match(rules[5], /tarih/);
    await d.clickText("dialog footer button", "Ekle");
    await d.waitText("section h1", "Mahalle Duyuruları");
    await d.until("5 kayıt", () => d.count(ROW).then((n) => n === 5));
  });

  test("JSON kaynağı", async () => {
    const p = await d.invoke("scrape_preview", { url: `${f.base}/api.json`, kind: "json", config: { item: "data.items", title: "ad", link: "yol", content: "", author: "", date: "", image: "" } });
    assert.equal(p.count, 2);
    assert.equal(p.entries[0].link, `${f.base}/k/1`);
  });
});

describe("güvenlik", () => {
  test("kötü niyetli kaynak betik çalıştıramaz", async () => {
    await add("/kotu.xml");
    await d.waitText("nav", "Kötü");
    await nav("Kötü");
    await d.waitText("section h1", "Kötü");
    await d.until("satır", () => d.count(ROW).then((n) => n === 1));
    await d.key("j");
    await d.waitText("article", "güvenli metin");
    await d.run(() => [...document.querySelectorAll("article a")].find((a) => a.textContent === "tıkla")?.click());
    await d.sleep(300);
    assert.equal(await d.run(() => window.__pwned ?? null), null);
    assert.equal(await d.count("article script, article iframe, article [onerror], article svg[onload]"), 0);
  });

  test("CSP satır içi betiği ve dış bağlantıyı engeller", async () => {
    await d.run(() => {
      const s = document.createElement("script");
      s.textContent = "window.__inline = 1";
      document.body.append(s);
    });
    assert.equal(await d.run(() => window.__inline ?? null), null);
    await assert.rejects(d.runAsync((u) => fetch(u).then((r) => r.status), `${f.base}/api.json`));
  });

  test("arayüz dosya sistemi ve tehlikeli adres açamaz", async () => {
    await assert.rejects(d.invoke("open_external", { url: "file:///etc/passwd" }), /invalidUrl/);
    await assert.rejects(d.invoke("open_external", { url: "javascript:alert(1)" }), /invalidUrl/);
    await assert.rejects(d.invoke("plugin:fs|read_text_file", { path: "/etc/passwd" }));
    await assert.rejects(d.invoke("plugin:opener|open_url", { url: "https://a.com" }));
  });
});

describe("görünüm ve ayarlar", () => {
  test("görseller kapatılınca ağdan istenmez, tıklanınca yüklenir", async () => {
    await d.key("\uE00C");
    await save({ loadImages: false });
    await d.run(() => location.reload());
    await d.waitText("section h1", "Tüm haberler");
    f.state.hits = {};
    await nav("Mutfak");
    await d.waitText("section", "Ekşi mayalı");
    await d.key("j");
    await d.until("ertelenmiş görsel", () => d.exists("article img[data-deferred]"));
    assert.equal(f.state.hits["/img/ekmek.svg"], undefined);
    await d.click("article img[data-deferred]");
    await d.until("yüklendi", () => f.state.hits["/img/ekmek.svg"] === 1);
    await save({ loadImages: true });
  });

  test("büyük liste sanal çizilir ve sonuna kadar iner", async () => {
    await add("/buyuk.xml");
    await d.waitText("nav", "Büyük Kaynak");
    await nav("Büyük Kaynak");
    await d.waitText("section", "Kayıt 0");
    assert.ok((await d.count(ROW)) < 40);
    await d.until("son kayıt", () => d.run(() => {
      const b = document.querySelector("[role=listbox]");
      b.scrollTop = b.scrollHeight;
      return b.innerText.includes("Kayıt 1499");
    }), 20000);
    assert.ok((await d.count(ROW)) < 40);
  });

  test("dil, tema, kendi CSS'i", async () => {
    await d.key(",");
    await d.run(() => { const s = document.querySelectorAll("#panel select")[0]; s.value = "de"; s.dispatchEvent(new Event("change", { bubbles: true })); });
    await d.waitText("dialog h2", "Einstellungen");
    await d.run(() => { const s = document.querySelectorAll("#panel select")[1]; s.value = "gece"; s.dispatchEvent(new Event("change", { bubbles: true })); });
    await d.until("koyu", () => d.run(() => getComputedStyle(document.body).backgroundColor === "rgb(16, 22, 42)"));
    await d.run(() => { const t = document.querySelector("#css"); t.value = ":root{--accent:rgb(1,2,3)}</style><script>window.__pwned=9</script>"; t.dispatchEvent(new Event("input", { bubbles: true })); t.dispatchEvent(new Event("change", { bubbles: true })); });
    await d.until("özel renk", () => d.run(() => getComputedStyle(document.documentElement).getPropertyValue("--accent").trim() === "rgb(1,2,3)"));
    assert.equal(await d.run(() => window.__pwned ?? null), null);
    await save({ lang: "tr", theme: "emaye", customCss: "" });
    await d.run(() => location.reload());
    await d.waitText("section h1", "Tüm haberler");
  });

  test("kısayol değişir, çakışma engellenir", async () => {
    await d.key(",");
    await d.clickText("[role=tab]", "Kısayollar");
    await d.click("[aria-labelledby=k-next]");
    await d.key("k");
    await d.waitText("#panel .error", "Önceki haber");
    await d.key("x");
    await d.until("x oldu", async () => (await d.text("[aria-labelledby=k-next]")) === "x");
    await d.key("\uE00C");
    await d.until("kapandı", async () => !(await d.exists("dialog")));
    await d.until("liste", () => d.count(ROW).then((n) => n > 0));
    await d.key("x");
    await d.until("seçildi", () => d.exists("[role=option][aria-selected=true]"));
    await save({ keys: {} });
  });

  test("istatistik ve kategori görünümü", async () => {
    await d.run(() => location.reload());
    await d.waitText("section h1", "Tüm haberler");
    await d.click("nav [aria-label='İstatistikler']");
    await d.waitText("dialog", "Haberlerin geldiği saatler");
    assert.equal(await d.count(".bars > div"), 30);
    assert.equal(await d.count(".heat tbody td"), 168);
    await d.key("\uE00C");
    await d.until("kapandı", async () => !(await d.exists("dialog")));
    await d.key("2");
    await d.waitText(".cols", "Bilim");
    await d.key("1");
  });

  test("yerel feed sunucusu yalnızca anahtarla", async () => {
    const s = await save({ feedServer: true, feedServerPort: 18787 });
    const q = (await d.invoke("sidebar")).queries[0];
    const ok = await fetch(`http://127.0.0.1:18787/feed/${s.feedServerKey}/${q.id}.xml`);
    assert.match(await ok.text(), /Rust'ta hata/);
    assert.equal((await fetch(`http://127.0.0.1:18787/feed/yanlis/${q.id}.xml`)).status, 404);
    await save({ feedServer: false });
    await d.sleep(300);
    await assert.rejects(fetch(`http://127.0.0.1:18787/feed/${s.feedServerKey}/${q.id}.xml`));
  });
});

describe("kalıcılık", () => {
  test("profil ayrı veri tutar", async () => {
    const list = await d.invoke("profile_save", { id: "", name: "İş" });
    const is = list.find((p) => p.name === "İş").id;
    await d.invoke("profile_switch", { id: is });
    assert.equal((await d.invoke("sidebar")).feeds.length, 0);
    await assert.rejects(d.invoke("profile_delete", { id: is }), /activeProfile/);
    await d.invoke("profile_switch", { id: "main" });
    await d.invoke("profile_delete", { id: is });
    assert.ok((await d.invoke("sidebar")).feeds.length >= 8);
  });

  test("dar okuma görünümünde geri dönünce liste yerini korur", async () => {
    await d.run(() => location.reload());
    await d.waitText("nav", "Büyük Kaynak");
    await nav("Büyük Kaynak");
    await d.waitText("section", "Kayıt 0");
    await d.key("3");
    await d.run(() => (document.querySelector("[role=listbox]").scrollTop = 4000));
    await d.waitText("section", "Kayıt 46");
    await d.run(() => [...document.querySelectorAll("[role=option]")].find((r) => r.innerText.includes("Kayıt 47")).click());
    await d.waitText("article", "Kayıt 47");
    await d.key("\uE00C");
    await d.waitText("section", "Kayıt 46");
    assert.equal(await d.run(() => document.querySelector("[role=listbox]").scrollTop), 4000);
    await d.key("1");
  });

  test("kaynak silme onay ister", async () => {
    await d.run(() => location.reload());
    await d.waitText("nav", "Büyük Kaynak");
    await d.run(() => document.querySelector("[aria-label='Diğer işlemler: Büyük Kaynak']").click());
    await d.clickText("[role=menuitem]", "Kaynağı sil");
    await d.waitText("dialog", "bütün haberleri silinsin mi");
    await d.clickText("dialog button", "Sil");
    await d.until("silindi", async () => !(await d.text("nav")).includes("Büyük Kaynak"));
  });

  test("kapanıp açılınca her şey yerinde", async () => {
    const before = await d.invoke("sidebar");
    const { dir } = d;
    await d.quit({ keep: true });
    d = await launch({ dataDir: dir });
    const now = await d.invoke("sidebar");
    assert.deepEqual([now.feeds.length, now.unread, now.starred, now.queries.length, now.labels.length], [before.feeds.length, before.unread, before.starred, before.queries.length, before.labels.length]);
    assert.equal((await d.invoke("rules")).length, 1);
  });
});
