<script lang="ts">
  import { onMount } from "svelte";
  import { api, type Kind, type Preview, type Scrape } from "../lib/api";
  import { shortDate } from "../lib/format";
  import { app, t } from "../lib/state.svelte";
  import CategoryPicker from "./CategoryPicker.svelte";
  import Dialog from "./Dialog.svelte";
  import { emptyScrape, SCRAPE_FIELDS } from "./scrape";

  let { url: initial }: { url: string } = $props();
  // svelte-ignore state_referenced_locally
  let url = $state(initial);
  let kind = $state<Kind>("html");
  let cfg = $state<Scrape>(emptyScrape());
  let frame = $state<HTMLIFrameElement>();
  let src = $state("");
  let json = $state<string | null>(null);
  let mode = $state<keyof Scrape>("title");
  let status = $state("");
  let preview = $state<Preview | null>(null);
  let error = $state("");
  let busy = $state(false);
  let name = $state("");
  let categoryId = $state<number | null>(null);
  let newCategory = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;

  onMount(load);

  async function load() {
    busy = true;
    error = "";
    try {
      const p = await api.picker(url);
      src = p.url;
      json = p.json;
      kind = p.json === null ? "html" : "json";
      status = p.json === null ? t("scrapeStep") : t("scrapeJsonHint");
    } catch (e) {
      error = app.describe(e);
    } finally {
      busy = false;
    }
  }

  const post = (m: object) => frame?.contentWindow?.postMessage({ target: "suzgec-picker", ...m }, "*");

  function onmessage(e: MessageEvent) {
    // Çerçeve yalıtılmış olduğu için kökeni "null"dır; gönderen pencereye bakılır.
    if (!frame || e.source !== frame.contentWindow || e.data?.source !== "suzgec-picker") return;
    const m = e.data as { type: string; config?: Scrape; field?: keyof Scrape; value?: string };
    const text = (v: unknown) => (typeof v === "string" ? v.slice(0, 2000) : "");
    if (m.type === "picked" && m.config) {
      for (const k of SCRAPE_FIELDS) cfg[k] = text(m.config[k]);
      check(0);
    } else if (m.type === "field" && m.field && SCRAPE_FIELDS.includes(m.field)) {
      cfg[m.field] = text(m.value);
      mode = "title";
      post({ mode, config: $state.snapshot(cfg) });
      check(0);
    } else if (m.type === "miss") {
      status = mode === "title" ? t("scrapeMiss") : t("scrapeOutside");
    }
  }

  function check(delay = 500) {
    clearTimeout(timer);
    if (!cfg.item.trim()) return (preview = null);
    timer = setTimeout(async () => {
      const n = ++seq;
      error = "";
      try {
        const p = await api.scrapePreview(url, kind, $state.snapshot(cfg));
        if (n !== seq) return;
        preview = p;
        if (!name) name = p.title;
        status = p.count ? "" : t("scrapeNone");
      } catch (e) {
        if (n !== seq) return;
        preview = null;
        error = app.describe(e);
      }
    }, delay);
  }

  async function add() {
    busy = true;
    error = "";
    try {
      const id = await api.addFeed({ url, title: name, kind, scrape: $state.snapshot(cfg), categoryId, newCategory });
      app.dialog = null;
      app.side = await api.sidebar();
      app.go({ type: "feed", id });
      app.toast(t("added", { name: name || url }));
    } catch (e) {
      error = app.describe(e);
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window {onmessage} />

<Dialog title={t("scrapeTitle")} width={1180} height="calc(100vh - 64px)">
  <div class="grid">
    <div class="page">
      {#if json !== null}
        <pre class="code">{json}</pre>
      {:else if src}
        <iframe bind:this={frame} {src} title={url} sandbox="allow-scripts"></iframe>
      {:else}
        <p class="hint wait" role="status">{busy ? t("loading") : ""}</p>
      {/if}
    </div>
    <div class="side stack">
      {#if status}<p role="status">{status}</p>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      {#if preview}
        <div>
          <p class="legend">{t("scrapeCount", { n: preview.count })}</p>
          <ul>
            {#each preview.entries as e, i (i)}
              <li>
                <span>{e.title || t("untitled")}</span>
                <span class="hint clip">{e.publishedAt ? `${shortDate(e.publishedAt, app.lang)} ` : ""}{e.link}</span>
              </li>
            {/each}
          </ul>
        </div>
        <label class="field"><span>{t("name")}</span><input bind:value={name} maxlength="300" /></label>
        <CategoryPicker bind:value={categoryId} bind:name={newCategory} />
      {/if}
      <details open={json !== null}>
        <summary>{t("scrapeAdvanced")}</summary>
        <div class="stack fields">
          {#each SCRAPE_FIELDS as k (k)}
            <label class="field">
              <span class="row"><span class="grow">{t(`f_${k}`)}</span>
                {#if json === null && k !== "item" && cfg.item}
                  <button type="button" class="pick" aria-pressed={mode === k} onclick={(e) => (e.preventDefault(), (mode = k), post({ mode: k }))}>{mode === k ? t("scrapePicking") : t("scrapePick")}</button>
                {/if}
              </span>
              <input class="code" bind:value={cfg[k]} spellcheck="false" oninput={() => (check(), post({ config: $state.snapshot(cfg) }))} />
            </label>
          {/each}
        </div>
      </details>
    </div>
  </div>
  {#snippet footer()}
    <button class="btn" onclick={() => (app.dialog = null)}>{t("cancel")}</button>
    <button class="btn primary" disabled={busy || !preview?.count} onclick={add}>{t("add")}</button>
  {/snippet}
</Dialog>

<style>
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 20px;
    height: 100%;
    min-height: 300px;
  }
  .page {
    border: 1px solid var(--line);
    border-radius: 10px;
    overflow: auto;
    background: #fff;
    color: #16203a;
  }
  iframe {
    display: block;
    width: 100%;
    height: 100%;
    border: 0;
  }
  pre {
    margin: 0;
    padding: 14px;
    user-select: text;
  }
  .wait {
    padding: 20px;
    color: #4c5876;
  }
  .side {
    overflow: auto;
    padding: 2px;
  }
  ul {
    margin: 8px 0 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 8px;
  }
  li {
    display: grid;
  }
  summary {
    font-weight: 550;
  }
  .fields {
    margin-top: 12px;
    gap: 10px;
  }
  .pick {
    color: var(--accent);
    font-size: 12px;
  }
  .pick:hover {
    text-decoration: underline;
  }
  .pick[aria-pressed="true"] {
    color: var(--drop);
  }
  @media (max-width: 860px) {
    .grid {
      grid-template-columns: 1fr;
      grid-template-rows: 1fr auto;
    }
  }
</style>
