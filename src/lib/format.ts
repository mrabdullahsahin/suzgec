/** Liste için kısa tarih: bugünse saat, bu yılsa gün, değilse yıl da görünür. */
export function shortDate(sec: number, lang: string, now = Date.now()): string {
  const d = new Date(sec * 1000);
  const n = new Date(now);
  const min = Math.floor((now - d.getTime()) / 60000);
  if (min >= 0 && min < 60) return new Intl.RelativeTimeFormat(lang, { numeric: "auto", style: "short" }).format(-min, "minute");
  if (d.toDateString() === n.toDateString()) return d.toLocaleTimeString(lang, { hour: "2-digit", minute: "2-digit" });
  if (d.getFullYear() === n.getFullYear()) return d.toLocaleDateString(lang, { day: "numeric", month: "short" });
  return d.toLocaleDateString(lang, { day: "numeric", month: "short", year: "numeric" });
}

export const longDate = (sec: number, lang: string) =>
  new Date(sec * 1000).toLocaleString(lang, { day: "numeric", month: "long", year: "numeric", hour: "2-digit", minute: "2-digit" });

export function clock(sec: number): string {
  if (!Number.isFinite(sec) || sec < 0) return "0:00";
  const s = Math.floor(sec);
  const [h, m, r] = [Math.floor(s / 3600), Math.floor((s % 3600) / 60), s % 60];
  const pad = (n: number) => String(n).padStart(2, "0");
  return h ? `${h}:${pad(m)}:${pad(r)}` : `${m}:${pad(r)}`;
}

export function bytes(n: number, lang: string): string {
  const u = ["B", "KB", "MB", "GB"];
  let i = 0;
  while (n >= 1024 && i < u.length - 1) {
    n /= 1024;
    i++;
  }
  return `${n.toLocaleString(lang, { maximumFractionDigits: i ? 1 : 0 })} ${u[i]}`;
}

/** Görselleri kapatır: adres kaybolmaz, tıklanınca yüklenir. */
export function deferImages(html: string, label: string): string {
  const safe = label.replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`);
  // Video ve ses de sunucuya "açıldı" demesin: oynatılana dek hiçbir şey istenmez.
  const media = html.replace(/<(video|audio)\b([^>]*)>/g, (_, tag: string, attrs: string) => `<${tag} preload="none"${attrs.replace(/\sposter="[^"]*"/, "")}>`);
  return media.replace(/<img src="([^"]*)"/g, `<img data-deferred="$1" tabindex="0" role="button" title="${safe}"`);
}
