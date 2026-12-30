/* Görsel seçici: tıklanan başlıktan, sayfada tekrar eden öğeyi ve alanlarını XPath olarak çıkarır.
   Korumalı çerçevede çalışır; üst pencereyle yalnızca postMessage üzerinden konuşur. */
(() => {
  "use strict";
  const css = document.createElement("style");
  css.textContent =
    ".szg-hover{outline:2px dashed #1d3fa8!important;outline-offset:2px!important;cursor:crosshair!important}" +
    ".szg-item{outline:2px solid #1d3fa8!important;outline-offset:3px!important}" +
    ".szg-field{background:#ffd9d1!important;color:#16203a!important;box-shadow:0 0 0 3px #e8472b!important}";
  document.documentElement.append(css);

  const OWN = /^szg-/;
  // Durum ve düzen sınıfları öğeden öğeye değişir; kalıba girerse eşleşme kaçar.
  const NOISE = /^(active|current|first|last|odd|even|selected|open|hover|is-|has-|js-|col-|row-|post-\d|item-\d|.*\d{3,})/i;
  const classes = (el) => [...el.classList].filter((c) => !OWN.test(c) && !NOISE.test(c) && /^[\w-]+$/.test(c));
  const tag = (el) => el.localName;
  const has = (c) => `contains(concat(' ', normalize-space(@class), ' '), ' ${c} ')`;

  const all = (xpath, root = document) => {
    try {
      const r = document.evaluate(xpath, root, null, XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null);
      return Array.from({ length: r.snapshotLength }, (_, i) => r.snapshotItem(i));
    } catch {
      return [];
    }
  };

  const parentPath = (el) => {
    if (!el || el === document.documentElement) return "/html";
    if (el === document.body) return "//body";
    if (el.id && /^[A-Za-z][\w-]*$/.test(el.id) && !/\d{3,}/.test(el.id)) return `//*[@id='${el.id}']`;
    for (const c of classes(el)) {
      const x = `//${tag(el)}[${has(c)}]`;
      if (all(x).length === 1) return x;
    }
    const same = [...el.parentElement.children].filter((s) => tag(s) === tag(el));
    return `${parentPath(el.parentElement)}/${tag(el)}${same.length > 1 ? `[${same.indexOf(el) + 1}]` : ""}`;
  };

  /* Bir öğenin "kardeşlerini" bulan aday ifadeler, en okunaklısından başlayarak. */
  const candidates = (el) => {
    const out = classes(el).map((c) => `//${tag(el)}[${has(c)}]`);
    if (el.parentElement) out.push(`${parentPath(el.parentElement)}/${tag(el)}`);
    return out;
  };

  const nested = (set) => set.some((a) => set.some((b) => a !== b && a.contains(b)));

  const findItem = (clicked) => {
    let best = null;
    let peak = 0;
    for (let el = clicked; el && el !== document.body && el !== document.documentElement; el = el.parentElement) {
      for (const x of candidates(el)) {
        const set = all(x);
        if (set.length < 3 || set.length > 400 || !set.includes(el) || nested(set)) continue;
        // Menü bağlantıları gibi içeriksiz tekrarlar öğe sayılmaz.
        const useful = set.filter((s) => s.textContent.trim().length > 8).length;
        if (useful < set.length / 2) continue;
        peak = Math.max(peak, set.length);
        // Yukarı çıktıkça sayı ani düşüyorsa öğeyi geçip kapsayıcıya vardık demektir.
        if (set.length * 2 >= peak) best = { el, xpath: x, count: set.length };
        break;
      }
    }
    return best;
  };

  const relative = (el, item) => {
    if (el === item) return ".";
    for (const c of classes(el)) {
      const x = `.//${tag(el)}[${has(c)}]`;
      if (all(x, item)[0] === el) return x;
    }
    if (all(`.//${tag(el)}`, item)[0] === el) return `.//${tag(el)}`;
    const parts = [];
    for (let n = el; n !== item; n = n.parentElement) {
      const same = [...n.parentElement.children].filter((s) => tag(s) === tag(n));
      parts.unshift(same.length > 1 ? `${tag(n)}[${same.indexOf(n) + 1}]` : tag(n));
    }
    return `./${parts.join("/")}`;
  };

  const attr = (path, name) => (path === "." ? `@${name}` : `${path}/@${name}`);

  const linkFor = (el, item) => {
    const up = el.closest("a[href]");
    const a = up && item.contains(up) ? up : el.querySelector("a[href]") || item.querySelector("a[href]");
    if (a) return attr(relative(a, item), "href");
    // Kartın tamamı bağlantının içinde olabilir.
    return up ? "ancestor::a/@href" : "";
  };

  const guess = (item, title) => {
    const out = { content: "", date: "", image: "", author: "" };
    const time = item.querySelector("time");
    if (time) out.date = time.hasAttribute("datetime") ? attr(relative(time, item), "datetime") : relative(time, item);
    const named = (re) => [...item.querySelectorAll("*")].find((e) => re.test(e.className?.toString() || "") && !e.contains(title) && !title.contains(e) && e.textContent.trim());
    if (!out.date) {
      const d = named(/(^|[\s_-])(date|tarih|time|published|zaman)([\s_-]|$)/i);
      if (d) out.date = relative(d, item);
    }
    const body = named(/(^|[\s_-])(summary|excerpt|desc|description|ozet|spot|teaser|lead)([\s_-]|$)/i) || [...item.querySelectorAll("p")].find((p) => !p.contains(title) && !title.contains(p) && p.textContent.trim().length > 20);
    if (body) out.content = relative(body, item);
    const author = named(/(^|[\s_-])(author|yazar|byline)([\s_-]|$)/i);
    if (author) out.author = relative(author, item);
    const img = item.querySelector("img");
    if (img) out.image = attr(relative(img, item), img.dataset.src ? "data-src" : "src");
    return out;
  };

  let mode = "title";
  let itemXPath = "";

  const clear = (c) => document.querySelectorAll(`.${c}`).forEach((e) => e.classList.remove(c));
  const paint = (cfg) => {
    clear("szg-item");
    clear("szg-field");
    if (!cfg.item) return;
    for (const it of all(cfg.item)) {
      if (it.nodeType !== 1) continue;
      it.classList.add("szg-item");
      const t = cfg.title && all(cfg.title, it)[0];
      if (t && t.nodeType === 1 && t !== it) t.classList.add("szg-field");
    }
  };

  const send = (msg) => parent.postMessage({ source: "suzgec-picker", ...msg }, "*");

  document.addEventListener("mouseover", (e) => {
    clear("szg-hover");
    if (e.target instanceof Element) e.target.classList.add("szg-hover");
  }, true);
  for (const t of ["mousedown", "mouseup", "pointerdown", "submit", "auxclick", "dblclick"]) {
    document.addEventListener(t, (e) => { e.preventDefault(); e.stopPropagation(); }, true);
  }
  document.addEventListener("click", (e) => {
    e.preventDefault();
    e.stopPropagation();
    const el = e.target;
    if (!(el instanceof Element)) return;
    clear("szg-hover");
    if (mode !== "title" && itemXPath) {
      const item = all(itemXPath).find((i) => i.contains(el));
      if (!item) return send({ type: "miss" });
      const path = relative(el, item);
      let value = path;
      if (mode === "link") value = linkFor(el, item);
      else if (mode === "image") value = attr(path, el.dataset.src ? "data-src" : "src");
      else if (mode === "date" && el.hasAttribute("datetime")) value = attr(path, "datetime");
      return send({ type: "field", field: mode, value });
    }
    const found = findItem(el);
    if (!found) return send({ type: "miss" });
    itemXPath = found.xpath;
    const cfg = { item: found.xpath, title: relative(el, found.el), link: linkFor(el, found.el), ...guess(found.el, el) };
    paint(cfg);
    send({ type: "picked", config: cfg, count: found.count });
  }, true);

  addEventListener("message", (e) => {
    if (e.source !== parent || !e.data || e.data.target !== "suzgec-picker") return;
    if (e.data.mode) mode = e.data.mode;
    if (e.data.config) {
      itemXPath = e.data.config.item || "";
      paint(e.data.config);
    }
  });
  send({ type: "ready" });
})();
