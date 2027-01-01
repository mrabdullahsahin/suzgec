// Yayın öncesi son adım: eksik paket denetimi, özetler ve (imzalıysa) güncelleyici bildirimi.
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { ASSETS } from "./names.mjs";

const [dir, version, repo] = process.argv.slice(2);
const missing = Object.values(ASSETS).filter((n) => !existsSync(join(dir, n)));
if (missing.length) throw new Error(`eksik paket: ${missing.join(", ")}`);

const url = (n) => `https://github.com/${repo}/releases/download/v${version}/${n}`;
const platforms = {};
for (const [keys, file] of [
  [["darwin-aarch64", "darwin-x86_64"], "Suzgec-mac.app.tar.gz"],
  [["windows-x86_64"], "Suzgec-windows.exe"],
  [["linux-x86_64"], "Suzgec-linux.AppImage"],
]) {
  const sig = join(dir, `${file}.sig`);
  if (existsSync(sig)) for (const k of keys) platforms[k] = { signature: readFileSync(sig, "utf8").trim(), url: url(file) };
}
if (Object.keys(platforms).length) writeFileSync(join(dir, "latest.json"), JSON.stringify({ version, pub_date: new Date().toISOString(), platforms }, null, 2));

const sums = readdirSync(dir)
  .filter((f) => f !== "SHA256SUMS")
  .sort()
  .map((f) => `${createHash("sha256").update(readFileSync(join(dir, f))).digest("hex")}  ${f}`);
writeFileSync(join(dir, "SHA256SUMS"), `${sums.join("\n")}\n`);
console.log(sums.join("\n"));
