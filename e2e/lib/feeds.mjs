// Testlerin ve ekran görüntülerinin kullandığı uydurma kaynaklar. Hiçbiri gerçek bir yayın değildir.
import { createServer } from "node:http";

const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const para = (...p) => p.map((x) => `<p>${x}</p>`).join("");

/** Düz renkli, basit çizimler: [zemin, şekiller] */
const ART = {
  vapur: ["#bcd4ea", '<path d="M0 150h320v60H0z" fill="#1d5c86"/><path d="M60 150h200l-26 34H88z" fill="#f4f1ea"/><path d="M92 118h136v32H92z" fill="#fff"/><path d="M150 84h22v34h-22z" fill="#c8372d"/><g fill="#1d5c86"><path d="M102 126h16v12h-16zM128 126h16v12h-16zM154 126h16v12h-16zM180 126h16v12h-16zM206 126h12v12h-12z"/></g>'],
  gezegen: ["#121a3a", '<circle cx="160" cy="105" r="54" fill="#d98a4b"/><path d="M110 88q50 18 100 0M107 112q53 20 106 0" stroke="#b96a32" stroke-width="7" fill="none"/><ellipse cx="160" cy="105" rx="98" ry="20" fill="none" stroke="#e9d9b8" stroke-width="6" transform="rotate(-18 160 105)"/><g fill="#fff"><circle cx="40" cy="40" r="2"/><circle cx="280" cy="50" r="2.4"/><circle cx="60" cy="170" r="2"/><circle cx="250" cy="180" r="1.6"/><circle cx="100" cy="28" r="1.4"/></g>'],
  ekmek: ["#e9ddc8", '<ellipse cx="160" cy="122" rx="104" ry="56" fill="#a9662f"/><ellipse cx="160" cy="114" rx="98" ry="50" fill="#c98544"/><g stroke="#f1dcb9" stroke-width="9" stroke-linecap="round"><path d="M104 96l30 38M142 84l32 48M184 84l26 40"/></g>'],
  kod: ["#20283f", '<g stroke-width="9" stroke-linecap="round"><path d="M44 52h70" stroke="#e8875b"/><path d="M126 52h90" stroke="#8fb4ff"/><path d="M64 82h110" stroke="#dfe6f7"/><path d="M64 112h60" stroke="#8fd0a6"/><path d="M138 112h104" stroke="#dfe6f7"/><path d="M44 142h48" stroke="#e8875b"/><path d="M44 172h20" stroke="#dfe6f7"/></g>'],
  ahsap: ["#d9e2d6", '<path d="M50 140l110-62 110 62-110 40z" fill="#b57a45"/><path d="M50 140v16l110 42v-18z" fill="#8f5c30"/><path d="M270 140v16l-110 42v-18z" fill="#754821"/><path d="M96 138q60-34 124 0M126 142q34-18 66 0" stroke="#8f5c30" stroke-width="4" fill="none"/>'],
  liman: ["#f0c9a4", '<circle cx="236" cy="78" r="30" fill="#e2582f"/><path d="M0 138h320v72H0z" fill="#34597a"/><path d="M40 138V74h12v64M52 80l64 24M40 80L20 96" stroke="#26384b" stroke-width="7" fill="none"/><path d="M140 146h110l-16 22h-80z" fill="#26384b"/>'],
  bulut: ["#cfe0f1", '<g fill="#fff"><circle cx="120" cy="112" r="38"/><circle cx="170" cy="94" r="48"/><circle cx="218" cy="118" r="34"/><path d="M92 112h150v40H100z"/></g><g stroke="#3c6ea5" stroke-width="7" stroke-linecap="round"><path d="M124 172l-8 20M164 172l-8 20M204 172l-8 20"/></g>'],
};
const svg = (k) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 210"><rect width="320" height="210" fill="${ART[k][0]}"/>${ART[k][1]}</svg>`;

const HOUR = 3600e3;
/** [başlık, saat önce, görsel, etiketler, gövde, ek] */
export const FEEDS = {
  kiyi: {
    title: "Kıyı Postası",
    color: "#c8372d",
    items: [
      ["Sabah vapuru yarından itibaren on dakika erken kalkacak", 0.4, "vapur", ["Ulaşım"], para("İskele yönetimi, okulların açılmasıyla artan yoğunluk nedeniyle ilk seferi 06.50'ye aldı. Dönüş seferlerinde değişiklik yok.", "Değişiklik, geçen ay yapılan yolcu sayımının ardından geldi. Sayıma göre ilk vapurdaki yolcuların üçte biri aktarma yaptığı otobüsü kaçırıyordu.", "Yeni saatler bahar tarifesine kadar geçerli olacak. İskeledeki tabelalar bu gece değiştirilecek, eski tarifeyi gösteren broşürler toplanacak.") + "<h2>Aktarmalar</h2>" + para("Sahil hattı otobüsleri vapurun yanaşmasından sonra en az dört dakika bekleyecek. Bisikletliler için alt güvertede ayrılan yer sayısı sekizden on ikiye çıkıyor.")],
      ["Balıkçı barınağının onarımı bahara kaldı", 5, "liman", ["Belediye"], para("Dalgakıranın iç yüzündeki çatlaklar için açılan ihale ikinci kez sonuçsuz kaldı.", "Barınaktaki tekneler kış boyunca kuzey iskelesini kullanacak.")],
      ["Hafta sonu için fırtına uyarısı", 9, "bulut", ["Hava durumu"], para("Cumartesi öğleden sonra rüzgârın saatte 70 kilometreye ulaşması bekleniyor.")],
      ["Sponsorlu: Kış lastiğinde ikinciye yarı fiyat", 11, null, ["Reklam"], para("Bu içerik bir tanıtımdır.")],
      ["Eski sinemanın perdesi yeniden açılıyor", 27, null, ["Kültür"], para("On bir yıldır kapalı duran salon, mahalle derneğinin çabasıyla ayda iki gösterim yapacak.")],
    ],
  },
  uzay: {
    title: "Derin Uzay Günlüğü",
    color: "#2d3f8f",
    items: [
      ["Halkalı gezegenin gölgesinde yeni bir uydu bulundu", 1.6, "gezegen", ["Astronomi", "Keşif"], para("Üç gecelik gözlemde, halkanın dış kenarında yaklaşık dört kilometre çapında bir cisim belirlendi.", "Cismin yörüngesi halkadaki boşluklardan birini açıklıyor olabilir. Ekip, bahar aylarında ikinci bir gözlem dönemi istedi.") + "<blockquote>Aradığımız şey bu değildi. Gürültü sandığımız ışık her gece aynı yerde duruyordu.</blockquote>" + para("Verilerin ham hali gözlemevinin arşivinde yayımlandı.")],
      ["Teleskop aynası nasıl temizlenir?", 14, null, ["Gözlemevi"], para("Kısa yanıt: mümkün olduğunca seyrek. Uzun yanıtta kuru buz var.")],
      ["Işık kirliliği haritası güncellendi", 31, null, ["Astronomi"], para("Haritaya 214 yeni ölçüm noktası eklendi.")],
    ],
  },
  satir: {
    title: "Satır Arası",
    color: "#e8875b",
    items: [
      ["Rust'ta hata türlerini sade tutmak", 2.8, "kod", ["Rust", "Yazılım"], para("Her modül için ayrı hata türü yazmak ilk hafta düzenli görünür, üçüncü ayda dönüşüm kodundan başka bir şey yazmazsınız.") + '<pre><code class="language-rust">#[derive(Debug, thiserror::Error)]\npub enum Error {\n    #[error("sunucu {0} döndürdü")]\n    Http(u16),\n    #[error(transparent)]\n    Io(#[from] std::io::Error),\n}</code></pre>' + para("Tek bir tür ve az sayıda varyant çoğu uygulamaya yeter. Çağıranın gerçekten ayırt ettiği durumları varyant yapın, gerisini mesaja bırakın.") + "<ul><li>Kullanıcının göreceği hata ile günlüğe düşen hata ayrı şeylerdir.</li><li>Dönüşümü sınırda yapın.</li></ul>"],
      ["SQLite ile tam metin arama: ön ekler ve bedeli", 20, null, ["SQLite", "Yazılım"], para("Ön ek dizini aramayı hızlandırır, dosyayı büyütür. İkisini de ölçtük.")],
      ["Küçük araçlar yazmanın faydası", 52, null, ["Yazılım"], para("Bir akşamda biten araç, bir yıl boyunca her gün beş dakika kazandırabilir.")],
    ],
  },
  mutfak: {
    title: "Mutfak Defteri",
    color: "#a9662f",
    items: [
      ["Ekşi mayalı ekmekte ikinci gün sabrı", 3.5, "ekmek", ["Ekmek", "Tarif"], para("Hamuru buzdolabında bir gece daha bekletmek kabuğu koyulaştırır, içini nemli tutar.", "Sabah çıkarır çıkarmaz pişirin; oda sıcaklığında beklemesi gerekmez.")],
      ["Kestane çorbası için üç not", 26, null, ["Tarif"], para("Kestaneyi kavurmadan haşlarsanız çorba tatlı olur, kavurursanız derinleşir.")],
    ],
  },
  vapur: {
    title: "Vapur Sohbetleri",
    color: "#1d5c86",
    podcast: true,
    items: [
      ["42. bölüm: Deniz feneri bekçisinin defteri", 7, "liman", ["Söyleşi"], para("Otuz dört yıl aynı fenerde çalışan Halil Usta, tuttuğu hava defterlerini anlatıyor."), { sec: 2538 }],
      ["41. bölüm: Şehirde kuş saymak", 100, null, ["Söyleşi"], para("Kış sayımına ilk kez katılanlar için küçük bir rehber."), { sec: 2210 }],
    ],
  },
  atolye: {
    title: "Ahşap Atölyesi",
    color: "#5d7a4e",
    youtube: true,
    items: [["Çivisiz geçme sehpa, baştan sona", 6, "ahsap", [], "Kayın ağacından, tek çivi kullanmadan bir sehpa.\nÖlçüler videonun sonunda.", { video: "Szgc_Atolye" }]],
  },
};

/** Tanıtım sayfasının İngilizce görüntüleri için aynı kaynakların İngilizcesi. */
export const FEEDS_EN = {
  kiyi: {
    ...FEEDS.kiyi,
    title: "Coast Post",
    items: [
      ["Morning ferry to leave ten minutes early from tomorrow", 0.4, "vapur", ["Transport"], para("With schools back and queues growing, the pier has moved its first sailing to 6:50. Return times stay the same.", "The change follows last month's passenger count, which found that a third of the first boat's riders were missing their connecting bus.")],
      ["Harbour repairs pushed back to spring", 5, "liman", ["Council"], para("The tender for the cracked breakwater closed without a winner for the second time.")],
      ["Storm warning for the weekend", 9, "bulut", ["Weather"], para("Winds are expected to reach 70 kilometres an hour on Saturday afternoon.")],
      ["Sponsored: second winter tyre at half price", 11, null, ["Ad"], para("This is promotional content.")],
      ["The old cinema is raising its curtain again", 27, null, ["Culture"], para("Closed for eleven years, the hall will show two films a month.")],
    ],
  },
  uzay: {
    ...FEEDS.uzay,
    title: "Deep Space Log",
    items: [
      ["New moon found in the shadow of a ringed planet", 1.6, "gezegen", ["Astronomy"], para("Three nights of observation picked out a body about four kilometres across at the ring's outer edge.")],
      ["How do you clean a telescope mirror?", 14, null, ["Observatory"], para("Short answer: as rarely as you can. The long answer involves dry ice.")],
      ["Light pollution map gets an update", 31, null, ["Astronomy"], para("The map now has 214 more measuring points.")],
    ],
  },
  satir: {
    ...FEEDS.satir,
    title: "Between Lines",
    items: [
      ["Keeping error types simple in Rust", 2.8, "kod", ["Rust", "Software"], para("A separate error type for every module looks tidy in the first week. By the third month, conversion code is all you write.") + '<pre><code class="language-rust">#[derive(Debug, thiserror::Error)]\npub enum Error {\n    #[error("server returned {0}")]\n    Http(u16),\n    #[error(transparent)]\n    Io(#[from] std::io::Error),\n}</code></pre>' + para("One type with a handful of variants is enough for most applications.")],
      ["Full-text search with SQLite: prefixes and their price", 20, null, ["SQLite", "Software"], para("A prefix index speeds up search and grows the file. We measured both.")],
      ["Why small tools are worth writing", 52, null, ["Software"], para("A tool finished in one evening can save five minutes a day for a year.")],
    ],
  },
  mutfak: {
    ...FEEDS.mutfak,
    title: "Kitchen Notes",
    items: [
      ["Sourdough rewards a second day of patience", 3.5, "ekmek", ["Bread", "Recipe"], para("Another night in the fridge darkens the crust and keeps the inside moist.")],
      ["Three notes on chestnut soup", 26, null, ["Recipe"], para("Boil the chestnuts and the soup turns sweet; roast them and it deepens.")],
    ],
  },
  vapur: { ...FEEDS.vapur, title: "Ferry Talks", items: [["Episode 42: The lighthouse keeper's notebook", 7, "liman", ["Interview"], para("Thirty-four years in one lighthouse, told through weather logs."), { sec: 2538 }]] },
  atolye: { ...FEEDS.atolye, title: "Wood Workshop", items: [["A side table with no nails, start to finish", 6, "ahsap", [], "Made from beech without a single nail.", { video: "Szgc_Atolye" }]] },
};

export function feedXml(base, key, now = Date.now(), set = FEEDS) {
  const f = set[key];
  const at = (h) => new Date(now - h * HOUR);
  if (f.youtube) {
    const items = f.items.map(([t, h, img, , body, x]) => `<entry><id>yt:video:${x.video}</id><title>${esc(t)}</title><link rel="alternate" href="https://www.youtube.com/watch?v=${x.video}"/><author><name>${esc(f.title)}</name></author><published>${at(h).toISOString()}</published><media:group><media:thumbnail url="${base}/img/${img}.svg" width="480" height="360"/><media:description>${esc(body)}</media:description></media:group></entry>`);
    return `<?xml version="1.0" encoding="UTF-8"?><feed xmlns:media="http://search.yahoo.com/mrss/" xmlns="http://www.w3.org/2005/Atom"><title>${esc(f.title)}</title><link rel="alternate" href="${base}/${key}"/>${items.join("")}</feed>`;
  }
  const items = f.items.map(([t, h, img, tags, body, x], i) => {
    const pic = img ? `<figure><img src="${base}/img/${img}.svg" alt="" width="640" height="420"></figure>` : "";
    const enc = x?.sec ? `<enclosure url="${base}/ses.wav" type="audio/wav" length="320044"/><itunes:title>${esc(t)}</itunes:title><itunes:duration>${x.sec}</itunes:duration>` : "";
    return `<item><title>${esc(t)}</title><link>${base}/${key}/${i}</link><guid isPermaLink="false">${key}-${i}</guid><pubDate>${at(h).toUTCString()}</pubDate>${tags.map((c) => `<category>${esc(c)}</category>`).join("")}<description><![CDATA[${pic}${body}]]></description>${enc}</item>`;
  });
  return `<?xml version="1.0" encoding="UTF-8"?><rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd"><channel><title>${esc(f.title)}</title><link>${base}/${key}</link>${items.join("")}</channel></rss>`;
}

/** 20 saniyelik sessiz ses. */
function wav(sec = 20, rate = 8000) {
  const n = sec * rate;
  const b = Buffer.alloc(44 + n * 2);
  b.write("RIFF", 0);
  b.writeUInt32LE(36 + n * 2, 4);
  b.write("WAVEfmt ", 8);
  b.writeUInt32LE(16, 16);
  b.writeUInt16LE(1, 20);
  b.writeUInt16LE(1, 22);
  b.writeUInt32LE(rate, 24);
  b.writeUInt32LE(rate * 2, 28);
  b.writeUInt16LE(2, 32);
  b.writeUInt16LE(16, 34);
  b.write("data", 36);
  b.writeUInt32LE(n * 2, 40);
  return b;
}

const LONG = "Bu paragraf, tam metin çıkarma işleminin makale gövdesini tanıyabilmesi için yeterince uzun tutuldu; içinde virgül, nokta ve sıradan cümleler var. ".repeat(4);

export async function serve(lang = "tr") {
  const set = lang === "en" ? FEEDS_EN : FEEDS;
  const state = { hits: {}, extra: {} };
  const server = createServer((req, res) => {
    const url = new URL(req.url, "http://x");
    const base = `http://localhost:${server.address().port}`;
    const p = url.pathname;
    state.hits[p] = (state.hits[p] ?? 0) + 1;
    const send = (type, body, h = {}) => {
      res.writeHead(200, { "content-type": type, ...h });
      res.end(body);
    };
    let m;
    if ((m = p.match(/^\/(\w+)\/feed\.xml$/)) && FEEDS[m[1]]) {
      let xml = feedXml(base, m[1], Date.now(), set);
      if (state.extra[m[1]]) xml = xml.replace("<item>", `${state.extra[m[1]]}<item>`);
      return send("application/rss+xml", xml);
    }
    if ((m = p.match(/^\/img\/(\w+)\.svg$/)) && ART[m[1]]) return send("image/svg+xml", svg(m[1]));
    if (p === "/ses.wav") {
      const b = wav();
      const r = /bytes=(\d+)-(\d*)/.exec(req.headers.range ?? "");
      if (r) {
        const s = Number(r[1]);
        const e = r[2] ? Number(r[2]) : b.length - 1;
        res.writeHead(206, { "content-type": "audio/wav", "accept-ranges": "bytes", "content-range": `bytes ${s}-${e}/${b.length}`, "content-length": e - s + 1 });
        return res.end(b.subarray(s, e + 1));
      }
      return send("audio/wav", b, { "accept-ranges": "bytes", "content-length": b.length });
    }
    // RSS sunmayan site: görsel seçici bununla denenir.
    if (p === "/duyurular") {
      const en = lang === "en";
      const li = en ? ["Library now open on Sundays", "Water outage schedule published", "Volunteer tree planting on Saturday", "Market moves two streets uphill", "Night buses get two new stops"] : ["Kütüphane pazar günleri de açık", "Su kesintisi programı yayımlandı", "Gönüllü ağaç dikimi cumartesi", "Pazar yeri iki sokak yukarı taşındı", "Gece otobüslerine iki yeni durak"];
      return send("text/html; charset=utf-8", `<!doctype html><html><head><title>${en ? "Town Notices" : "Mahalle Duyuruları"}</title><style>body{font:16px/1.5 Georgia,serif;margin:0;color:#222}nav{background:#26433a;padding:14px 28px}nav a{color:#fff;margin-right:22px;text-decoration:none}main{padding:18px 28px;max-width:640px}.duyuru{padding:14px 0;border-bottom:1px solid #ccc}.duyuru h2{margin:0;font-size:20px}.duyuru a{color:#26433a}.tarih{color:#666;font-size:14px}</style><script>document.title="BETIK CALISTI"</script></head><body><nav>${(en ? ["Home", "Contact", "About"] : ["Ana sayfa", "İletişim", "Hakkında"]).map((x) => `<a href="/x">${x}</a>`).join("")}</nav><main><h1>${en ? "Notices" : "Duyurular"}</h1>${li.map((t, i) => `<div class="duyuru"><h2><a href="/duyuru/${i}">${t}</a></h2><span class="tarih">${28 - i} ${en ? "December" : "Aralık"} 2026</span><p class="ozet">${en ? "Read the full notice for details." : "Ayrıntılar için duyurunun tamamını okuyabilirsiniz."}</p></div>`).join("")}</main></body></html>`);
    }
    if (p === "/kotu.xml") {
      const kotu = `<script>window.__pwned=1</script><img src=x onerror="window.__pwned=2"><a href="javascript:window.__pwned=3">tıkla</a><svg onload="window.__pwned=4"></svg><iframe srcdoc="<script>parent.__pwned=5</script>"></iframe><p id="guvenli">güvenli metin</p><a id="dis" href="https://ornek.invalid/x">dış</a>`;
      return send("application/rss+xml", `<rss version="2.0"><channel><title>Kötü &lt;img src=x onerror=window.__pwned=6&gt;</title><item><title>&lt;img src=x onerror="window.__pwned=7"&gt;Saldırı</title><guid>k</guid><description><![CDATA[${kotu}]]></description></item></channel></rss>`);
    }
    if (p === "/buyuk.xml") return send("application/rss+xml", `<rss version="2.0"><channel><title>Büyük Kaynak</title>${Array.from({ length: 1500 }, (_, i) => `<item><title>Kayıt ${i}</title><guid>b${i}</guid><pubDate>${new Date(Date.now() - i * 60e3).toUTCString()}</pubDate></item>`).join("")}</channel></rss>`);
    if (p === "/api.json") return send("application/json", JSON.stringify({ data: { items: [{ ad: "Birinci kayıt", yol: "/k/1" }, { ad: "İkinci kayıt", yol: "/k/2" }] } }));
    if ((m = p.match(/^\/(\w+)(?:\/(\d+))?$/)) && FEEDS[m[1]]) {
      const f = FEEDS[m[1]];
      const body = m[2] ? `<article><h1>${esc(f.items[m[2]]?.[0] ?? "")}</h1><p>TAMMETIN ${LONG}</p><p>${LONG}</p></article>` : `<h1>${esc(f.title)}</h1>`;
      return send("text/html; charset=utf-8", `<!doctype html><html><head><title>${esc(f.title)}</title><link rel="icon" href="/icon/${m[1]}.svg"><link rel="alternate" type="application/rss+xml" href="/${m[1]}/feed.xml"></head><body><nav><a href="/">Ana</a></nav>${body}</body></html>`);
    }
    if ((m = p.match(/^\/icon\/(\w+)\.svg$/)) && FEEDS[m[1]]) return send("image/svg+xml", `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="7" fill="${FEEDS[m[1]].color}"/><text x="16" y="23" text-anchor="middle" font-family="sans-serif" font-weight="700" font-size="20" fill="#fff">${FEEDS[m[1]].title[0]}</text></svg>`);
    res.writeHead(404).end("yok");
  });
  await new Promise((r) => server.listen(0, "localhost", r));
  return { base: `http://localhost:${server.address().port}`, state, close: () => server.close() };
}
