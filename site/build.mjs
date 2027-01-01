// Tanıtım sayfasını üretir: node site/build.mjs [release.json]
// release.json, GitHub'ın "releases/latest" yanıtıdır; yoksa sayfa "ilk sürüm hazırlanıyor" der.
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { ASSETS } from "../scripts/names.mjs";
import en from "./content/en.mjs";
import tr from "./content/tr.mjs";

const REPO = "https://github.com/mrabdullahsahin/suzgec";
const SITE = "https://abdullahsahin.org/suzgec/";
const here = new URL("./", import.meta.url);
const file = (p) => fileURLToPath(new URL(p, here));
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

const MARK = `<svg class="mark" viewBox="230 194 564 674" aria-hidden="true"><g class="bowl"><path d="M302 392V466A210 210 0 0 0 722 466V392" fill="none" stroke="#1d3fa8" stroke-width="116" stroke-linecap="round"/><g fill="#f7f9fc"><circle cx="684" cy="586.500" r="20"/><circle cx="609.700" cy="652" r="20"/><circle cx="512" cy="676" r="20"/><circle cx="414.300" cy="652" r="20"/><circle cx="340" cy="586.500" r="20"/></g></g><circle class="in" cx="412" cy="258" r="50" fill="#1d3fa8"/><circle class="in b" cx="612" cy="258" r="50" fill="#1d3fa8"/><circle class="out" cx="512" cy="812" r="42" fill="#e8472b"/></svg>`;

export function render(c, { release, mac }) {
  const up = c.path ? "../" : "";
  const a = `${up}assets/`;
  const names = new Set((release?.assets ?? []).map((x) => x.name));
  const ready = !!release?.tag_name && Object.values(ASSETS).every((n) => names.has(n));
  const dl = (n) => `${REPO}/releases/latest/download/${n}`;
  const size = (n) => {
    const b = release?.assets?.find((x) => x.name === n)?.size;
    return b ? ` (${(b / 1048576).toLocaleString(c.lang, { maximumFractionDigits: 0 })} MB)` : "";
  };
  const date = ready ? new Date(release.published_at).toLocaleDateString(c.lang, { day: "numeric", month: "long", year: "numeric" }) : "";
  const meta = ready ? c.meta(release.tag_name.replace(/^v/, ""), date) : c.soon;
  const main = { mac: ASSETS.dmg, windows: ASSETS.exe, linux: ASSETS.deb };
  const button = `<a class="btn" data-download ${!ready ? "" : Object.entries(main).map(([k, n]) => `data-${k}="${esc(JSON.stringify({ label: c.download[k], href: dl(n) }))}"`).join(" ")} href="#indir"><span>${c.download.any}</span></a>`;
  const shot = (n, alt, w = 1280, h = 820, lazy = true) =>
    `<img src="${a}shots/${n}-${c.lang}.webp" srcset="${a}shots/${n}-${c.lang}.webp ${w}w, ${a}shots/${n}-${c.lang}@2x.webp ${w * 2}w" sizes="(max-width: 620px) 200vw, min(1200px, 92vw)" width="${w}" height="${h}" alt="${esc(alt)}"${lazy ? ' loading="lazy"' : ' fetchpriority="high"'}>`;
  const s = c.sieve;
  const ld = { "@context": "https://schema.org", "@type": "SoftwareApplication", name: "Süzgeç", description: c.description, applicationCategory: "NewsApplication", operatingSystem: "macOS, Windows, Linux", url: SITE + c.path, inLanguage: ["tr", "en", "de"], offers: { "@type": "Offer", price: 0, priceCurrency: "USD" }, ...(ready && { softwareVersion: release.tag_name.replace(/^v/, ""), datePublished: release.published_at, downloadUrl: `${REPO}/releases/latest` }) };

  return `<!doctype html>
<html lang="${c.lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(c.title)}</title>
<meta name="description" content="${esc(c.description)}">
<meta name="theme-color" content="#f7f9fc">
<link rel="canonical" href="${SITE}${c.path}">
<link rel="alternate" hreflang="tr" href="${SITE}">
<link rel="alternate" hreflang="en" href="${SITE}en/">
<link rel="alternate" hreflang="x-default" href="${SITE}en/">
<link rel="icon" href="${a}icon.svg" type="image/svg+xml">
<link rel="apple-touch-icon" href="${a}apple-touch-icon.png">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Süzgeç">
<meta property="og:locale" content="${c.lang === "tr" ? "tr_TR" : "en_US"}">
<meta property="og:title" content="${esc(c.title)}">
<meta property="og:description" content="${esc(c.description)}">
<meta property="og:url" content="${SITE}${c.path}">
<meta property="og:image" content="${SITE}assets/og-${c.lang}.png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
<link rel="preload" href="${a}fonts/barlow-semi-condensed-latin-700-normal.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="${a}page.css">
<script type="application/ld+json">${JSON.stringify(ld).replace(/</g, "\\u003c")}</script>
<script type="module" src="${a}page.js"></script>
</head>
<body>
<a class="skip" href="#icerik">${c.skip}</a>
<header class="wrap top">
  <a class="logo" href="./" aria-label="Süzgeç"><img src="${a}wordmark.svg" alt="" width="150" height="46"></a>
  <nav aria-label="${c.lang === "tr" ? "Bölümler" : "Sections"}">${c.nav.map(([h, t]) => `<a href="${h}">${t}</a>`).join("")}</nav>
  <a class="lang" href="${c.path ? "../" : ""}${c.other.path || (c.path ? "" : "./")}" hreflang="${c.other.lang}" lang="${c.other.lang}">${c.other.label}</a>
</header>
<main id="icerik">
<section class="wrap hero">
  <div>
    <h1>${c.h1}</h1>
    <p class="text">${c.lead}</p>
    <div class="actions">${button}<a href="#indir">${c.others}</a></div>
    <p class="meta">${meta}</p>
  </div>
  ${MARK}
</section>
<div class="stage"><div class="wrap"><div class="shot">${shot("okuyucu", c.shotReader, 1280, 820, false)}</div></div></div>

<section class="sieve" id="suz" aria-labelledby="h-suz">
  <div class="wrap cols" data-sieve>
    <div>
      <h2 id="h-suz">${s.h2}</h2>
      <p class="text">${s.text}</p>
      <label for="q">${s.label}</label>
      <input id="q" value="${esc(s.start)}" spellcheck="false" autocomplete="off" autocapitalize="off">
      <div class="chips">${s.examples.map(([q, t]) => `<button type="button" data-query="${esc(q)}" aria-pressed="${q === s.start}">${t}</button>`).join("")}</div>
      <p data-count data-text="${esc(s.count)}" role="status"></p>
    </div>
    <div class="tray">
      <ul data-above>${s.entries.map(([title, source, tags]) => `<li data-entry="${esc(JSON.stringify({ title, source, tags }))}"><b>${title}</b><span>${source}</span></li>`).join("")}</ul>
      <div class="mesh" aria-hidden="true"></div>
      <ul data-below data-empty="true"></ul>
      <p class="none">${s.empty}</p>
    </div>
  </div>
</section>

<section class="block picker" id="ozellikler" aria-labelledby="h-sec">
  <div class="wrap">
    <div class="lead"><h2 id="h-sec">${c.picker.h2}</h2><p class="text">${c.picker.text}</p></div>
    <div class="shot">${shot("secici", c.picker.alt)}</div>
  </div>
</section>

<section class="more block" aria-labelledby="h-more">
  <div class="wrap">
    <h2 id="h-more">${c.more.h2}</h2>
    <dl class="grid">${c.more.items.map(([t, d]) => `<div><dt>${t}</dt><dd>${d}</dd></div>`).join("")}</dl>
    <div class="shot">${shot("arama", c.more.searchAlt)}</div>
  </div>
</section>

<section class="name block" id="ad" aria-labelledby="h-ad">
  <div class="wrap">
    <h2 id="h-ad">${c.name.h2}</h2>
    <div class="cols">
      <div class="plate">
        <p class="word" lang="tr">${c.name.word}</p>
        <div class="say"><span class="ipa" lang="und-fonipa">${c.name.ipa}</span><button type="button" data-say hidden><svg width="18" height="18" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 8v4h3l4 3.500v-11L6 8zM13.500 7.500a3.500 3.500 0 0 1 0 5M15.800 5a7 7 0 0 1 0 10"/></svg>${c.name.play}</button></div>
        <p class="kind">${c.name.kind}</p>
        <ol>${c.name.senses.map((x) => `<li><span>${x}</span></li>`).join("")}</ol>
      </div>
      <div class="about">
        <h3>${c.name.soundTitle}</h3>
        <dl class="sounds">${c.name.sounds.map(([l, d]) => `<div><dt lang="tr">${l}</dt><dd>${d}</dd></div>`).join("")}</dl>
        <h3>${c.name.originTitle}</h3>
        <p>${c.name.origin}</p>
        <p style="margin-top:14px">${c.name.logo}</p>
      </div>
    </div>
  </div>
</section>

<section class="block privacy" aria-labelledby="h-giz">
  <div class="wrap lead">
    <h2 id="h-giz">${c.privacy.h2}</h2>
    <div>
      <p class="text">${c.privacy.text}</p>
      <dl class="paths">${c.privacy.paths.map(([n, p]) => `<div><dt>${n}</dt><dd>${esc(p).replace(/([/\\.])/g, "$1<wbr>")}</dd></div>`).join("")}</dl>
      <p class="note">${c.privacy.note}</p>
    </div>
  </div>
</section>

<section class="get block" id="indir" aria-labelledby="h-indir">
  <div class="wrap">
    <h2 id="h-indir">${c.get.h2}</h2>
    <div class="grid">${c.get.systems
      .map(
        (x) => `<div data-os="${x.os}"><h3>${x.name}</h3><p class="need">${x.need.replace("{mac}", mac)}</p>
        ${!ready ? `<p class="wait">${c.soon}</p>` : `<a class="btn" href="${dl(x.files[0][0])}">${x.files[0][1]}${size(x.files[0][0])}</a>`}${ready && x.files[1] ? `<a class="alt" href="${dl(x.files[1][0])}">${x.files[1][1]}${size(x.files[1][0])}</a>` : ""}
        <p class="first">${x.first}</p></div>`,
      )
      .join("")}</div>
    ${ready ? `<div class="foot"><a href="${REPO}/releases/latest/download/SHA256SUMS">${c.get.sums}</a><a href="${REPO}/releases">${c.get.old}</a></div>` : ""}
  </div>
</section>

<section class="block faq" id="sorular" aria-labelledby="h-sor">
  <div class="wrap cols">
    <h2 id="h-sor">${c.faq.h2}</h2>
    <div>${c.faq.items.map(([q, x]) => `<details><summary>${q}</summary><p>${x}</p></details>`).join("")}</div>
  </div>
</section>
</main>
<footer><div class="wrap">
  <img src="${a}wordmark.svg" alt="Süzgeç" width="124" height="38" loading="lazy">
  <a href="${REPO}">${c.footer.source}</a><a href="${REPO}/issues">${c.footer.issues}</a>
  <span class="end">${c.footer.sample} ${c.footer.fonts}. ${c.footer.by}.</span>
</div></footer>
</body>
</html>
`;
}

export function build(releasePath) {
  const release = releasePath && existsSync(releasePath) ? JSON.parse(readFileSync(releasePath, "utf8")) : null;
  const mac = JSON.parse(readFileSync(file("../src-tauri/tauri.conf.json"), "utf8")).bundle.macOS.minimumSystemVersion.replace(/\.0$/, "");
  rmSync(file("dist"), { recursive: true, force: true });
  mkdirSync(file("dist/en"), { recursive: true });
  cpSync(file("assets"), file("dist/assets"), { recursive: true });
  for (const c of [tr, en]) writeFileSync(file(`dist/${c.path}index.html`), render(c, { release, mac }));
  writeFileSync(file("dist/404.html"), `<!doctype html><html lang="tr"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Sayfa bulunamadı · Süzgeç</title><link rel="stylesheet" href="/suzgec/assets/page.css"><main class="wrap block"><h1>Bu sayfa süzgeçte kalmış.</h1><p class="text" style="margin:24px 0">Aradığın adres yok. / This page doesn't exist.</p><a class="btn" href="/suzgec/">Süzgeç</a></main></html>`);
  writeFileSync(file("dist/robots.txt"), `User-agent: *\nAllow: /\nSitemap: ${SITE}sitemap.xml\n`);
  writeFileSync(file("dist/sitemap.xml"), `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${["", "en/"].map((p) => `<url><loc>${SITE}${p}</loc><xhtml:link rel="alternate" hreflang="tr" href="${SITE}"/><xhtml:link rel="alternate" hreflang="en" href="${SITE}en/"/></url>`).join("\n")}\n</urlset>\n`);
  writeFileSync(file("dist/.nojekyll"), "");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) build(process.argv[2]);
