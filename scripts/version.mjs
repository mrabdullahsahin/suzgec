// Sürümün tek kaynağı Cargo.toml'dur.
//   version.mjs            sürümü yazar
//   version.mjs check      package.json ile uyuşmazsa hata verir
//   version.mjs set X.Y.Z  iki dosyayı birden günceller
//   version.mjs notes X    CHANGELOG.md'den o sürümün notlarını yazar
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = new URL("..", import.meta.url);
const read = (p) => readFileSync(new URL(p, root), "utf8");
const RE = /(\[workspace\.package\][^[]*?\nversion = ")([^"]+)(")/;

export const cargoVersion = (toml) => {
  const m = RE.exec(toml);
  if (!m) throw new Error("Cargo.toml içinde [workspace.package] version yok");
  return m[2];
};
export function notes(changelog, version) {
  const lines = changelog.split("\n");
  const start = lines.findIndex((l) => l.startsWith(`## ${version}`));
  if (start < 0) throw new Error(`CHANGELOG.md içinde "## ${version}" başlığı yok`);
  const end = lines.findIndex((l, i) => i > start && l.startsWith("## "));
  const body = lines.slice(start + 1, end < 0 ? undefined : end).join("\n").trim();
  if (!body) throw new Error(`${version} notları boş`);
  return body;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [cmd, arg] = process.argv.slice(2);
  const v = cargoVersion(read("Cargo.toml"));
  if (!cmd) console.log(v);
  else if (cmd === "check") {
    const p = JSON.parse(read("package.json")).version;
    if (p !== v) throw new Error(`Cargo.toml ${v}, package.json ${p}`);
  } else if (cmd === "set") {
    if (!/^\d+\.\d+\.\d+$/.test(arg ?? "")) throw new Error("sürüm X.Y.Z biçiminde olmalı");
    writeFileSync(new URL("Cargo.toml", root), read("Cargo.toml").replace(RE, `$1${arg}$3`));
    for (const f of ["package.json", "package-lock.json"]) {
      const j = JSON.parse(read(f));
      j.version = arg;
      if (j.packages?.[""]) j.packages[""].version = arg;
      writeFileSync(new URL(f, root), `${JSON.stringify(j, null, 2)}\n`);
    }
  } else if (cmd === "notes") console.log(notes(read("CHANGELOG.md"), arg));
  else throw new Error(`bilinmeyen komut: ${cmd}`);
}
