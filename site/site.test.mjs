import assert from "node:assert/strict";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { ASSETS } from "../scripts/names.mjs";
import { parse, sift } from "./assets/sieve.js";
import { build } from "./build.mjs";
import en from "./content/en.mjs";
import tr from "./content/tr.mjs";

const dist = fileURLToPath(new URL("./dist", import.meta.url));
const page = (p) => readFileSync(join(dist, p), "utf8");

const shape = (v) => (Array.isArray(v) ? v.map(shape) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, shape(x)])) : typeof v);

test("iki dil aynı içeriği taşır", () => assert.deepEqual(shape(en), shape(tr)));

test("canlı süzgeç sorguları", () => {
  const e = (title, source = "Kıyı Postası", ...tags) => ({ title, source, tags });
  const list = [e("IŞIK hızı", "Uzay", "bilim"), e("Rust haberi", "Satır", "yazılım"), e("Reklam: lastik"), e("Işıklar söndü")];
  const q = (s) => sift(s, list).map(Number).join("");
  assert.equal(q("ışık"), "1001");
  assert.equal(q('"ışık"'), "1000");
  assert.equal(q("-reklam"), "1101");
  assert.equal(q("#yazılım OR #BİLİM"), "1100");
  assert.equal(q("(rust OR ışık) -söndü"), "1100");
  assert.equal(q("author:kıyı -intitle:reklam"), "0001");
  assert.equal(q("intitle:satır"), "0000");
  // Yazarken geçilen yarım hâller ve çöp girdi hata vermez.
  for (const s of ["", "(", ")", "((", "-", "#", "OR", "a OR", '"', "intitle:", "-(", "a ) b", "-- -", "())(", "()"]) for (const x of list) assert.equal(typeof parse(s)(x), "boolean", s);
});

test("her hazır örnek bazı haberleri geçirir, bazılarını tutar", () => {
  for (const c of [tr, en]) {
    const list = c.sieve.entries.map(([title, source, tags]) => ({ title, source, tags }));
    assert.ok(c.sieve.examples.some(([q]) => q === c.sieve.start));
    for (const [q] of c.sieve.examples) {
      const n = sift(q, list).filter(Boolean).length;
      assert.ok(n > 0 && n < list.length, `${c.lang}: ${q} -> ${n}`);
    }
  }
});

test("sürüm yokken boş sürümler sayfasına bağlantı vermez", () => {
  build();
  for (const p of ["index.html", "en/index.html"]) assert.ok(!page(p).includes("/releases"), p);
  assert.match(page("index.html"), /İlk sürüm hazırlanıyor/);
});

test("sürüm varken bütün paketlere doğrudan bağlantı verir", () => {
  const f = join(mkdtempSync(join(tmpdir(), "szg-")), "r.json");
  writeFileSync(f, JSON.stringify({ tag_name: "v1.2.3", published_at: "2027-01-02T10:00:00Z", assets: Object.values(ASSETS).map((name) => ({ name, size: 12_582_912 })) }));
  build(f);
  for (const p of ["index.html", "en/index.html"]) {
    const h = page(p);
    for (const n of Object.values(ASSETS)) assert.ok(h.includes(`releases/latest/download/${n}"`), `${p}: ${n}`);
    assert.match(h, /12 MB/);
  }
  assert.match(page("index.html"), /Sürüm 1\.2\.3, 2 Ocak 2027/);
  assert.match(page("en/index.html"), /Version 1\.2\.3/);
});

test("yerel bağlantılar, görseller ve sayfa içi hedefler vardır", () => {
  build();
  for (const p of ["index.html", "en/index.html"]) {
    const h = page(p);
    const ids = new Set([...h.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]));
    for (const [, u] of h.matchAll(/(?:href|src)="([^"]+)"/g)) {
      if (/^(https?:|mailto:)/.test(u)) continue;
      if (u.startsWith("#")) assert.ok(ids.has(u.slice(1)), `${p}: ${u}`);
      else {
        const t = resolve(dist, dirname(p), u);
        assert.ok(existsSync(t.endsWith("dist") || u.endsWith("/") ? join(t, "index.html") : t), `${p}: ${u}`);
      }
    }
    for (const [, set] of h.matchAll(/srcset="([^"]+)"/g)) for (const s of set.split(", ")) assert.ok(existsSync(resolve(dist, dirname(p), s.split(" ")[0])), s);
    assert.ok(!/undefined|NaN|\[object/.test(h), p);
    assert.equal([...h.matchAll(/<h1/g)].length, 1);
  }
});

test("işletim sistemi algılama", async () => {
  // page.js tarayıcı ister; yalnızca saf işlev alınır.
  const src = readFileSync(new URL("./assets/page.js", import.meta.url), "utf8");
  const body = src.slice(src.indexOf("export function detect"), src.indexOf("const os = detect"));
  const { detect } = await import(`data:text/javascript,${encodeURIComponent(body)}`);
  const mac = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)";
  assert.equal(detect(mac, "MacIntel", 0), "mac");
  assert.equal(detect(mac, "MacIntel", 5), "mobile");
  assert.equal(detect("Mozilla/5.0 (Windows NT 10.0; Win64; x64)", "Win32"), "windows");
  assert.equal(detect("Mozilla/5.0 (X11; Ubuntu; Linux x86_64)", "Linux x86_64"), "linux");
  assert.equal(detect("Mozilla/5.0 (Linux; Android 15)", "Linux armv81", 5), "mobile");
  assert.equal(detect("bot", ""), null);
});
