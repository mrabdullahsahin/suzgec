<script lang="ts">
  import { api, type Feed } from "../lib/api";
  import { app, t } from "../lib/state.svelte";
  import CategoryPicker from "./CategoryPicker.svelte";
  import Dialog from "./Dialog.svelte";
  import { SCRAPE_FIELDS } from "./scrape";

  let { feed }: { feed: Feed } = $props();
  // svelte-ignore state_referenced_locally
  let f = $state(structuredClone($state.snapshot(feed)) as Feed);
  let newCategory = $state("");
  let error = $state("");
  let busy = $state(false);

  async function save(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = "";
    try {
      if (newCategory.trim()) f.categoryId = await api.saveCategory(0, newCategory);
      const { title, url, categoryId, refreshSec, keepDays, keepMax, fetchFull, muted, scrape } = $state.snapshot(f);
      await api.editFeed(f.id, { title, url, categoryId, refreshSec, keepDays, keepMax, fetchFull, muted, scrape });
      app.dialog = null;
      if (url !== feed.url || JSON.stringify(scrape) !== JSON.stringify(feed.scrape)) app.refresh([f.id]);
    } catch (x) {
      error = app.describe(x);
    } finally {
      busy = false;
    }
  }
  const lastError = $derived(feed.lastError ? app.describe(JSON.parse(feed.lastError)) : "");
</script>

<Dialog title={t("editFeed")} width={520}>
  <form id="feed-form" class="stack" onsubmit={save}>
    {#if feed.errorCount}<p class="error">{t("lastError")}. {lastError}</p>{/if}
    <label class="field"><span>{t("name")}</span><input bind:value={f.title} required maxlength="300" data-autofocus /></label>
    <label class="field"><span>{t("feedUrl")}</span><input bind:value={f.url} required spellcheck="false" /></label>
    <CategoryPicker bind:value={f.categoryId} bind:name={newCategory} />
    <div class="two">
      <label class="field">
        <span>{t("interval")}</span>
        <select bind:value={f.refreshSec}>
          <option value={null}>{t("intervalDefault")}</option>
          {#each [5, 15, 30] as m (m)}<option value={m * 60}>{t("minutes", { n: m })}</option>{/each}
          {#each [1, 3, 6, 12, 24] as h (h)}<option value={h * 3600}>{t("hours", { n: h })}</option>{/each}
        </select>
      </label>
      <label class="field">
        <span>{t("keepDays")}</span>
        <select bind:value={f.keepDays}>
          <option value={null}>{t("intervalDefault")}</option>
          {#each [7, 30, 90, 180, 365, 3650] as d (d)}<option value={d}>{t("days", { n: d })}</option>{/each}
        </select>
      </label>
      <label class="field">
        <span>{t("keepMax")}</span>
        <select bind:value={f.keepMax}>
          <option value={null}>{t("intervalDefault")}</option>
          {#each [50, 200, 1000, 5000] as n (n)}<option value={n}>{t("items", { n })}</option>{/each}
        </select>
      </label>
    </div>
    <label class="check"><input type="checkbox" bind:checked={f.fetchFull} /><span>{t("fetchFull")}</span></label>
    <label class="check"><input type="checkbox" bind:checked={f.muted} /><span>{t("mutedFeed")}</span></label>
    {#if f.scrape}
      <details>
        <summary>{t("scrapeAdvanced")}</summary>
        <div class="stack">
          {#each SCRAPE_FIELDS as k (k)}
            <label class="field"><span>{t(`f_${k}`)}</span><input class="code" bind:value={f.scrape[k]} spellcheck="false" /></label>
          {/each}
        </div>
      </details>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </form>
  {#snippet footer()}
    <button class="btn" onclick={() => (app.dialog = null)}>{t("cancel")}</button>
    <button class="btn primary" form="feed-form" disabled={busy}>{t("save")}</button>
  {/snippet}
</Dialog>

<style>
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
    align-items: end;
  }
  summary {
    font-weight: 550;
    margin-bottom: 10px;
  }
</style>
