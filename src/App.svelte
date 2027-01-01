<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api } from "./lib/api";
  import { eventKey, isTyping, keyMap, type Action } from "./lib/keys";
  import { app, t } from "./lib/state.svelte";
  import AddFeed from "./ui/AddFeed.svelte";
  import Ask from "./ui/Ask.svelte";
  import Cards from "./ui/Cards.svelte";
  import EntryList from "./ui/EntryList.svelte";
  import FeedDialog from "./ui/FeedDialog.svelte";
  import Keys from "./ui/Keys.svelte";
  import Player from "./ui/Player.svelte";
  import Reader from "./ui/Reader.svelte";
  import Scraper from "./ui/Scraper.svelte";
  import Settings from "./ui/Settings.svelte";
  import Sidebar from "./ui/Sidebar.svelte";
  import Splitter from "./ui/Splitter.svelte";
  import Stats from "./ui/Stats.svelte";
  import Toasts from "./ui/Toasts.svelte";

  let list = $state<ReturnType<typeof EntryList>>();
  let reader = $state<ReturnType<typeof Reader>>();
  let player = $state<ReturnType<typeof Player>>();
  let failed = $state("");
  let narrow = $state(false);
  let dark = $state(false);
  let searching = $state(false);
  let wide = $state(innerWidth);
  $effect(() => {
    void app.scope;
    searching = false;
  });

  onMount(() => {
    const n = matchMedia("(max-width: 860px)");
    const d = matchMedia("(prefers-color-scheme: dark)");
    const sync = () => ((narrow = n.matches), (dark = d.matches));
    sync();
    n.addEventListener("change", sync);
    d.addEventListener("change", sync);
    app
      .start()
      .catch((e) => (failed = String((e as { detail?: string })?.detail ?? e)))
      .finally(() => {
        // Pencere boyanınca görünsün; ama macOS gizli pencerede kare çizmez, o yüzden zamanlayıcı da yarışır.
        let sent = false;
        const ready = () => {
          if (!sent) void api.ready();
          sent = true;
        };
        requestAnimationFrame(ready);
        setTimeout(ready, 100);
      });
    return () => {
      n.removeEventListener("change", sync);
      d.removeEventListener("change", sync);
    };
  });

  $effect(() => {
    const th = app.settings.theme;
    document.documentElement.dataset.theme = !th || th === "system" ? (dark ? "gece" : "emaye") : th;
  });
  $effect(() => {
    document.documentElement.lang = app.lang;
  });
  // Kullanıcının CSS'i <style> metni olarak eklenir; HTML olarak yorumlanmaz.
  $effect(() => {
    let s = document.getElementById("custom-css");
    if (!s) {
      s = document.createElement("style");
      s.id = "custom-css";
      document.head.append(s);
    }
    s.textContent = app.settings.customCss ?? "";
  });

  // Dar pencerede ya da okuma düzeninde liste ile makale aynı yeri paylaşır.
  const single = $derived(narrow || app.layout === "focus");
  const cards = $derived(app.layout === "cards" && app.side.feeds.length > 0 && app.scope.type === "all" && !app.query && !app.entry && !searching);
  const showList = $derived(!cards && (!single || !app.entry));
  const showReader = $derived(!cards && (!single || !!app.entry));
  // Kayıtlı genişlikler daha büyük bir pencereden kalmış olabilir; okuyucuya en az 340 piksel kalsın.
  const listWidth = $derived(Math.max(240, Math.min(app.widths.list, wide - (app.sidebarOpen ? app.widths.side : 0) - 340)));
  const sidebar = $derived(app.sidebarOpen && !(narrow && app.entry));

  const act: Record<Action, () => void> = {
    next: () => app.step(1),
    prev: () => app.step(-1),
    nextUnread: () => app.nextUnread(),
    toggleRead: () => app.entry && app.setRead([app.entry.id], !app.entry.isRead),
    star: () => app.entry && app.setStar(app.entry.id, !app.entry.isStarred),
    openLink: () => app.entry?.link && app.attempt(() => api.openExternal(app.entry!.link)),
    fullText: () => app.toggleFull(),
    label: () => (app.labelMenu = !!app.entry),
    copyLink: () => app.entry?.link && app.copy(app.entry.link),
    readAll: () => app.readAll(),
    refresh: () => app.refresh(),
    search: async () => {
      searching = true; // kategori görünümünde arama kutusu yok; listeye geç
      if (single && app.entry) app.closeEntry();
      await tick();
      list?.focusSearch();
    },
    addFeed: () => (app.dialog = { type: "add" }),
    unreadOnly: () => app.setView(app.view === "unread" ? "all" : "unread"),
    play: () => (app.playing ? player?.toggle() : app.entry?.enclosure?.mime.startsWith("audio/") && (app.playing = app.entry)),
    layoutPanels: () => app.setLayout("panels"),
    layoutCards: () => ((searching = false), app.go({ type: "all" }), app.setLayout("cards")),
    layoutFocus: () => app.setLayout("focus"),
    settings: () => (app.dialog = { type: "settings" }),
    help: () => (app.dialog = { type: "keys" }),
  };
  const map = $derived(keyMap(app.settings.keys ?? {}));

  function onkeydown(e: KeyboardEvent) {
    if (app.dialog || isTyping(e.target) || e.isComposing) return;
    if (e.key === "Escape") {
      if (app.labelMenu) app.labelMenu = false;
      else if (single && app.entry) app.closeEntry();
      return;
    }
    if (e.key === " " && app.entry && !(e.target instanceof HTMLButtonElement)) {
      e.preventDefault();
      if (!reader?.page(e.shiftKey ? -1 : 1) && !e.shiftKey) app.nextUnread();
      return;
    }
    const k = eventKey(e);
    const a = k && map.get(k);
    if (!a) return;
    // Basılı tutunca yalnızca gezinme tekrarlansın.
    if (e.repeat && a !== "next" && a !== "prev") return;
    e.preventDefault();
    act[a]();
  }
</script>

<svelte:window bind:innerWidth={wide} {onkeydown} oncontextmenu={(e) => !isTyping(e.target) && !getSelection()?.toString() && e.preventDefault()} />

{#if failed}
  <main class="fatal">
    <h1>Süzgeç</h1>
    <p>{failed}</p>
    <button class="btn" onclick={() => location.reload()}>↻</button>
  </main>
{:else if app.boot}
  <div class="shell">
    {#if sidebar}
      <Sidebar width={app.widths.side} />
      <Splitter value={app.widths.side} label={t("feeds")} onchange={(v) => app.setWidth("side", v)} />
    {/if}
    {#if cards}
      <Cards />
    {/if}
    {#if showList}
      <EntryList bind:this={list} width={single ? null : listWidth} />
    {/if}
    {#if showList && showReader}
      <Splitter value={listWidth} label={t("all")} onchange={(v) => app.setWidth("list", v)} />
    {/if}
    {#if showReader}
      <Reader bind:this={reader} back={single} />
    {/if}
  </div>
  {#if app.playing}
    {#key app.playing.id}<Player bind:this={player} entry={app.playing} />{/key}
  {/if}
{/if}

{#if app.dialog?.type === "add"}<AddFeed url={app.dialog.url} />
{:else if app.dialog?.type === "scrape"}<Scraper url={app.dialog.url} />
{:else if app.dialog?.type === "feed"}<FeedDialog feed={app.dialog.feed} />
{:else if app.dialog?.type === "settings"}<Settings tab={app.dialog.tab} />
{:else if app.dialog?.type === "stats"}<Stats />
{:else if app.dialog?.type === "keys"}<Keys />
{:else if app.dialog?.type === "confirm" || app.dialog?.type === "prompt"}
  {#key app.dialog}<Ask dialog={app.dialog} />{/key}
{/if}
{#if !app.dialog}<Toasts />{/if}

<style>
  :global(#app) {
    display: flex;
    flex-direction: column;
  }
  .shell {
    overflow: clip;
    flex: 1;
    min-height: 0;
    display: flex;
  }
  .fatal {
    margin: auto;
    display: grid;
    gap: 12px;
    justify-items: center;
    max-width: 50ch;
    text-align: center;
    user-select: text;
  }
</style>
