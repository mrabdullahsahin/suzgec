<script lang="ts">
  import { api, type AppError, type Candidate } from "../lib/api";
  import { app, t } from "../lib/state.svelte";
  import CategoryPicker from "./CategoryPicker.svelte";
  import Dialog from "./Dialog.svelte";

  let { url: initial = "" }: { url?: string } = $props();
  // svelte-ignore state_referenced_locally
  let url = $state(initial);
  let found = $state<Candidate[]>([]);
  let chosen = $state<string[]>([]);
  let categoryId = $state<number | null>(null);
  let newCategory = $state("");
  let busy = $state(false);
  let error = $state("");
  let nothing = $state(false);
  /** İkinci kaynakta hata olursa yeniden denemede ilki atlanır. */
  const done = new Set<string>();

  async function find(e?: SubmitEvent) {
    e?.preventDefault();
    if (busy || !url.trim()) return;
    busy = true;
    error = "";
    nothing = false;
    found = [];
    try {
      found = await api.discover(url);
      chosen = [found[0].url];
    } catch (x) {
      if ((x as AppError).code === "noFeedFound") nothing = true;
      else error = app.describe(x);
    } finally {
      busy = false;
    }
  }

  async function add() {
    busy = true;
    error = "";
    let last = 0;
    try {
      for (const c of found.filter((c) => chosen.includes(c.url))) {
        const title = c.note === "noShorts" ? `${c.title} (${t("noShorts")})` : c.title;
        if (done.has(c.url)) continue;
        last = await api.addFeed({ url: c.url, title, siteUrl: c.siteUrl, categoryId, newCategory });
        done.add(c.url);
        app.toast(t("added", { name: title }));
      }
      app.dialog = null;
      app.side = await api.sidebar();
      app.go({ type: "feed", id: last });
    } catch (x) {
      error = app.describe(x);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title={t("addTitle")} width={520}>
  <div class="stack">
    <form onsubmit={find}>
      <label class="field">
        <span>{t("addUrl")}</span>
        <div class="row">
          <input bind:value={url} data-autofocus required spellcheck="false" autocomplete="off" placeholder={t("addUrlHint")} aria-invalid={!!error} oninput={() => ((nothing = false), (found = []))} />
          <button class={["btn", { primary: !found.length }]} disabled={busy || !url.trim()}>{busy && !found.length ? t("finding") : t("find")}</button>
        </div>
      </label>
    </form>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if nothing}
      <div class="nothing" role="status">
        <p class="legend">{t("noFeedTitle")}</p>
        <p class="hint">{t("noFeedHint")}</p>
        <button class="btn primary" onclick={() => (app.dialog = { type: "scrape", url })}>{t("makeFeed")}</button>
      </div>
    {/if}
    {#if found.length}
      <fieldset>
        <legend class="legend">{t("found")}</legend>
        {#each found as c (c.url)}
          <label class="check">
            <input type="checkbox" value={c.url} bind:group={chosen} />
            <span class="grow">
              <span class="name">{c.title || c.url}{#if c.note}<span class="hint">{t(c.note)}</span>{/if}</span>
              <span class="hint url clip">{c.url}</span>
            </span>
          </label>
        {/each}
      </fieldset>
      <CategoryPicker bind:value={categoryId} bind:name={newCategory} />
    {/if}
  </div>
  {#snippet footer()}
    {#if found.length}
      <button class="btn left" onclick={() => (app.dialog = { type: "scrape", url })}>{t("makeFeed")}</button>
    {/if}
    <button class="btn" onclick={() => (app.dialog = null)}>{t("cancel")}</button>
    <button class="btn primary" disabled={busy || !chosen.length || !found.length} onclick={add}>{t("add")}</button>
  {/snippet}
</Dialog>

<style>
  .nothing {
    display: grid;
    gap: 6px;
    justify-items: start;
  }
  .nothing .btn {
    margin-top: 6px;
  }
  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    display: grid;
    gap: 10px;
    max-height: 240px;
    overflow: auto;
  }
  legend {
    margin-bottom: 8px;
  }
  .name {
    display: flex;
    gap: 8px;
    align-items: baseline;
  }
  .url {
    display: block;
    max-width: 440px;
  }
  .left {
    margin-right: auto;
  }
</style>
