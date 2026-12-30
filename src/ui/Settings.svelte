<script lang="ts">
  import { onMount } from "svelte";
  import { api, type PluginInfo, type Update } from "../lib/api";
  import { bytes } from "../lib/format";
  import { LANGS } from "../lib/i18n";
  import { conflict, DEFAULT_KEYS, eventKey, showKey, type Action } from "../lib/keys";
  import { app, t } from "../lib/state.svelte";
  import Dialog from "./Dialog.svelte";
  import Rules from "./Rules.svelte";

  const TABS = ["general", "reading", "refresh", "rules", "keys", "sharing", "profiles", "plugins", "data", "about"] as const;
  type Tab = (typeof TABS)[number];
  let { tab: first }: { tab?: string } = $props();
  // svelte-ignore state_referenced_locally
  let tab = $state<Tab>(TABS.includes(first as Tab) ? (first as Tab) : "general");
  const s = $derived(app.settings);

  let css = $state(app.settings.customCss);
  let share = $state($state.snapshot(app.settings.share));
  let port = $state(app.settings.feedServerPort);
  let recording = $state<Action | null>(null);
  let keyError = $state("");
  let plugins = $state<PluginInfo[]>([]);
  let update = $state<Update | null | undefined>(undefined);
  let busy = $state(false);

  const keyRows = $derived((Object.entries(DEFAULT_KEYS) as [Action, string][]).map(([a, d]) => [a, s.keys[a] ?? d] as const));
  const loadPlugins = async () => (plugins = await api.plugins());
  onMount(() => void app.attempt(loadPlugins));

  function record(e: KeyboardEvent, a: Action) {
    if (recording !== a) return;
    if (e.key === "Tab") return void (recording = null);
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") return void (recording = null);
    const k = e.key === "Backspace" ? "" : eventKey(e);
    if (k === null) return;
    const other = k ? conflict(s.keys, a, k) : null;
    if (other) return void (keyError = t("keyConflict", { key: showKey(k, app.mac), action: t(`k_${other}`) }));
    keyError = "";
    recording = null;
    app.saveSettings({ keys: { ...s.keys, [a]: k } });
  }

  /** Onaylansa da vazgeçilse de aynı sekmeye dönülür. */
  const ask = (text: string, action: string, back: Tab, run: () => Promise<unknown>) => (app.dialog = { type: "confirm", text, action, run, back: { type: "settings", tab: back } });

  let shareError = $state("");
  async function saveShare() {
    const list = $state.snapshot(share).map((x) => ({ name: x.name.trim(), url: x.url.trim() }));
    // Sessizce atmak yerine hangi satırın hatalı olduğunu söyle.
    const bad = list.find((x) => !x.name || !/^(https?:\/\/|mailto:)\S+$/.test(x.url));
    shareError = bad ? t("shareBad", { name: bad.name || bad.url }) : "";
    if (bad) return;
    await app.saveSettings({ share: list });
    share = $state.snapshot(app.settings.share);
  }

  async function work(fn: () => Promise<unknown>) {
    busy = true;
    await app.attempt(fn);
    busy = false;
  }
  const newProfile = (id: string, value: string) =>
    (app.dialog = { type: "prompt", title: id ? t("rename") : t("profileNew"), label: t("name"), value, back: { type: "settings", tab: "profiles" }, run: async (v) => (app.boot!.profiles = await api.saveProfile(id, v)) });
</script>

<Dialog title={t("settings")} width={860} height="min(640px, calc(100vh - 64px))">
  <div class="layout">
    <div class="tabs" role="tablist" aria-orientation="vertical" aria-label={t("settings")}>
      {#each TABS as x (x)}
        <button role="tab" id="tab-{x}" aria-selected={tab === x} aria-controls="panel" tabindex={tab === x ? 0 : -1} data-autofocus={tab === x ? "" : undefined} onclick={() => (tab = x)}
          onkeydown={(e) => {
            const d = { ArrowDown: 1, ArrowUp: -1 }[e.key];
            if (!d) return;
            e.preventDefault();
            tab = TABS[(TABS.indexOf(tab) + d + TABS.length) % TABS.length];
            document.getElementById(`tab-${tab}`)?.focus();
          }}>{t(`s_${x}`)}</button>
      {/each}
    </div>

    <div class="panel stack" role="tabpanel" id="panel" aria-labelledby="tab-{tab}">
      {#if tab === "general"}
        <label class="field narrow"><span>{t("language")}</span>
          <select value={s.lang} onchange={(e) => app.saveSettings({ lang: e.currentTarget.value })}>
            <option value="system">{t("systemDefault")}</option>
            {#each Object.entries(LANGS) as [k, v] (k)}<option value={k}>{v}</option>{/each}
          </select></label>
        <label class="field narrow"><span>{t("theme")}</span>
          <select value={s.theme} onchange={(e) => app.saveSettings({ theme: e.currentTarget.value })}>
            <option value="system">{t("systemDefault")}</option>
            {#each ["emaye", "gece", "kagit", "kontrast"] as const as k (k)}<option value={k}>{t(`th_${k}`)}</option>{/each}
          </select></label>
        <label class="check"><input type="checkbox" checked={s.closeToTray} onchange={(e) => app.saveSettings({ closeToTray: e.currentTarget.checked })} /><span>{t("closeToTray")}</span></label>
        <label class="check"><input type="checkbox" checked={s.notifyNew} onchange={(e) => app.saveSettings({ notifyNew: e.currentTarget.checked })} /><span>{t("notifyNew")}<br /><span class="hint">{t("notifyNewHint")}</span></span></label>
        <label class="check"><input type="checkbox" checked={s.checkUpdates} onchange={(e) => app.saveSettings({ checkUpdates: e.currentTarget.checked })} /><span>{t("checkUpdates")}</span></label>
        <div class="field">
          <label class="legend" for="css">{t("customCss")}</label>
          <span class="hint">{t("customCssHint")}</span>
          <textarea id="css" class="code" bind:value={css} spellcheck="false" onchange={() => app.saveSettings({ customCss: css })}></textarea>
        </div>
      {:else if tab === "reading"}
        <label class="field narrow"><span>{t("fontSize")}: {s.fontSize}</span><input type="range" min="12" max="28" value={s.fontSize} onchange={(e) => app.saveSettings({ fontSize: e.currentTarget.valueAsNumber })} /></label>
        <label class="field narrow"><span>{t("readerWidth")}: {t("characters", { n: s.readerWidth })}</span><input type="range" min="45" max="110" value={s.readerWidth} onchange={(e) => app.saveSettings({ readerWidth: e.currentTarget.valueAsNumber })} /></label>
        <label class="check"><input type="checkbox" checked={s.readerSerif} onchange={(e) => app.saveSettings({ readerSerif: e.currentTarget.checked })} /><span>{t("readerSerif")}</span></label>
        <label class="check"><input type="checkbox" checked={s.loadImages} onchange={(e) => app.saveSettings({ loadImages: e.currentTarget.checked })} /><span>{t("loadImages")}<br /><span class="hint">{t("loadImagesHint")}</span></span></label>
        <label class="check"><input type="checkbox" checked={s.markReadOnOpen} onchange={(e) => app.saveSettings({ markReadOnOpen: e.currentTarget.checked })} /><span>{t("markOnOpen")}</span></label>
        <label class="check"><input type="checkbox" checked={s.markReadOnScroll} onchange={(e) => app.saveSettings({ markReadOnScroll: e.currentTarget.checked })} /><span>{t("markOnScroll")}</span></label>
        <label class="check"><input type="checkbox" checked={s.sortOldest} onchange={(e) => app.saveSettings({ sortOldest: e.currentTarget.checked })} /><span>{t("oldestFirst")}</span></label>
      {:else if tab === "refresh"}
        <label class="field narrow"><span>{t("interval")}</span>
          <select value={s.refreshMin ?? 0} onchange={(e) => app.saveSettings({ refreshMin: Number(e.currentTarget.value) || null })}>
            <option value={0}>{t("intervalAuto")}</option>
            {#each [15, 30] as m (m)}<option value={m}>{t("minutes", { n: m })}</option>{/each}
            {#each [1, 3, 6, 12, 24] as h (h)}<option value={h * 60}>{t("hours", { n: h })}</option>{/each}
          </select></label>
        <label class="field narrow"><span>{t("keepDays")}</span>
          <select value={s.keepDays ?? 0} onchange={(e) => app.saveSettings({ keepDays: Number(e.currentTarget.value) || null })}>
            {#each [7, 30, 90, 180, 365] as d (d)}<option value={d}>{t("days", { n: d })}</option>{/each}
            <option value={0}>{t("keepForever")}</option>
          </select></label>
        <label class="field narrow"><span>{t("keepMax")}</span>
          <select value={s.keepMax ?? 0} onchange={(e) => app.saveSettings({ keepMax: Number(e.currentTarget.value) || null })}>
            {#each [50, 200, 1000, 5000] as n (n)}<option value={n}>{t("items", { n })}</option>{/each}
            <option value={0}>{t("keepUnlimited")}</option>
          </select></label>
      {:else if tab === "rules"}
        <Rules />
      {:else if tab === "keys"}
        <p class="hint">{t("keysHint")}</p>
        {#if keyError}<p class="error" role="alert">{keyError}</p>{/if}
        <div class="keys">
          {#each keyRows as [a, k] (a)}
            <div><span id="k-{a}">{t(`k_${a}`)}</span>
              <button class="btn" aria-labelledby="k-{a}" onclick={() => ((recording = a), (keyError = ""))} onblur={() => (recording = null)} onkeydown={(e) => record(e, a)}>{recording === a ? t("keyPress") : k ? showKey(k, app.mac) : t("keyNone")}</button></div>
          {/each}
        </div>
        <div><button class="btn" onclick={() => app.saveSettings({ keys: {} })}>{t("keysReset")}</button></div>
      {:else if tab === "sharing"}
        <p class="hint">{t("shareHint")}</p>
        {#each share as x, i (i)}
          <div class="row">
            <input class="sname" bind:value={x.name} aria-label={t("name")} maxlength="60" />
            <input class="code" bind:value={x.url} aria-label={t("shareUrl")} spellcheck="false" />
            <button class="btn danger" onclick={() => (share = share.filter((_, n) => n !== i))}>{t("delete")}</button>
          </div>
        {/each}
        {#if shareError}<p class="error" role="alert">{shareError}</p>{/if}
        <div class="row">
          <button class="btn" onclick={() => (share = [...share, { name: "", url: "https://" }])}>{t("shareAdd")}</button>
          <button class="btn primary" onclick={saveShare}>{t("save")}</button>
        </div>
        <hr />
        <label class="check"><input type="checkbox" checked={s.feedServer} onchange={(e) => app.saveSettings({ feedServer: e.currentTarget.checked })} /><span>{t("server")}<br /><span class="hint">{t("serverHint")}</span></span></label>
        {#if s.feedServer}
          <label class="field narrow"><span>{t("port")}</span><input type="number" min="1024" max="65535" bind:value={port} onchange={() => port >= 1024 && port <= 65535 && app.saveSettings({ feedServerPort: port })} /></label>
        {/if}
      {:else if tab === "profiles"}
        <p class="hint">{t("profilesHint")}</p>
        {#each app.boot!.profiles as p (p.id)}
          <div class="row line">
            <span class="grow legend clip">{p.name}</span>
            {#if p.id === app.boot!.activeProfile}<span class="hint">{t("profileActive")}</span>
            {:else}<button class="btn" disabled={busy} onclick={() => work(async () => { await app.stopPlaying(); await api.switchProfile(p.id); app.dialog = null; await app.reboot(); })}>{t("profileUse")}</button>{/if}
            <button class="btn" onclick={() => newProfile(p.id, p.name)}>{t("rename")}</button>
            {#if p.id !== app.boot!.activeProfile}<button class="btn danger" onclick={() => ask(t("deleteProfileAsk", { name: p.name }), t("delete"), "profiles", async () => (app.boot!.profiles = await api.deleteProfile(p.id)))}>{t("delete")}</button>{/if}
          </div>
        {/each}
        <div><button class="btn" onclick={() => newProfile("", "")}>{t("profileNew")}</button></div>
      {:else if tab === "plugins"}
        <p class="hint">{t("pluginsHint")}</p>
        {#each plugins as p (p.id)}
          <div class="row line">
            <label class="check grow"><input type="checkbox" checked={p.enabled} onchange={(e) => work(async () => { await api.enablePlugin(p.id, e.currentTarget.checked); await loadPlugins(); })} /><span><span class="legend">{p.name}</span> <span class="hint">{bytes(p.size, app.lang)}</span></span></label>
            <button class="btn danger" onclick={() => ask(t("deletePluginAsk", { name: p.name }), t("delete"), "plugins", () => api.deletePlugin(p.id))}>{t("delete")}</button>
          </div>
        {:else}<p>{t("pluginNone")}</p>{/each}
        <div><button class="btn" disabled={busy} onclick={() => work(async () => { if (await api.installPlugin()) { app.toast(t("pluginInstalled")); await loadPlugins(); } })}>{t("pluginInstall")}</button></div>
      {:else if tab === "data"}
        <div class="field"><span>{t("dataOpml")}</span><span class="hint">{t("dataOpmlHint")}</span>
          <div class="row">
            <button class="btn" disabled={busy} onclick={() => work(async () => { const r = await api.importOpml(); if (r) app.toast(t("imported", { added: r.added, skipped: r.skipped }) + (r.invalid ? `. ${t("importedInvalid", { n: r.invalid })}` : "")); })}>{t("import")}</button>
            <button class="btn" disabled={busy} onclick={() => work(async () => (await api.exportOpml()) && app.toast(t("exported")))}>{t("export")}</button>
          </div></div>
        <div class="field"><span>{t("dataBackup")}</span><span class="hint">{t("dataBackupHint")}</span>
          <div class="row">
            <button class="btn" disabled={busy} onclick={() => work(async () => (await api.backup()) && app.toast(t("backedUp")))}>{t("backupNow")}</button>
            <button class="btn" disabled={busy} onclick={() => ask(t("restoreAsk"), t("restore"), "data", async () => { await app.stopPlaying(); if (await api.restore()) { await app.reboot(); app.toast(t("restored")); } })}>{t("restore")}</button>
          </div></div>
      {:else}
        <p class="legend">Süzgeç. {t("version", { v: app.boot!.version })}</p>
        <p>{t("aboutText")}</p>
        <div class="row">
          <button class="btn" disabled={busy} onclick={() => work(async () => (update = await api.checkUpdate()))}>{t("updateCheck")}</button>
          <button class="btn" onclick={() => app.attempt(() => api.openExternal("https://github.com/mrabdullahsahin/suzgec"))}>{t("sourceCode")}</button>
        </div>
        {#if update === null}<p role="status">{t("updateNone")}</p>{/if}
        {#if update}
          <p class="legend">{t("updateReady", { v: update.version })}</p>
          <p class="notes">{update.notes}</p>
          <div>
            {#if update.canInstall}<button class="btn primary" disabled={busy} onclick={() => work(() => api.installUpdate())}>{busy ? t("updating") : t("updateInstall")}</button>
            {:else}<button class="btn primary" onclick={() => app.attempt(() => api.openExternal(update!.url))}>{t("updateGet")}</button>{/if}
          </div>
        {/if}
      {/if}
    </div>
  </div>
</Dialog>

<style>
  .layout {
    display: grid;
    grid-template-columns: 168px minmax(0, 1fr);
    gap: 28px;
    height: 100%;
  }
  .tabs {
    display: grid;
    align-content: start;
    gap: 2px;
  }
  .tabs button {
    height: 31px;
    padding: 0 10px;
    border-radius: 7px;
    text-align: left;
  }
  .tabs button:hover {
    background: var(--hover);
  }
  .tabs [aria-selected="true"] {
    background: var(--select);
    font-weight: 600;
  }
  .panel {
    overflow: auto;
    padding: 2px 6px 12px 2px;
  }
  .narrow {
    max-width: 320px;
  }
  .keys {
    columns: 2;
    column-gap: 32px;
  }
  .keys div {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    break-inside: avoid;
    padding: 3px 0;
  }
  .keys .btn {
    min-width: 64px;
    min-height: 27px;
  }
  .sname {
    max-width: 130px;
  }
  hr {
    width: 100%;
    border: 0;
    border-top: 1px solid var(--line);
    margin: 4px 0;
  }
  .line {
    padding-bottom: 10px;
    border-bottom: 1px solid var(--line);
  }
  .field .row {
    margin-top: 4px;
  }
  .notes {
    white-space: pre-wrap;
    max-height: 180px;
    overflow: auto;
    user-select: text;
  }
  @media (max-width: 760px) {
    .layout {
      grid-template-columns: 130px minmax(0, 1fr);
      gap: 14px;
    }
    .keys {
      columns: 1;
    }
  }
</style>
