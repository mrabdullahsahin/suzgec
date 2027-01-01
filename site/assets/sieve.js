// Sayfadaki canlı süzgeç: uygulamadaki sorgu dilinin küçük bir alt kümesi.
// Desteklenenler: kelime, "tam ifade", -olumsuz, OR, ( ), #etiket, intitle:, author:

export function fold(s) {
  return s.replace(/[ıIİ]/g, "i").normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

export function parse(input) {
  const src = input;
  let i = 0;
  const ws = () => {
    while (/\s/.test(src[i] ?? "")) i++;
  };
  const word = (w) => src.startsWith(w, i) && /^[\s()]?$/.test(src[i + w.length] ?? "");
  const value = () => {
    if (src[i] === '"') {
      const end = src.indexOf('"', i + 1);
      const v = src.slice(i + 1, end < 0 ? undefined : end);
      i = end < 0 ? src.length : end + 1;
      return { text: fold(v), exact: true };
    }
    const m = /^[^\s()]+/.exec(src.slice(i));
    i += m ? m[0].length : 1;
    return { text: fold(m?.[0] ?? ""), exact: false };
  };
  const term = () => {
    if (src[i] === "-" && /[^\s)]/.test(src[i + 1] ?? "")) {
      i++;
      const t = term();
      return (e) => !t(e);
    }
    if (src[i] === "(") {
      i++;
      const t = any();
      ws();
      if (src[i] === ")") i++;
      return t;
    }
    if (src[i] === "#" && /[^\s)]/.test(src[i + 1] ?? "")) {
      i++;
      const v = value();
      return (e) => e.tags.some((t) => fold(t) === v.text);
    }
    const op = /^(intitle|author):(?=[^\s)])/.exec(src.slice(i))?.[1];
    if (op) i += op.length + 1;
    const v = value();
    const hit = (s) => {
      const f = ` ${fold(s).replace(/[^\p{L}\p{N}]+/gu, " ").trim()} `;
      const q = v.text.replace(/[^\p{L}\p{N}]+/gu, " ").trim();
      return !q || f.includes(v.exact ? ` ${q} ` : ` ${q}`);
    };
    return (e) => hit(op === "author" ? e.source : op === "intitle" ? e.title : `${e.title} ${e.source}`);
  };
  const all = () => {
    const parts = [];
    for (;;) {
      ws();
      if (i >= src.length || src[i] === ")" || word("OR")) break;
      parts.push(term());
    }
    return (e) => parts.every((p) => p(e));
  };
  const any = () => {
    const parts = [all()];
    for (;;) {
      ws();
      if (!word("OR")) break;
      i += 2;
      ws();
      if (i >= src.length) break;
      parts.push(all());
    }
    return (e) => parts.some((p) => p(e));
  };
  const root = any();
  return root;
}

export const sift = (query, entries) => {
  const f = parse(query);
  return entries.map(f);
};
