// Gerçek uygulamayı tauri-driver ile süren, bağımlılıksız küçük WebDriver istemcisi.
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, resolve } from "node:path";

const EL = "element-6066-11e4-a52e-4f735466cecf";
const ext = process.platform === "win32" ? ".exe" : "";
const APP = resolve(process.env.SUZGEC_BIN ?? `target/debug/suzgec${ext}`);
const DRIVER = [join(homedir(), ".cargo/bin", `tauri-driver${ext}`), "tauri-driver"].find((p) => p === "tauri-driver" || existsSync(p));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

export async function launch({ dataDir } = {}) {
  const dir = dataDir ?? mkdtempSync(join(tmpdir(), "suzgec-e2e-"));
  // 4400-4999: fetch'in "bad port" diye reddettiği portlar (5060, 6000 gibi) bu aralıkta yok.
  const port = 4400 + Math.floor(Math.random() * 300) * 2;
  const env = { ...process.env, SUZGEC_DATA_DIR: dir, SUZGEC_NO_BACKGROUND: "1", WEBKIT_DISABLE_DMABUF_RENDERER: "1", no_proxy: "localhost,127.0.0.1", NO_PROXY: "localhost,127.0.0.1" };
  const drv = spawn(DRIVER, ["--port", String(port), "--native-port", String(port + 1)], { env, stdio: process.env.DEBUG ? "inherit" : "ignore" });
  const base = `http://127.0.0.1:${port}`;
  const call = async (method, path, body) => {
    const r = await fetch(base + path, { method, body: body === undefined ? undefined : JSON.stringify(body), signal: AbortSignal.timeout(45_000) });
    const j = await r.json();
    if (j.value?.error) throw Object.assign(new Error(`${j.value.error}: ${j.value.message}`), { code: j.value.error });
    return j.value;
  };
  let session;
  for (let i = 0; ; i++) {
    try {
      session = await call("POST", "/session", { capabilities: { alwaysMatch: { "tauri:options": { application: APP }, browserName: "wry" } } });
      break;
    } catch (e) {
      if (i > 40 || (e.code && e.code !== "session not created")) {
        drv.kill();
        throw e;
      }
      await sleep(250);
    }
  }
  const s = `/session/${session.sessionId}`;
  const d = {
    dir,
    sleep,
    run: (fn, ...args) => call("POST", `${s}/execute/sync`, { script: `return (${fn}).apply(null, arguments)`, args }),
    runAsync: (fn, ...args) => call("POST", `${s}/execute/async`, { script: `const a=[...arguments];const done=a.pop();Promise.resolve((${fn}).apply(null,a)).then(v=>done({v}),e=>done({e:JSON.stringify(e)??String(e)}))`, args }).then((r) => {
      if (r?.e) throw new Error(r.e);
      return r?.v;
    }),
    invoke: (cmd, args = {}) => d.runAsync((c, a) => window.__TAURI_INTERNALS__.invoke(c, a), cmd, args),
    async find(css) {
      return (await call("POST", `${s}/element`, { using: "css selector", value: css }))[EL];
    },
    async until(what, fn, ms = 8000) {
      const end = Date.now() + ms;
      let last;
      while (Date.now() < end) {
        try {
          last = await fn();
          if (last) return last;
        } catch (e) {
          last = e;
        }
        await sleep(60);
      }
      const text = await d.text("body").catch(() => "");
      throw new Error(`zaman aşımı: ${what}; son değer: ${last}\n--- ekran ---\n${text.slice(0, 1500)}`);
    },
    /** Sayfayı yeniler ve yenisini bekler; işaret olmasa beklemeler henüz kapanmamış eski sayfayı görüp geçerdi. */
    async reload() {
      await d.run(() => ((window.__old = true), location.reload()));
      await d.until("sayfa yenilenmesi", () => d.run(() => !window.__old && !!document.querySelector("nav, .fatal")), 20000);
    },
    text: (css) => d.run((c) => document.querySelector(c)?.innerText ?? "", css),
    exists: (css) => d.run((c) => !!document.querySelector(c), css),
    count: (css) => d.run((c) => document.querySelectorAll(c).length, css),
    waitText: (css, part, ms) => d.until(`${css} içinde "${part}"`, async () => (await d.text(css)).includes(part), ms),
    /** Menü ve pencereler açılırken öğe bir an tıklanamaz olabilir; kısa süre yeniden dener. */
    async press(find) {
      for (let i = 0; ; i++) {
        try {
          return await call("POST", `${s}/element/${await find()}/click`, {});
        } catch (e) {
          if (i > 25 || !["element not interactable", "element click intercepted", "stale element reference"].includes(e.code)) throw e;
          await sleep(100);
        }
      }
    },
    click: (css) => d.press(() => d.find(css)),
    /** Görünen metniyle tıklar. */
    async clickText(css, text) {
      await d.press(async () => (await d.until(`${css} "${text}"`, () => d.run((c, t) => [...document.querySelectorAll(c)].find((x) => x.innerText.trim() === t || x.getAttribute("aria-label") === t) ?? null, css, text)))[EL]);
    },
    async type(css, text) {
      const id = await d.find(css);
      await call("POST", `${s}/element/${id}/clear`, {});
      await call("POST", `${s}/element/${id}/value`, { text });
    },
    async key(...keys) {
      const down = keys.map((k) => ({ type: "keyDown", value: k }));
      const up = [...keys].reverse().map((k) => ({ type: "keyUp", value: k }));
      await call("POST", `${s}/actions`, { actions: [{ type: "key", id: "k", actions: [...down, ...up] }] });
    },
    frame: (css) => (css === null ? call("POST", `${s}/frame`, { id: null }) : d.find(css).then((id) => call("POST", `${s}/frame`, { id: { [EL]: id } }))),
    async shot(name) {
      mkdirSync("e2e/output", { recursive: true });
      const file = `e2e/output/${name}.png`;
      writeFileSync(file, Buffer.from(await call("GET", `${s}/screenshot`), "base64"));
      return file;
    },
    async quit({ keep = false } = {}) {
      await call("DELETE", s).catch(() => {});
      drv.kill();
      await sleep(200);
      if (process.platform !== "win32") spawnSync("pkill", ["-f", APP]);
      if (!keep && !dataDir) rmSync(dir, { recursive: true, force: true });
    },
  };
  await d.until("arayüz açılışı", () => d.exists("nav, .fatal"), 20000);
  return d;
}
