import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { ASSETS, stableName } from "./names.mjs";
import { cargoVersion, notes } from "./version.mjs";

const node = (...a) => spawnSync(process.execPath, a, { encoding: "utf8" });
const script = (n) => new URL(n, import.meta.url).pathname.replace(/^\/([A-Z]:)/, "$1");

test("sürüm ve notlar", () => {
  assert.equal(cargoVersion('[workspace]\nversion = "9"\n[workspace.package]\nedition = "2021"\nversion = "1.2.3"\n'), "1.2.3");
  const log = "# D\n\n## 1.1.0 (2027)\n\n- b\n\n## 1.0.0\n- a\n";
  assert.equal(notes(log, "1.1.0"), "- b");
  assert.equal(notes(log, "1.0.0"), "- a");
  assert.throws(() => notes(log, "2.0.0"), /başlığı yok/);
  assert.equal(node(script("version.mjs"), "check").status, 0, "Cargo.toml ve package.json uyuşmalı");
});

test("paket adları", () => {
  assert.equal(stableName("Suzgec_1.0.0_universal.dmg"), "Suzgec-mac.dmg");
  assert.equal(stableName("Suzgec_1.0.0_x64-setup.exe"), "Suzgec-windows.exe");
  assert.equal(stableName("Suzgec_1.0.0_amd64.AppImage.sig"), "Suzgec-linux.AppImage.sig");
  assert.equal(stableName("Suzgec.app.tar.gz"), "Suzgec-mac.app.tar.gz");
  assert.equal(stableName("icon.icns"), null);
  assert.equal(stableName("linuxdeploy-07333c6-x86_64.AppImage"), null);
});

test("toplama ve yayın hazırlığı", () => {
  const d = mkdtempSync(join(tmpdir(), "szg-"));
  try {
    for (const [p, f] of [["dmg", "Suzgec_1.0.0_universal.dmg"], ["macos/Suzgec.app/Contents", "x.deb"], ["macos", "Suzgec.app.tar.gz"], ["macos", "Suzgec.app.tar.gz.sig"], ["nsis", "Suzgec_1.0.0_x64-setup.exe"], ["msi", "Suzgec_1.0.0_x64_en-US.msi"], ["deb", "Suzgec_1.0.0_amd64.deb"], ["appimage", "Suzgec_1.0.0_amd64.AppImage"], ["appimage", "linuxdeploy-07333c6-x86_64.AppImage"]]) {
      mkdirSync(join(d, "b", p), { recursive: true });
      writeFileSync(join(d, "b", p, f), f);
    }
    const out = join(d, "out");
    const c = node(script("collect.mjs"), join(d, "b"), out);
    assert.equal(c.status, 0, c.stderr);
    for (const n of Object.values(ASSETS)) assert.ok(readdirSync(out).includes(n), n);
    assert.equal(readFileSync(join(out, "Suzgec-linux.AppImage"), "utf8"), "Suzgec_1.0.0_amd64.AppImage");
    assert.equal(node(script("finish.mjs"), out, "1.0.0", "a/b").status, 0);
    const latest = JSON.parse(readFileSync(join(out, "latest.json"), "utf8"));
    assert.deepEqual(Object.keys(latest.platforms), ["darwin-aarch64", "darwin-x86_64"]);
    assert.match(readFileSync(join(out, "SHA256SUMS"), "utf8"), /Suzgec-linux\.deb/);
    rmSync(join(out, "Suzgec-linux.deb"));
    assert.match(node(script("finish.mjs"), out, "1.0.0", "a/b").stderr, /eksik paket: Suzgec-linux\.deb/);
  } finally {
    rmSync(d, { recursive: true });
  }
});
