<script lang="ts">
  import { tick, untrack } from "svelte";
  import { api, type Row } from "../lib/api";
  import { shortDate } from "../lib/format";
  import { app, t } from "../lib/state.svelte";
  import { reveal, slice } from "../lib/virtual";
  import Icon from "./Icon.svelte";
  import Menu, { type MenuItem } from "./Menu.svelte";

  let { width }: { width: number | null } = $props();
  const ROW = 88;

  let box = $state<HTMLDivElement>();
  let input: HTMLInputElement;
  let top = $state(untrack(() => app.listTop));
  let height = $state(600);
  let help = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let passed = 0;

  const win = $derived(slice(app.rows.length, ROW, top, height));
  const visible = $derived(app.rows.slice(win.start, win.end).map((r, i) => ({ r, n: win.start + i })));

  export function focusSearch() {
    input.focus();
    input.select();
  }

  // Klavyeyle seçilen satır her zaman görünür kalsın; animasyon yok.
  $effect(() => {
    const i = app.index;
    if (i < 0) return;
    untrack(() => {
      if (!box) return;
      const hadFocus = box.contains(document.activeElement) || document.activeElement === document.body;
      box.scrollTop = reveal(i, ROW, box.scrollTop, box.clientHeight);
      top = app.listTop = box.scrollTop;
      if (hadFocus) tick().then(() => box?.querySelector<HTMLElement>(`[data-n="${i}"]`)?.focus({ preventScroll: true }));
    });
  });
  // Yeni liste başa döner; liste yeniden kurulduysa (dar pencerede "geri") kaldığı yerden sürer.
  $effect(() => {
    void app.listEpoch;
    if (!box) return;
    box.scrollTop = app.listTop;
    top = box.scrollTop;
    passed = Math.floor(top / ROW);
  });

  function onscroll() {
    top = app.listTop = box!.scrollTop;
    if (top + height > win.total - ROW * 15) app.loadMore();
    if (app.settings.markReadOnScroll) {
      const first = Math.floor(top / ROW);
      if (first > passed) {
        const ids = app.rows.slice(passed, first).filter((r) => !r.isRead).map((r) => r.id);
        if (ids.length) app.setRead(ids, true);
      }
      passed = Math.max(first, 0);
    }
  }

  /** Odak listedeyken ok tuşları da çalışır; odak seçimle birlikte taşınır. */
  function rowKey(e: KeyboardEvent, n: number) {
    const to = { ArrowDown: n + 1, ArrowUp: n - 1, Home: 0, End: app.rows.length - 1, Enter: n }[e.key];
    if (to === undefined || to < 0 || to >= app.rows.length) return;
    e.preventDefault();
    e.stopPropagation();
    app.select(to);
  }

  function oninput() {
    clearTimeout(timer);
    timer = setTimeout(() => app.load(), 220);
  }
  function clear() {
    app.query = "";
    app.editing = null;
    app.load();
    input.focus();
  }
  async function saveSearch() {
    const q = app.scopedQuery;
    const old = app.editing;
    if (old) {
      await app.attempt(async () => {
        await api.saveSearch(old.id, old.name, app.query.trim());
        app.side = await api.sidebar();
        app.go({ type: "query", id: old.id });
      });
      return;
    }
    app.dialog = {
      type: "prompt",
      title: t("saveSearch"),
      label: t("saveSearchName"),
      value: "",
      run: async (name) => {
        const id = await api.saveSearch(0, name, q);
        app.side = await api.sidebar();
        app.go({ type: "query", id });
      },
    };
  }

  const EXAMPLES = [
    ["rust \"yapay zeka\"", "help_free"],
    ["intitle: intext: author: inurl:", "help_title"],
    ["pubdate:2026-03 · date:P1W", "help_date"],
    ["#bilim · label:okunacak", "help_tag"],
    ["(rust OR go) -reklam", "help_bool"],
    ["intitle:/^duyuru/i", "help_regex"],
    ["is:unread", "help_is"],
    ["search:sabah", "help_saved"],
  ] as const;

  const menu = (): (MenuItem | null)[] => {
    const out = (f: "rss" | "html") => app.attempt(async () => (await api.exportEntries(f, app.title, { ...app.filter, view: app.filter.view })) && app.toast(t("exported")));
    return [
      { label: t("layoutPanels"), checked: app.layout === "panels", run: () => app.setLayout("panels") },
      { label: t("layoutCards"), checked: app.layout === "cards", run: () => (app.closeEntry(), app.go({ type: "all" }), app.setLayout("cards")) },
      { label: t("layoutFocus"), checked: app.layout === "focus", run: () => app.setLayout("focus") },
      null,
      { label: t("oldestFirst"), checked: app.settings.sortOldest, run: () => app.saveSettings({ sortOldest: !app.settings.sortOldest }) },
      null,
      { label: t("exportRss"), icon: "feed", run: () => out("rss") },
      { label: t("exportHtml"), icon: "external", run: () => out("html") },
    ];
  };
  const label = (r: Row) => app.side.labels.filter((l) => r.labels.includes(l.id));
</script>

<section style:width={width ? `${width}px` : undefined} class={{ fluid: !width }} aria-label={app.title}>
  <header>
    {#if !app.sidebarOpen}<button class="icon" aria-label={t("toggleSidebar")} title={t("toggleSidebar")} onclick={() => app.toggleSidebar()}><Icon name="sidebar" /></button>{/if}
    <h1 class="clip grow">{app.title}</h1>
    {#if app.scope.type !== "starred"}
      <button class="icon" aria-pressed={app.view === "unread"} aria-label={t("onlyUnread")} title={app.view === "unread" ? t("showAll") : t("onlyUnread")} onclick={() => app.setView(app.view === "unread" ? "all" : "unread")}><Icon name="circle" fill={app.view === "unread"} /></button>
    {/if}
    <button class="icon" aria-label={t("readAll")} title={t("readAll")} onclick={() => app.readAll()}><Icon name="checks" /></button>
    <Menu items={menu} label={t("more")} />
  </header>

  <div class="search">
    <Icon name="search" size={15} />
    <input
      bind:this={input}
      bind:value={app.query}
      type="text"
      role="searchbox"
      placeholder={t("search")}
      aria-label={t("search")}
      aria-invalid={!!app.queryError}
      aria-describedby="query-error"
      spellcheck="false"
      autocomplete="off"
      {oninput}
      onkeydown={(e) => {
        if (e.key === "Escape") {
          e.stopPropagation();
          if (app.query) clear();
          else input.blur();
        } else if (e.key === "Enter") {
          clearTimeout(timer);
          app.load().then((ok) => {
            if (!ok || !app.rows.length) return;
            input.blur();
            app.select(0);
          });
        }
      }}
    />
    {#if app.query}
      <button class="icon" aria-label={app.editing ? `${t("save")}: ${app.editing.name}` : t("saveSearch")} title={app.editing ? `${t("save")}: ${app.editing.name}` : t("saveSearch")} disabled={!!app.queryError || !app.query.trim()} onclick={saveSearch}><Icon name={app.editing ? "check" : "plus"} size={16} /></button>
      <button class="icon" aria-label={t("clearSearch")} title={t("clearSearch")} onclick={clear}><Icon name="close" size={15} /></button>
    {:else}
      <button class="icon" aria-expanded={help} aria-label={t("searchHelp")} title={t("searchHelp")} onclick={() => (help = !help)}><Icon name="question" size={16} /></button>
    {/if}
  </div>
  <p id="query-error" class="error qerr" role="status">{app.queryError ?? ""}</p>

  {#if help && !app.query}
    <dl class="help">
      {#each EXAMPLES as [code, key] (key)}
        <dt class="code">{code}</dt>
        <dd>{t(key)}</dd>
      {/each}
    </dl>
  {/if}

  {#if app.arrivals > 0}
    <button class="btn arrivals" onclick={() => app.load()}>{t("newItems", { n: app.arrivals })}</button>
  {/if}

  {#if app.loading && !app.rows.length}
    <div class="skeleton" aria-label={t("loading")} role="status">{#each { length: 7 } as _, i (i)}<div></div>{/each}</div>
  {:else if !app.rows.length}
    <div class="empty">
      {#if !app.side.feeds.length}
        <h2>{t("welcome")}</h2>
        <p>{t("welcomeHint")}</p>
        <div class="row">
          <button class="btn primary" onclick={() => (app.dialog = { type: "add" })}>{t("addFeed")}</button>
          <button class="btn" onclick={() => app.dialog = { type: "settings", tab: "data" }}>{t("importOpml")}</button>
        </div>
      {:else if app.query || app.scope.type === "query"}
        <h2>{t("emptySearch")}</h2>
        <p>{t("emptySearchHint")}</p>
        {#if app.view === "unread"}<button class="btn" onclick={() => app.setView("all")}>{t("showAll")}</button>{/if}
      {:else if app.view === "unread" && app.scope.type !== "starred"}
        <h2>{t("emptyUnread")}</h2>
        <p>{t("emptyUnreadHint")}</p>
        <button class="btn" onclick={() => app.setView("all")}>{t("showAll")}</button>
      {:else}
        <h2>{t("emptyScope")}</h2>
      {/if}
    </div>
  {:else}
    <div bind:this={box} bind:clientHeight={height} class="scroll" {onscroll} role="listbox" aria-label={app.title} aria-busy={app.loading} tabindex="-1">
      <div style:height="{win.total}px">
        <div style:transform="translateY({win.offset}px)">
          {#each visible as { r, n } (r.id)}
            <div
              data-n={n}
              class={["entry", { read: r.isRead, selected: n === app.index }]}
             
              role="option"
              aria-selected={n === app.index}
              aria-posinset={n + 1}
              aria-setsize={app.next ? -1 : app.rows.length}
              tabindex={n === app.index || (app.index < 0 && n === 0) ? 0 : -1}
              onclick={() => app.select(n)}
              onauxclick={(e) => e.button === 1 && r.link && app.attempt(() => api.openExternal(r.link))}
              onkeydown={(e) => rowKey(e, n)}
            >
              <div class="meta">
                {#if !r.isRead}<span class="drop"><span class="sr">{t("unread")}</span></span>{/if}
                <span class="clip" dir="auto">{r.feedTitle}</span>
                {#if r.hasAudio}<Icon name="headphones" size={13} />{:else if r.videoId}<Icon name="play" size={12} />{/if}
                <span class="grow"></span>
                {#if r.isStarred}<span class="fav"><Icon name="star" size={13} fill /><span class="sr">{t("starred")}</span></span>{/if}
                <time datetime={new Date(r.publishedAt * 1000).toISOString()}>{shortDate(r.publishedAt, app.lang)}</time>
              </div>
              <div class="cols">
                <div class="grow">
                  <h3 dir="auto">{r.title || t("untitled")}</h3>
                  <p class="clip">{#each label(r) as l (l.id)}<span class="label">{l.name}</span>{/each}{r.excerpt}</p>
                </div>
                {#if r.image && app.settings.loadImages}<img src={r.image} alt="" loading="lazy" referrerpolicy="no-referrer" onerror={(e) => ((e.currentTarget as HTMLElement).hidden = true)} />{/if}
              </div>
            </div>
          {/each}
        </div>
      </div>
    </div>
  {/if}
</section>

<style>
  section {
    display: flex;
    flex-direction: column;
    flex: none;
    min-width: 0;
    min-height: 0;
  }
  .fluid {
    flex: 1;
  }
  header {
    display: flex;
    align-items: center;
    gap: 2px;
    height: 48px;
    padding: 0 8px 0 16px;
    flex: none;
  }
  h1 {
    font-size: 15px;
    font-weight: 650;
  }
  .search {
    position: relative;
    display: flex;
    align-items: center;
    margin: 0 12px;
  }
  .search > :global(svg) {
    position: absolute;
    left: 10px;
    color: var(--ink-2);
    pointer-events: none;
  }
  .search input {
    padding-left: 31px;
    padding-right: 66px;
  }
  .search .icon {
    position: absolute;
    right: 2px;
    width: 28px;
    height: 28px;
  }
  .search .icon:nth-last-child(2) {
    right: 31px;
  }
  .qerr {
    min-height: 10px;
    margin: 2px 14px 0;
    font-size: 12px;
  }
  .help {
    margin: 4px 14px 12px;
    display: grid;
    gap: 2px;
  }
  .help dd {
    margin: 0 0 7px;
    color: var(--ink-2);
    font-size: 12px;
  }
  .arrivals {
    margin: 0 12px 8px;
    color: var(--accent);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    overflow-anchor: none;
    outline: none;
  }
  .entry {
    height: 88px;
    padding: 10px 16px 0;
    border-top: 1px solid var(--line);
    outline-offset: -3px;
    contain: strict;
  }
  .entry:hover {
    background: var(--hover);
  }
  .entry.selected {
    background: var(--select);
  }
  .meta {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--ink-2);
    height: 17px;
  }
  .meta :global(svg) {
    flex: none;
  }
  time {
    flex: none;
    font-variant-numeric: tabular-nums;
  }
  .fav {
    display: grid;
    color: var(--accent);
  }
  .cols {
    display: flex;
    gap: 10px;
    margin-top: 2px;
  }
  h3 {
    font-size: 13.5px;
    line-height: 1.3;
    font-weight: 620;
    height: 1.3em;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .read h3 {
    font-weight: 450;
    color: var(--ink-2);
  }
  .entry p {
    margin-top: 2px;
    color: var(--ink-2);
  }
  .fluid .cols > .grow {
    max-width: 100ch;
  }
  .label {
    display: inline-block;
    margin-right: 6px;
    padding: 0 6px;
    border: 1px solid var(--line);
    border-radius: 5px;
    font-size: 11.5px;
    color: var(--ink);
  }
  .entry img {
    width: 62px;
    height: 42px;
    margin-top: 1px;
    border-radius: 5px;
    object-fit: cover;
    flex: none;
    background: var(--hover);
  }
  .empty {
    margin: auto;
    padding: 24px;
    max-width: 40ch;
    display: grid;
    gap: 10px;
    justify-items: center;
    text-align: center;
    text-wrap: balance;
  }
  .empty h2 {
    font-size: 15px;
    font-weight: 650;
  }
  .empty p {
    color: var(--ink-2);
  }
  .empty .row {
    margin-top: 6px;
    flex-wrap: wrap;
    justify-content: center;
  }
  .skeleton div {
    height: 88px;
    border-top: 1px solid var(--line);
    background:
      linear-gradient(var(--hover) 0 0) 16px 14px / 30% 10px no-repeat,
      linear-gradient(var(--hover) 0 0) 16px 36px / 80% 12px no-repeat,
      linear-gradient(var(--hover) 0 0) 16px 58px / 60% 10px no-repeat;
  }
</style>
