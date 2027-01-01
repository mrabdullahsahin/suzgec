<script lang="ts">
  import { api, type Feed } from "../lib/api";
  import { app, t, type Scope } from "../lib/state.svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import Menu, { type MenuItem } from "./Menu.svelte";

  let { width }: { width: number } = $props();
  let closed = $state<Record<string, boolean>>({});
  let over = $state<number | null | undefined>(undefined);
  let dragging: Feed | null = null;

  const groups = $derived.by(() => {
    const by = new Map<number, Feed[]>();
    for (const f of app.side.feeds) by.set(f.categoryId ?? 0, [...(by.get(f.categoryId ?? 0) ?? []), f]);
    const cats = app.side.categories.map((c) => ({ id: c.id, name: c.name, feeds: by.get(c.id) ?? [] }));
    const rest = by.get(0) ?? [];
    return rest.length && cats.length ? [...cats, { id: 0, name: t("uncategorized"), feeds: rest }] : rest.length ? [{ id: 0, name: "", feeds: rest }] : cats;
  });
  const sum = (f: Feed[]) => f.reduce((a, x) => a + x.unread, 0);
  const active = (s: Scope) => app.scope.type === s.type && ("id" in s ? "id" in app.scope && app.scope.id === s.id : true);
  const num = (n: number) => n.toLocaleString(app.lang);

  const confirm = (text: string, run: () => Promise<void>) => (app.dialog = { type: "confirm", text, action: t("delete"), run });

  const feedMenu = (f: Feed) => (): (MenuItem | null)[] => [
    { label: t("refresh"), icon: "refresh", run: () => app.refresh([f.id]) },
    { label: t("edit"), icon: "gear", run: () => (app.dialog = { type: "feed", feed: f }) },
    f.siteUrl ? { label: t("openSite"), icon: "external", run: () => app.attempt(() => api.openExternal(f.siteUrl)) } : null,
    { label: t("copyFeedUrl"), icon: "feed", run: () => app.copy(f.url) },
    null,
    { label: t("deleteFeed"), icon: "close", danger: true, run: () => confirm(t("deleteFeedAsk", { name: f.title }), () => api.deleteFeed(f.id)) },
  ];
  const catMenu = (id: number, name: string, feeds: Feed[]) => (): (MenuItem | null)[] => [
    { label: t("refresh"), icon: "refresh", run: () => app.refresh(feeds.map((f) => f.id)) },
    { label: t("rename"), icon: "text", run: () => (app.dialog = { type: "prompt", title: t("rename"), label: t("name"), value: name, run: async (v) => void (await api.saveCategory(id, v)) }) },
    null,
    { label: t("delete"), icon: "close", danger: true, run: () => confirm(t("deleteCategoryAsk", { name }), () => api.deleteCategory(id)) },
  ];
  const labelMenu = (id: number, name: string) => (): (MenuItem | null)[] => [
    { label: t("rename"), icon: "text", run: () => (app.dialog = { type: "prompt", title: t("rename"), label: t("name"), value: name, run: (v) => api.renameLabel(id, v) }) },
    { label: t("delete"), icon: "close", danger: true, run: () => confirm(t("deleteLabelAsk", { name }), () => api.deleteLabel(id)) },
  ];
  const queryMenu = (q: { id: number; name: string; query: string }) => (): (MenuItem | null)[] => {
    const out = (f: "rss" | "html") => app.attempt(async () => (await api.exportEntries(f, q.name, { query: q.query })) && app.toast(t("exported")));
    const s = app.settings;
    return [
      { label: t("edit"), icon: "search", run: () => (app.go({ type: "all" }), (app.query = q.query), (app.editing = { id: q.id, name: q.name }), app.load()) },
      { label: t("rename"), icon: "text", run: () => (app.dialog = { type: "prompt", title: t("rename"), label: t("name"), value: q.name, run: async (v) => void (await api.saveSearch(q.id, v, q.query)) }) },
      null,
      { label: t("exportRss"), icon: "feed", run: () => out("rss") },
      { label: t("exportHtml"), icon: "external", run: () => out("html") },
      ...(s.feedServer ? [{ label: t("copyServerUrl"), icon: "share" as const, run: () => app.copy(`http://127.0.0.1:${s.feedServerPort}/feed/${s.feedServerKey}/${q.id}.xml`) }] : []),
      null,
      { label: t("delete"), icon: "close", danger: true, run: () => confirm(t("deleteSearchAsk", { name: q.name }), () => api.deleteSearch(q.id)) },
    ];
  };

  /** Sağ tık, satırın menü düğmesiyle aynı menüyü açar. */
  const context = (e: MouseEvent & { currentTarget: HTMLElement }) => {
    e.preventDefault();
    e.currentTarget.querySelector<HTMLElement>(".tools button")?.click();
  };

  function drop(id: number) {
    over = undefined;
    const f = dragging;
    dragging = null;
    if (f && (f.categoryId ?? 0) !== id) app.attempt(() => api.moveFeed(f.id, id || null));
  }
</script>

{#snippet item(scope: Scope, icon: IconName, name: string, count: number, menu?: () => (MenuItem | null)[])}
  <div class={["item", { active: active(scope) }]} oncontextmenu={context} role="presentation">
    <button class="main" aria-current={active(scope) ? "page" : undefined} onclick={() => app.go(scope)}>
      <Icon name={icon} size={16} /><span class="clip grow">{name}</span>
      {#if count}<span class="count">{num(count)}</span>{/if}
    </button>
    {#if menu}<span class="tools"><Menu items={menu} label={`${t("more")}: ${name}`} /></span>{/if}
  </div>
{/snippet}

{#snippet feedItem(f: Feed)}
  <div
    class={["item", { active: active({ type: "feed", id: f.id }) }]}
   
    role="listitem"
    oncontextmenu={context}
    draggable="true"
    ondragstart={(e) => {
      dragging = f;
      e.dataTransfer!.effectAllowed = "move";
      e.dataTransfer!.setData("text/plain", f.title);
    }}
    ondragend={() => ((dragging = null), (over = undefined))}
  >
    <button class="main" aria-current={active({ type: "feed", id: f.id }) ? "page" : undefined} onclick={() => app.go({ type: "feed", id: f.id })}>
      {#if f.icon}<img src={f.icon} alt="" width="16" height="16" />{:else}<Icon name="feed" size={16} />{/if}
      <span class={["clip grow", { quiet: !f.unread }]} dir="auto">{f.title}</span>
      {#if f.errorCount > 0}<span class="error" title="{t('lastError')}: {f.lastError ? app.describe(JSON.parse(f.lastError)) : ''}"><Icon name="warn" size={15} /><span class="sr">{t("lastError")}</span></span>{/if}
      {#if f.unread}<span class="count">{num(f.unread)}</span>{/if}
    </button>
    <span class="tools"><Menu items={feedMenu(f)} label={`${t("more")}: ${f.title}`} /></span>
  </div>
{/snippet}

<nav style:width="{width}px" aria-label={t("feeds")}>
  <div class="top">
    <svg class="mark" viewBox="230 194 564 674" width="20" height="24" aria-hidden="true">
      <path d="M302 392V466A210 210 0 0 0 722 466V392" fill="none" stroke="var(--accent)" stroke-width="116" stroke-linecap="round" />
      <g fill="var(--side)"><circle cx="684" cy="586.5" r="20" /><circle cx="609.700" cy="652" r="20" /><circle cx="512" cy="676" r="20" /><circle cx="414.300" cy="652" r="20" /><circle cx="340" cy="586.5" r="20" /></g>
      <g fill="var(--accent)"><circle cx="412" cy="258" r="50" /><circle cx="612" cy="258" r="50" /></g>
      <circle cx="512" cy="812" r="42" fill="var(--drop)" />
    </svg>
    <span class="grow clip profile">{app.boot!.profiles.length > 1 ? app.boot!.profiles.find((p) => p.id === app.boot!.activeProfile)?.name : "Süzgeç"}</span>
    <button class="icon" aria-label={t("toggleSidebar")} title={t("toggleSidebar")} onclick={() => app.toggleSidebar()}><Icon name="sidebar" /></button>
    <button class="icon" aria-label={t("addFeed")} title={t("addFeed")} onclick={() => (app.dialog = { type: "add" })}><Icon name="plus" /></button>
  </div>

  <div class="scroll">
    {@render item({ type: "all" }, "all", t("all"), app.side.unread)}
    {@render item({ type: "starred" }, "star", t("starred"), app.side.starred)}

    {#if app.side.queries.length}
      <h2>{t("searches")}</h2>
      {#each app.side.queries as q (q.id)}
        {@render item({ type: "query", id: q.id }, "search", q.name, q.unread, queryMenu(q))}
      {/each}
    {/if}

    {#if groups.length}<h2>{t("feeds")}</h2>{/if}
    {#each groups as g (g.id)}
      <div
        class={["group", { over: over === g.id }]}
       
        role="list"
        aria-label={g.name || t("feeds")}
        ondragover={(e) => {
          if (!dragging) return;
          e.preventDefault();
          over = g.id;
        }}
        ondragleave={() => (over = undefined)}
        ondrop={(e) => (e.preventDefault(), drop(g.id))}
      >
        {#if g.name}
          <div class={["item", { active: active({ type: "category", id: g.id }) }]} oncontextmenu={context} role="presentation">
            <button class={["fold", { open: !closed[g.id] }]} aria-expanded={!closed[g.id]} aria-label={g.name} onclick={() => (closed[g.id] = !closed[g.id])}><Icon name="chevron" size={14} /></button>
            <button class="main cat" onclick={() => app.go({ type: "category", id: g.id })}>
              <span class="clip grow">{g.name}</span>
              {#if sum(g.feeds)}<span class="count">{num(sum(g.feeds))}</span>{/if}
            </button>
            {#if g.id}<span class="tools"><Menu items={catMenu(g.id, g.name, g.feeds)} label={`${t("more")}: ${g.name}`} /></span>{/if}
          </div>
        {/if}
        {#if !closed[g.id]}
          <div class={{ nested: !!g.name }}>{#each g.feeds as f (f.id)}{@render feedItem(f)}{/each}</div>
        {/if}
      </div>
    {/each}

    {#if app.side.labels.length}
      <h2>{t("labels")}</h2>
      {#each app.side.labels as l (l.id)}
        {@render item({ type: "label", id: l.id }, "tag", l.name, l.count, labelMenu(l.id, l.name))}
      {/each}
    {/if}
  </div>

  <div class="foot">
    <button class={["icon", { spin: !!app.progress }]} aria-label={t("refresh")} title={t("refresh")} disabled={!!app.progress} onclick={() => app.refresh()}><Icon name="refresh" /></button>
    <span class="grow hint clip" role="status">{app.progress ? t("refreshing", app.progress) : ""}</span>
    <button class="icon" aria-label={t("stats")} title={t("stats")} onclick={() => (app.dialog = { type: "stats" })}><Icon name="chart" /></button>
    <button class="icon" aria-label={t("settings")} title={t("settings")} onclick={() => (app.dialog = { type: "settings" })}><Icon name="gear" /></button>
  </div>
</nav>

<style>
  nav {
    display: flex;
    flex-direction: column;
    flex: none;
    background: var(--side);
    min-height: 0;
  }
  .top,
  .foot {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 8px 8px 14px;
    height: 48px;
    flex: none;
  }
  .foot {
    padding-left: 8px;
    gap: 2px;
    height: 44px;
  }
  .profile {
    font-weight: 650;
    font-size: 14px;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 2px 8px 16px;
  }
  h2 {
    margin: 18px 8px 5px;
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-2);
  }
  .item {
    position: relative;
    display: flex;
    align-items: center;
    border-radius: 7px;
  }
  .main {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    min-width: 0;
    height: 29px;
    padding: 0 8px;
    border-radius: 7px;
    text-align: left;
  }
  .main :global(svg) {
    flex: none;
    color: var(--ink-2);
  }
  .main .error :global(svg) {
    color: var(--bad);
  }
  .error {
    display: grid;
  }
  .cat {
    font-weight: 600;
    padding-left: 2px;
  }
  .nested {
    padding-left: 16px;
  }
  .item:hover {
    background: var(--hover);
  }
  .item.active {
    background: var(--select);
  }
  .quiet {
    color: var(--ink-2);
  }
  .count {
    font-variant-numeric: tabular-nums;
    font-size: 12px;
    color: var(--ink-2);
  }
  img {
    flex: none;
    border-radius: 3px;
    object-fit: contain;
  }
  .fold {
    display: grid;
    place-items: center;
    width: 22px;
    height: 29px;
    color: var(--ink-2);
    border-radius: 5px;
  }
  .fold :global(svg) {
    transition: transform 140ms var(--ease);
  }
  .fold.open :global(svg) {
    transform: rotate(90deg);
  }
  .tools {
    display: none;
  }
  .item:hover .tools,
  .item:focus-within .tools,
  .tools:has(:global([aria-expanded="true"])) {
    display: block;
  }
  .tools :global(.icon) {
    width: 26px;
    height: 26px;
  }
  .group {
    border-radius: 8px;
  }
  .group.over {
    box-shadow: inset 0 0 0 1.5px var(--accent);
  }
  .spin :global(svg) {
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
