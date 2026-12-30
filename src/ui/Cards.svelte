<script lang="ts">
  import { api, type Feed, type Row } from "../lib/api";
  import { shortDate } from "../lib/format";
  import { app, t } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  let latest = $state<Record<number, Row[]>>({});
  const groups = $derived.by(() => {
    const by = new Map<number, Feed[]>();
    for (const f of app.side.feeds) by.set(f.categoryId ?? 0, [...(by.get(f.categoryId ?? 0) ?? []), f]);
    return [...app.side.categories.map((c) => ({ id: c.id, name: c.name })), { id: 0, name: t("uncategorized") }].filter((g) => by.has(g.id)).map((g) => ({ ...g, unread: by.get(g.id)!.reduce((a, f) => a + f.unread, 0) }));
  });
  const key = $derived(groups.map((g) => `${g.id}:${g.unread}`).join() + app.view);

  $effect(() => {
    void key;
    let alive = true;
    for (const g of groups) {
      api
        .entries({ categoryId: g.id, view: app.view, limit: 6 })
        .then((p) => alive && (latest[g.id] = p.entries))
        .catch((e) => app.fail(e));
    }
    return () => (alive = false);
  });

  async function open(category: number, r: Row) {
    app.scope = { type: "category", id: category };
    await app.load();
    const i = app.rows.findIndex((x) => x.id === r.id);
    if (i >= 0) app.select(i);
    else app.openEntry(r.id); // "eskiden yeniye" sıralamada ilk sayfada olmayabilir
  }
</script>

<section aria-label={t("layoutCards")}>
  <header>
    {#if !app.sidebarOpen}<button class="icon" aria-label={t("toggleSidebar")} onclick={() => app.toggleSidebar()}><Icon name="sidebar" /></button>{/if}
    <h1 class="grow">{t("all")}</h1>
    <button class="icon" aria-pressed={app.view === "unread"} aria-label={t("onlyUnread")} title={t("onlyUnread")} onclick={() => app.setView(app.view === "unread" ? "all" : "unread")}><Icon name="circle" fill={app.view === "unread"} /></button>
    <button class="icon" aria-label={t("layoutPanels")} title={t("layoutPanels")} onclick={() => app.setLayout("panels")}><Icon name="panels" /></button>
  </header>
  <div class="cols">
    {#each groups as g (g.id)}
      <div class="group">
        <h2><button onclick={() => app.go({ type: "category", id: g.id })}>{g.name}</button>{#if g.unread}<span class="hint">{g.unread.toLocaleString(app.lang)}</span>{/if}</h2>
        {#each latest[g.id] ?? [] as r (r.id)}
          <button class={["line", { read: r.isRead }]} onclick={() => open(g.id, r)}>
            <span class="title">{#if !r.isRead}<span class="drop"></span>{/if}{r.title || t("untitled")}</span>
            <span class="hint clip">{r.feedTitle}, {shortDate(r.publishedAt, app.lang)}</span>
          </button>
        {:else}
          {#if latest[g.id]}<p class="hint">{t("emptyUnread")}</p>{/if}
        {/each}
      </div>
    {/each}
  </div>
</section>

<style>
  section {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  header {
    display: flex;
    align-items: center;
    gap: 2px;
    height: 48px;
    padding: 0 12px 0 24px;
    flex: none;
  }
  h1 {
    font-size: 15px;
    font-weight: 650;
  }
  .cols {
    flex: 1;
    overflow: auto;
    columns: 300px;
    column-gap: 40px;
    padding: 4px 24px 40px;
  }
  .group {
    /* inline-block: WebKit üstteki kutunun boşluğunu sonraki sütunun başına taşımasın. */
    display: inline-block;
    width: 100%;
    padding-bottom: 28px;
  }
  h2 {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    padding-bottom: 6px;
    border-bottom: 2px solid var(--accent);
    font-size: 15px;
    font-weight: 650;
  }
  h2 button:hover {
    text-decoration: underline;
  }
  .line {
    display: grid;
    width: 100%;
    padding: 9px 0;
    border-bottom: 1px solid var(--line);
    text-align: left;
  }
  .line:hover .title {
    color: var(--accent);
  }
  .title {
    font-size: 13.5px;
    font-weight: 600;
    text-wrap: pretty;
  }
  .title .drop {
    display: inline-block;
    margin-right: 7px;
    vertical-align: 1px;
  }
  .read .title {
    font-weight: 450;
    color: var(--ink-2);
  }
  .group p {
    padding: 10px 0;
  }
</style>
