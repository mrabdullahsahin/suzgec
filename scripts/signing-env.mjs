// Dolu olan imza değişkenlerini sonraki adımlara aktarır, güncelleyici için ek yapılandırma üretir.
import { appendFileSync, writeFileSync } from "node:fs";

const env = process.env;
const out = (k, v) => appendFileSync(env.GITHUB_ENV, `${k}<<SUZGEC_EOF\n${v}\nSUZGEC_EOF\n`);
const apple = ["APPLE_CERTIFICATE", "APPLE_CERTIFICATE_PASSWORD", "APPLE_SIGNING_IDENTITY", "APPLE_ID", "APPLE_PASSWORD", "APPLE_TEAM_ID"];
if (env.RUNNER_OS === "macOS" && env.APPLE_CERTIFICATE) for (const k of apple) if (env[k]) out(k, env[k]);
console.log(`macOS sertifikası: ${env.APPLE_CERTIFICATE ? "var" : "yok, geçici imza kullanılacak"}`);

const updater = env.TAURI_SIGNING_PRIVATE_KEY && env.UPDATER_PUBKEY;
if (updater) {
  out("TAURI_SIGNING_PRIVATE_KEY", env.TAURI_SIGNING_PRIVATE_KEY);
  out("TAURI_SIGNING_PRIVATE_KEY_PASSWORD", env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? "");
  const conf = {
    bundle: { createUpdaterArtifacts: true },
    plugins: { updater: { pubkey: env.UPDATER_PUBKEY, endpoints: [`https://github.com/${env.GITHUB_REPOSITORY}/releases/latest/download/latest.json`] } },
  };
  writeFileSync("updater.conf.json", JSON.stringify(conf));
  out("TAURI_EXTRA_ARGS", "--config updater.conf.json");
}
console.log(`uygulama içi güncelleme: ${updater ? "açık" : "kapalı, kullanıcı indirme sayfasına yönlendirilir"}`);
