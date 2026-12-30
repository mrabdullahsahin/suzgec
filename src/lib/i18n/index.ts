import de from "./de";
import en from "./en";
import tr from "./tr";

export type Key = keyof typeof tr;
export type Params = Record<string, string | number>;
export const LANGS = { tr: "Türkçe", en: "English", de: "Deutsch" } as const;
export type Lang = keyof typeof LANGS;

const dicts: Record<Lang, Record<Key, string>> = { tr, en, de };

export function translate(lang: Lang, key: Key, params?: Params): string {
  const s = dicts[lang][key] ?? en[key] ?? key;
  if (!params) return s;
  // "{n|article|articles}": sayı ve ona uyan biçim. Türkçede çoğul eki gelmediği için gerekmez.
  return s.replace(/\{(\w+)(?:\|([^|}]+)\|([^}]+))?\}/g, (m, k: string, one?: string, other?: string) => {
    const v = params[k];
    if (v === undefined) return m;
    if (typeof v !== "number") return v;
    const word = one && (new Intl.PluralRules(lang).select(v) === "one" ? one : other);
    return v.toLocaleString(lang) + (word ? ` ${word}` : "");
  });
}

export const has = (key: string): key is Key => Object.hasOwn(tr, key);
export const isLang = (s: string): s is Lang => Object.hasOwn(LANGS, s);

interface ErrorLike {
  code?: unknown;
  detail?: unknown;
}

/** Rust hatasını kullanıcı diline çevirir. */
export function describeError(lang: Lang, e: unknown): string {
  const { code, detail } = (typeof e === "object" && e !== null ? e : { detail: String(e) }) as ErrorLike;
  const d = String(detail ?? "");
  if (code === "query" && has(`q_${d}`)) return translate(lang, `q_${d}` as Key);
  const text = has(`d_${d}`) ? translate(lang, `d_${d}` as Key) : d;
  const key = `err_${String(code)}`;
  return translate(lang, has(key) ? key : "err_unknown", { detail: text });
}
