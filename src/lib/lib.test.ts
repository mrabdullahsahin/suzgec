import { describe, expect, it } from "vitest";
import { bytes, clock, deferImages, shortDate } from "./format";
import de from "./i18n/de";
import en from "./i18n/en";
import { describeError, translate } from "./i18n";
import tr from "./i18n/tr";
import { conflict, DEFAULT_KEYS, eventKey, isTyping, keyMap, showKey } from "./keys";
import { reveal, slice } from "./virtual";

const ev = (key: string, m: Partial<Record<"shiftKey" | "ctrlKey" | "metaKey" | "altKey", boolean>> = {}) => ({
  key, shiftKey: false, ctrlKey: false, metaKey: false, altKey: false, ...m,
});

describe("çeviriler", () => {
  const vars = (s: string) => [...s.matchAll(/\{(\w+)[|}]/g)].map((m) => m[1]).sort();
  for (const [name, dict] of Object.entries({ en, de })) {
    it(`${name}: anahtarlar ve yer tutucular eksiksiz`, () => {
      expect(Object.keys(dict).sort()).toEqual(Object.keys(tr).sort());
      for (const k of Object.keys(tr) as (keyof typeof tr)[]) {
        expect(dict[k].trim(), k).not.toBe("");
        expect(vars(dict[k]), k).toEqual(vars(tr[k]));
      }
    });
  }
  it("hataları açıklar", () => {
    expect(describeError("tr", { code: "httpStatus", detail: "404" })).toBe("Sunucu 404 hatası verdi");
    expect(describeError("tr", { code: "query", detail: "unclosedParen" })).toBe("Açılan parantez kapanmamış");
    expect(describeError("en", { code: "backup", detail: "corrupt" })).toBe("This file couldn't be restored: the file is damaged");
    expect(describeError("tr", "patladı")).toContain("patladı");
    expect(describeError("tr", null)).toContain("null");
  });
  it("sayıları dile göre yazar", () => {
    expect(translate("tr", "st_total", { n: 12345 })).toBe("12.345 haber");
    expect(translate("en", "st_total", { n: 12345 })).toBe("12,345 articles");
    expect(translate("en", "hours", { n: 1 })).toBe("1 hour");
    expect(translate("de", "days", { n: 1 })).toBe("1 Tag");
    expect(translate("tr", "hours", { n: 1 })).toBe("1 saat");
  });
});

describe("kısayollar", () => {
  it("varsayılanlar çakışmaz", () => {
    expect(keyMap({}).size).toBe(Object.keys(DEFAULT_KEYS).length);
  });
  it("olayları adlandırır", () => {
    expect(eventKey(ev("j"))).toBe("j");
    expect(eventKey(ev("A", { shiftKey: true }))).toBe("Shift+A");
    expect(eventKey(ev("?", { shiftKey: true }))).toBe("?");
    expect(eventKey(ev("k", { metaKey: true }))).toBe("Mod+k");
    expect(eventKey(ev(" "))).toBe("Space");
    expect(eventKey(ev("Shift", { shiftKey: true }))).toBeNull();
    // Caps Lock açıkken Shift'siz büyük harf yine aynı kısayoldur.
    expect(eventKey(ev("J"))).toBe("j");
  });
  it("özel tuş varsayılanı ezer, boş değer kaldırır", () => {
    const m = keyMap({ next: "x", prev: "" });
    expect(m.get("x")).toBe("next");
    expect(m.has("j")).toBe(false);
    expect(m.has("k")).toBe(false);
    expect(conflict({}, "next", "k")).toBe("prev");
    expect(conflict({ prev: "" }, "next", "k")).toBeNull();
  });
  it("yazı alanlarını tanır", () => {
    const i = document.createElement("input");
    expect(isTyping(i)).toBe(true);
    i.type = "checkbox";
    expect(isTyping(i)).toBe(false);
    expect(isTyping(document.body)).toBe(false);
  });
  it("platforma göre gösterir", () => {
    expect(showKey("Mod+Shift+K", true)).toBe("⌘⇧K");
    expect(showKey("Mod+Shift+K", false)).toBe("Ctrl+Shift+K");
  });
});

describe("biçimler", () => {
  it("saat", () => {
    expect(clock(0)).toBe("0:00");
    expect(clock(65)).toBe("1:05");
    expect(clock(3723.9)).toBe("1:02:03");
    expect(clock(NaN)).toBe("0:00");
  });
  it("boyut", () => {
    expect(bytes(900, "en")).toBe("900 B");
    expect(bytes(1536, "en")).toBe("1.5 KB");
  });
  it("kısa tarih", () => {
    const now = new Date(2026, 11, 30, 14, 0).getTime();
    const at = (...a: [number, number, number, number, number]) => new Date(...a).getTime() / 1000;
    expect(shortDate(at(2026, 11, 30, 13, 55), "en", now)).toContain("5");
    expect(shortDate(at(2026, 11, 30, 9, 5), "tr", now)).toBe("09:05");
    expect(shortDate(at(2026, 0, 2, 9, 5), "tr", now)).toBe("2 Oca");
    expect(shortDate(at(2024, 0, 2, 9, 5), "tr", now)).toBe("2 Oca 2024");
  });
  it("görselleri erteler", () => {
    const out = deferImages('<img src="https://a.com/x.png?a=1&amp;b=2" alt="x">', 'Yükle "y"');
    expect(out).not.toMatch(/\ssrc=/);
    expect(out).toContain('data-deferred="https://a.com/x.png?a=1&amp;b=2"');
    expect(out).toContain("Yükle &#34;y&#34;");
    expect(deferImages('<video src="https://a.com/v.mp4" poster="https://a.com/p.jpg" controls=""></video>', "x")).toBe('<video preload="none" src="https://a.com/v.mp4" controls=""></video>');
  });
});

describe("sanal liste", () => {
  it("yalnız görünen aralığı verir", () => {
    expect(slice(10000, 80, 0, 800, 5)).toEqual({ start: 0, end: 15, offset: 0, total: 800000 });
    const s = slice(10000, 80, 8000, 800, 5);
    expect([s.start, s.end, s.offset]).toEqual([95, 115, 7600]);
    expect(slice(0, 80, 0, 800).end).toBe(0);
    expect(slice(3, 80, 99999, 800)).toMatchObject({ start: 2, end: 3 });
  });
  it("satırı görünür yapar", () => {
    expect(reveal(0, 80, 400, 800)).toBe(0);
    expect(reveal(20, 80, 0, 800)).toBe(880);
    expect(reveal(5, 80, 0, 800)).toBe(0);
  });
});
