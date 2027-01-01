import { sift } from "./sieve.js";

const still = matchMedia("(prefers-reduced-motion: reduce)");
const EASE = "cubic-bezier(0.23, 1, 0.32, 1)";

/* ---------- canlı süzgeç ---------- */
const box = document.querySelector("[data-sieve]");
if (box) {
  const input = box.querySelector("input");
  const above = box.querySelector("[data-above]");
  const below = box.querySelector("[data-below]");
  const count = box.querySelector("[data-count]");
  const items = [...box.querySelectorAll("[data-entry]")];
  const entries = items.map((n) => JSON.parse(n.dataset.entry));
  let running = [];

  const apply = (animate) => {
    const query = input.value.trim();
    const pass = sift(query, entries).map((p) => p && query !== "");
    const from = new Map(items.map((n) => [n, n.getBoundingClientRect()]));
    running.forEach((a) => a.cancel());
    running = [];
    items.forEach((n, i) => (pass[i] ? below : above).append(n));
    const n = pass.filter(Boolean).length;
    count.textContent = count.dataset.text.replace("{n}", n).replace("{total}", items.length);
    below.dataset.empty = n === 0;
    if (!animate || still.matches) return;
    let order = 0;
    for (const el of items) {
      const a = from.get(el);
      const b = el.getBoundingClientRect();
      const [dx, dy] = [a.left - b.left, a.top - b.top];
      if (Math.abs(dx) + Math.abs(dy) < 1) continue;
      // Süzgeçten geçen haber delikten düşer: ortada daralır, altta açılır.
      const crossed = below.contains(el) !== a.top > box.querySelector(".mesh").getBoundingClientRect().top;
      const mid = crossed ? [{ transform: `translate(${dx / 2}px, ${dy / 2}px) scale(0.72)`, offset: 0.5 }] : [];
      running.push(el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, ...mid, { transform: "none" }], { duration: crossed ? 620 : 380, delay: crossed ? order++ * 45 : 0, easing: EASE, fill: "backwards" }));
    }
  };

  input.addEventListener("input", () => {
    box.querySelectorAll("[data-query]").forEach((b) => b.setAttribute("aria-pressed", String(b.dataset.query === input.value)));
    apply(true);
  });
  box.addEventListener("click", (e) => {
    const b = e.target.closest("[data-query]");
    if (!b) return;
    input.value = b.dataset.query;
    input.dispatchEvent(new Event("input"));
  });

  // İlk hâlde her şey üsttedir; bölüm görününce hazır sorgu bir kez süzer.
  const first = input.value;
  input.value = "";
  apply(false);
  input.value = first;
  new IntersectionObserver((es, o) => {
    if (!es.some((e) => e.isIntersecting)) return;
    o.disconnect();
    setTimeout(() => apply(true), 350);
  }, { threshold: 0.45 }).observe(box);
}

/* ---------- telaffuz ---------- */
const say = document.querySelector("[data-say]");
if (say && "speechSynthesis" in window) {
  const voice = () => speechSynthesis.getVoices().find((v) => v.lang.toLowerCase().startsWith("tr"));
  // Türkçe ses yoksa düğme gizli kalır; yanlış telaffuz duyurmaktansa hiç duyurma.
  const sync = () => (say.hidden = !voice());
  sync();
  speechSynthesis.addEventListener?.("voiceschanged", sync);
  say.addEventListener("click", () => {
    speechSynthesis.cancel();
    const u = new SpeechSynthesisUtterance("süzgeç");
    u.lang = "tr-TR";
    u.voice = voice();
    u.rate = 0.8;
    say.dataset.on = "";
    u.onend = u.onerror = () => delete say.dataset.on;
    speechSynthesis.speak(u);
  });
}

/* ---------- indirme ---------- */
export function detect(ua, platform = "", touch = 0) {
  const s = `${platform} ${ua}`;
  // iPad kendini Mac olarak tanıtır.
  if (/iPhone|iPad|iPod|Android/i.test(s) || (/Mac/i.test(platform) && touch > 1)) return "mobile";
  if (/Mac/i.test(s)) return "mac";
  if (/Win/i.test(s)) return "windows";
  if (/Linux|X11|CrOS/i.test(s)) return "linux";
  return null;
}
const os = detect(navigator.userAgent, navigator.userAgentData?.platform ?? navigator.platform, navigator.maxTouchPoints);
document.querySelectorAll("[data-download]").forEach((a) => {
  const { label, href } = a.dataset[os] ? JSON.parse(a.dataset[os]) : {};
  if (!label) return;
  a.href = href;
  a.querySelector("span").textContent = label;
});
document.querySelector(`[data-os="${os}"]`)?.setAttribute("data-yours", "");

document.querySelectorAll("[data-copy]").forEach((b) =>
  b.addEventListener("click", async () => {
    await navigator.clipboard.writeText(b.dataset.copy);
    const t = b.textContent;
    b.textContent = b.dataset.done;
    setTimeout(() => (b.textContent = t), 1600);
  }),
);
