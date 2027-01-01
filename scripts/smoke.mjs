// Derlenmiş uygulamayı açar; arayüz yüklenip veritabanına ulaşınca uygulama kendini 0 ile kapatır.
import { spawn } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const arg = process.argv[2];
const bin = [arg, `${arg}.exe`].map((p) => resolve(p)).find(existsSync);
if (!bin) {
  console.error(`bulunamadı: ${arg}`);
  process.exit(1);
}
const dir = mkdtempSync(join(tmpdir(), "suzgec-smoke-"));
const app = spawn(bin, [], { env: { ...process.env, SUZGEC_SMOKE: "1", SUZGEC_DATA_DIR: dir }, stdio: "inherit" });
const timer = setTimeout(() => {
  console.error("90 saniyede açılmadı");
  app.kill("SIGKILL");
}, 90_000);
app.on("exit", (code, signal) => {
  clearTimeout(timer);
  const db = existsSync(join(dir, "profiles", "main.db"));
  rmSync(dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
  console.log(`çıkış: ${code ?? signal}, veritabanı: ${db ? "var" : "yok"}`);
  process.exit(code === 0 && db ? 0 : 1);
});
