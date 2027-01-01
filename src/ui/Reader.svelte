<script lang="ts">
  import { api } from "../lib/api";
  import { clock, deferImages, longDate } from "../lib/format";
  import { DEFAULT_KEYS, showKey } from "../lib/keys";
  import { app, t } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";
  import Menu, { type MenuItem } from "./Menu.svelte";

  let { back }: { back: boolean } = $props();
  let box = $state<HTMLDivElement>();
  let video = $state<string | null>(null);
  let labelText = $state("");
  let labelInput = $state<HTMLInputElement>();
  let labelButton = $state<HTMLButtonElement>();

  const e = $derived(app.entry);
  const raw = $derived(e ? (app.showFull && e.fullContent !== null ? e.fullContent : e.content) : "");
  // İçerik Rust tarafında temizlendi; ayrıca CSP betik çalıştırmaz.
  const html = $derived(app.settings.loadImages ? raw : deferImages(raw, t("loadImage")));
  const key = (a: keyof typeof DEFAULT_KEYS) => showKey(app.settings.keys?.[a] ?? DEFAULT_KEYS[a], app.mac);
  const hint = $derived(t("pickEntryHint", { next: "\u0001", prev: "\u0002", help: "\u0003" }).split(/([\u0001-\u0003])/));

  $effect(() => {
    void e?.id;
    video = null;
    labelText = "";
    box?.scrollTo(0, 0);
  });
  $effect(() => {
    if (app.labelMenu) labelInput?.focus();
  });

  /** Bir ekran kaydırır; sondaysa false döner. */
  export function page(dir: 1 | -1): boolean {
    if (!box) return false;
    const before = box.scrollTop;
    box.scrollTop += dir * (box.clientHeight - 60);
    return Math.abs(box.scrollTop - before) > 4;
  }

  function onclick(ev: MouseEvent) {
    const el = ev.target as Element;
    const img = el.closest<HTMLImageElement>("img[data-deferred]");
    if (img) {
      ev.preventDefault();
      img.src = img.dataset.deferred!;
      for (const a of ["data-deferred", "role", "tabindex", "title"]) img.removeAttribute(a);
      return;
    }
    const a = el.closest("a");
    if (!a) return;
    // Uygulama penceresi asla başka bir adrese gitmez.
    ev.preventDefault();
    const href = a.getAttribute("href") ?? "";
    if (href.startsWith("#")) return;
    app.attempt(() => api.openExternal(href));
  }
  async function playVideo() {
    if (e?.videoId) await app.attempt(async () => (video = await api.playerUrl(e.videoId!)));
  }
  const open = () => e?.link && app.attempt(() => api.openExternal(e.link));

  const shareMenu = (): (MenuItem | null)[] => [
    { label: t("copyLink"), icon: "share", run: () => app.copy(e!.link) },
    null,
    ...app.settings.share.map((s, i) => ({ label: s.name, icon: "external" as const, run: () => void app.attempt(() => api.share(e!.id, i)) })),
  ];
  function addLabel() {
    const name = labelText.trim();
    if (name) app.setLabel(name, true);
    labelText = "";
  }
</script>

<main aria-label={e?.title || t("pickEntry")}>
  {#if e}
    <div class="bar" role="toolbar" aria-label={t("more")}>
      {#if back}<button class="icon" aria-label={t("back")} title={t("back")} onclick={() => app.closeEntry()}><Icon name="back" /></button>{/if}
      <button class="icon" aria-pressed={!e.isRead} aria-label={e.isRead ? t("markUnread") : t("markRead")} title="{e.isRead ? t('markUnread') : t('markRead')} ({key('toggleRead')})" onclick={() => app.setRead([e.id], !e.isRead)}><Icon name="circle" fill={!e.isRead} /></button>
      <button class="icon" aria-pressed={e.isStarred} aria-label={e.isStarred ? t("unstar") : t("star")} title="{e.isStarred ? t('unstar') : t('star')} ({key('star')})" onclick={() => app.setStar(e.id, !e.isStarred)}><Icon name="star" fill={e.isStarred} /></button>
      <button bind:this={labelButton} class="icon" aria-pressed={app.labelMenu} aria-label={t("labelEntry")} title="{t('labelEntry')} ({key('label')})" onclick={() => (app.labelMenu = !app.labelMenu)}><Icon name="tag" /></button>
      <span class="grow"></span>
      {#if e.link}
        <button class={["icon", { busy: app.fullLoading }]} aria-pressed={app.showFull && e.fullContent !== null} aria-busy={app.fullLoading} aria-label={app.showFull && e.fullContent !== null ? t("showFeedText") : t("fullText")} title="{app.showFull && e.fullContent !== null ? t('showFeedText') : t('fullText')} ({key('fullText')})" onclick={() => app.toggleFull()}><Icon name="text" /></button>
        <Menu items={shareMenu} label={t("share")} icon="share" />
        <button class="icon" aria-label={t("openInBrowser")} title="{t('openInBrowser')} ({key('openLink')})" onclick={open}><Icon name="external" /></button>
      {/if}
    </div>
    {#if app.labelMenu}
      <div class="labels">
        {#each app.side.labels as l (l.id)}
          <button class="tag" aria-pressed={e.labels.includes(l.id)} onclick={() => app.setLabel(l.name, !e.labels.includes(l.id))}>{l.name}</button>
        {/each}
        <input
          bind:this={labelInput}
          bind:value={labelText}
          placeholder={t("labelPlaceholder")}
          aria-label={t("labelPlaceholder")}
          maxlength="60"
          onkeydown={(ev) => {
            if (ev.key === "Enter") addLabel();
            if (ev.key === "Escape") {
              app.labelMenu = false;
              labelButton?.focus();
            }
          }}
        />
      </div>
    {/if}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div bind:this={box} class="scroll" tabindex="0" role="region" aria-label={e.title}>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
      <article dir="auto" class={{ serif: app.settings.readerSerif }} style:--size="{app.settings.fontSize}px" style:--measure="{app.settings.readerWidth}ch" {onclick} onkeydown={(ev) => ev.key === "Enter" && (ev.target as Element).matches("img[data-deferred]") && (ev.target as HTMLElement).click()}>
        <header>
          <h1>{#if e.link}<a href={e.link}>{e.title || t("untitled")}</a>{:else}{e.title || t("untitled")}{/if}</h1>
          <p class="by">
            <button onclick={(ev) => (ev.stopPropagation(), app.go({ type: "feed", id: e.feedId }))}>{e.feedTitle}</button>
            {#if e.author && e.author !== e.feedTitle}<span>{e.author}</span>{/if}
            <time datetime={new Date(e.publishedAt * 1000).toISOString()}>{longDate(e.publishedAt, app.lang)}</time>
          </p>
        </header>
        {#if e.videoId}
          <div class="video">
            {#if video}
              <iframe src={video} title={t("videoTitle")} allow="autoplay; encrypted-media; picture-in-picture; fullscreen" allowfullscreen></iframe>
            {:else}
              <button aria-label={t("play")} onclick={(ev) => (ev.stopPropagation(), playVideo())}>
                {#if e.image && app.settings.loadImages}<img src={e.image} alt="" referrerpolicy="no-referrer" />{/if}
                <span class="big"><Icon name="play" size={28} fill /></span>
              </button>
            {/if}
          </div>
          <p class="after"><a href={e.link}>{t("videoOpen")}</a></p>
        {:else if e.enclosure?.mime.startsWith("audio/")}
          <button class="btn episode" onclick={(ev) => (ev.stopPropagation(), (app.playing = e))}>
            <Icon name="headphones" />{e.playPos > 15 ? t("resumeAt", { time: clock(e.playPos) }) : t("playEpisode")}
            {#if e.enclosure.duration}<span class="hint">{clock(e.enclosure.duration)}</span>{/if}
          </button>
        {:else if e.enclosure?.mime.startsWith("video/")}
          <!-- svelte-ignore a11y_media_has_caption -->
          <video src={e.enclosure.url} controls preload={app.settings.loadImages ? "metadata" : "none"}></video>
        {/if}
        {#if app.fullLoading}<p class="hint" role="status">{t("fullTextLoading")}…</p>{/if}
        <!-- eslint-disable-next-line svelte/no-at-html-tags -->
        <div class="content">{@html html}</div>
        {#if e.categories.length}<p class="cats">{#each e.categories as c (c)}<button onclick={(ev) => (ev.stopPropagation(), app.go({ type: "all" }), (app.query = `#"${c.replaceAll('"', "")}"`), app.load())}>#{c}</button>{/each}</p>{/if}
      </article>
    </div>
  {:else}
    <div class="none">
      <p>{t("pickEntry")}</p>
      <p class="hint">{#each hint as h, i (i)}{#if h === "\u0001"}<kbd>{key("next")}</kbd>{:else if h === "\u0002"}<kbd>{key("prev")}</kbd>{:else if h === "\u0003"}<kbd>{key("help")}</kbd>{:else}{h}{/if}{/each}</p>
    </div>
  {/if}
</main>

<style>
  main {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 2px;
    height: 48px;
    padding: 0 12px;
    flex: none;
  }
  .busy :global(svg) {
    animation: pulse 0.7s ease-in-out infinite alternate;
  }
  @keyframes pulse {
    to {
      opacity: 0.25;
    }
  }
  .labels {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
    padding: 0 16px 10px;
  }
  .labels input {
    width: 230px;
    min-height: 28px;
  }
  .tag {
    height: 28px;
    padding: 0 10px;
    border: 1px solid var(--line);
    border-radius: 7px;
  }
  .tag[aria-pressed="true"] {
    background: var(--accent);
    border-color: var(--accent);
    color: var(--on-accent);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    outline-offset: -2px;
  }
  article {
    max-width: var(--measure);
    margin: 0 auto;
    padding: 20px 32px 96px;
    font-size: var(--size);
    line-height: 1.62;
    user-select: text;
    -webkit-user-select: text;
    cursor: auto;
    overflow-wrap: break-word;
  }
  .serif .content {
    font-family: Charter, "Iowan Old Style", "Source Serif 4", Cambria, "Noto Serif", Georgia, serif;
  }
  h1 {
    font-size: 1.62em;
    line-height: 1.2;
    font-weight: 700;
    letter-spacing: -0.015em;
    text-wrap: balance;
  }
  article h1 a {
    color: inherit;
    text-decoration: none;
  }
  article h1 a:hover {
    text-decoration: underline;
    text-decoration-thickness: 2px;
    text-underline-offset: 0.14em;
  }
  .by {
    display: flex;
    flex-wrap: wrap;
    gap: 2px 14px;
    margin: 12px 0 26px;
    font-size: 13px;
    color: var(--ink-2);
  }
  .by > * {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .by button {
    text-align: start;
    color: var(--accent);
    font-weight: 600;
  }
  .by button:hover {
    text-decoration: underline;
  }
  .episode {
    margin-bottom: 24px;
    min-height: 38px;
    font-size: 14px;
  }
  .video {
    aspect-ratio: 16 / 9;
    border-radius: 10px;
    overflow: hidden;
    background: #0b1020;
  }
  .video button,
  .video iframe,
  .video img {
    width: 100%;
    height: 100%;
    border: 0;
    display: block;
    object-fit: cover;
  }
  .video button {
    position: relative;
  }
  .big {
    position: absolute;
    inset: 0;
    margin: auto;
    display: grid;
    place-items: center;
    width: 64px;
    height: 64px;
    border-radius: 50%;
    background: var(--accent);
    color: var(--on-accent);
    transition: transform 160ms var(--ease);
  }
  .video button:hover .big {
    transform: scale(1.06);
  }
  .video button:active .big {
    transform: scale(0.97);
  }
  .after {
    margin: 8px 0 20px;
    font-size: 13px;
  }
  video {
    width: 100%;
    border-radius: 10px;
  }
  article :global(a) {
    color: var(--accent);
    text-underline-offset: 0.18em;
    text-decoration-thickness: 1px;
  }
  .content :global(:is(p, ul, ol, blockquote, pre, figure, table, dl)) {
    margin: 0 0 1.1em;
  }
  .content :global(:is(h1, h2, h3, h4)) {
    margin: 1.6em 0 0.5em;
    font-size: 1.18em;
    line-height: 1.3;
  }
  .content :global(img),
  .content :global(video) {
    max-width: 100%;
    height: auto;
    border-radius: 6px;
  }
  .content :global(img[data-deferred]) {
    display: inline-block;
    width: 100%;
    height: 72px;
    border: 1px dashed var(--ink-2);
    background: var(--hover);
  }
  .content :global(figure) {
    margin-inline: 0;
  }
  .content :global(figcaption) {
    margin-top: 6px;
    font-size: 0.82em;
    color: var(--ink-2);
  }
  .content :global(blockquote) {
    margin-inline: 1.2em;
    color: var(--ink-2);
    font-style: italic;
  }
  .content :global(pre) {
    padding: 12px 14px;
    overflow: auto;
    border-radius: 8px;
    background: var(--side);
    font-size: 0.82em;
    line-height: 1.5;
  }
  .content :global(:not(pre) > code) {
    padding: 0.1em 0.35em;
    border-radius: 4px;
    background: var(--side);
    font-size: 0.86em;
  }
  .content :global(table) {
    display: block;
    overflow-x: auto;
    border-collapse: collapse;
    font-size: 0.9em;
  }
  .content :global(:is(td, th)) {
    padding: 6px 10px;
    border: 1px solid var(--line);
    text-align: left;
  }
  .content :global(hr) {
    border: 0;
    border-top: 1px solid var(--line);
    margin: 2em 0;
  }
  .content :global(mark) {
    background: var(--mark);
    color: inherit;
  }
  .cats {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    margin-top: 32px;
    font-size: 13px;
  }
  .cats button {
    color: var(--ink-2);
  }
  .cats button:hover {
    color: var(--accent);
    text-decoration: underline;
  }
  .none {
    margin: auto;
    padding: 24px;
    display: grid;
    gap: 8px;
    text-align: center;
    font-size: 14px;
  }
  .none .hint {
    font-size: 13px;
    line-height: 1.9;
    max-width: 44ch;
  }
</style>
