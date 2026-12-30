// Derleme klasöründeki paketleri sabit adlarla tek klasöre toplar.
import { cpSync, mkdirSync, readdirSync } from "node:fs";
import { basename, join } from "node:path";
import { stableName } from "./names.mjs";

const [from, to] = process.argv.slice(2);
mkdirSync(to, { recursive: true });
const seen = new Map();
for (const e of readdirSync(from, { recursive: true, withFileTypes: true })) {
  // .app bir klasördür; içindeki dosyalar paket değildir.
  if (!e.isFile() || e.parentPath.includes(".app") || e.parentPath.includes("AppDir")) continue;
  const name = stableName(e.name);
  if (!name) continue;
  if (seen.has(name)) throw new Error(`${name} için iki aday: ${seen.get(name)}, ${e.name}`);
  seen.set(name, e.name);
  cpSync(join(e.parentPath, e.name), join(to, name));
  console.log(`${e.name} -> ${name}`);
}
if (!seen.size) throw new Error(`${basename(from)} içinde paket yok`);
