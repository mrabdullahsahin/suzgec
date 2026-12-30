<script lang="ts">
  import { onMount } from "svelte";
  import { api, type Stats } from "../lib/api";
  import { bytes, shortDate } from "../lib/format";
  import { app, t } from "../lib/state.svelte";
  import Dialog from "./Dialog.svelte";
  import Icon from "./Icon.svelte";

  let s = $state<Stats | null>(null);
  onMount(() => app.attempt(async () => (s = await api.stats())));

  const peak = $derived(Math.max(1, ...(s?.daily ?? [1])));
  const hot = $derived(Math.max(1, ...(s?.heatmap.flat() ?? [1])));
  // 4 Ocak 2021 Pazartesi: gün adlarını dile göre üretmek için.
  const days = $derived(Array.from({ length: 7 }, (_, i) => new Date(2021, 0, 4 + i).toLocaleDateString(app.lang, { weekday: "short" })));
  const dayName = (i: number) => new Date(Date.now() - (29 - i) * 864e5).toLocaleDateString(app.lang, { day: "numeric", month: "short" });
  const quiet = $derived(s?.feeds.filter((f) => f.errorCount > 2 || !f.lastEntryAt || f.lastEntryAt < Date.now() / 1000 - 90 * 86400) ?? []);
  const n1 = (n: number) => n.toLocaleString(app.lang, { maximumFractionDigits: 1 });
  const go = (id: number) => ((app.dialog = null), app.setView("all"), app.go({ type: "feed", id }));
</script>

<Dialog title={t("st_title")} width={860} height="min(760px, calc(100vh - 64px))">
  {#if s}
    <div class="stack">
      <p>{t("st_total", { n: s.total })}, {t("st_unread", { n: s.unread })}. {t("st_size", { n: bytes(s.dbBytes, app.lang) })}.</p>

      <section>
        <h3>{t("st_daily")}</h3>
        <p class="hint peak">{t("items", { n: peak })}</p>
        <div class="bars" role="img" aria-label="{t('st_daily')}: {s.daily.join(', ')}">
          {#each s.daily as n, i (i)}<div title="{dayName(i)}: {t('items', { n })}"><span style:height="{(n / peak) * 100}%"></span></div>{/each}
        </div>
        <div class="axis hint"><span>{dayName(0)}</span><span>{dayName(29)}</span></div>
      </section>

      <section>
        <h3>{t("st_when")}</h3>
        <p class="hint">{t("st_whenHint")}</p>
        <table class="heat">
          <thead><tr><td></td>{#each { length: 24 } as _, h (h)}<th scope="col">{h % 3 === 0 ? String(h).padStart(2, "0") : ""}</th>{/each}</tr></thead>
          <tbody>
            {#each s.heatmap as row, d (d)}
              <tr><th scope="row">{days[d]}</th>
                {#each row as n, h (h)}<td title={t("st_cell", { day: days[d], hour: String(h).padStart(2, "0"), n })} style:--v="{n ? 12 + (n / hot) * 88 : 0}%"><span class="sr">{n}</span></td>{/each}
              </tr>
            {/each}
          </tbody>
        </table>
      </section>

      {#if quiet.length}
        <section>
          <h3>{t("st_quiet")}</h3>
          <p class="hint">{t("st_quietHint")}</p>
          <ul>{#each quiet as f (f.feedId)}<li><button class="link" onclick={() => go(f.feedId)}>{f.title}</button>{#if f.errorCount && f.lastError}<span class="error clip"><Icon name="warn" size={14} /> {app.describe(JSON.parse(f.lastError))}</span>{:else}<span class="hint">{f.lastEntryAt ? shortDate(f.lastEntryAt, app.lang) : t("st_never")}</span>{/if}</li>{/each}</ul>
        </section>
      {/if}

      <section>
        <h3>{t("st_feeds")}</h3>
        <table class="list">
          <thead><tr><th scope="col">{t("name")}</th><th scope="col">{t("st_perWeek")}</th><th scope="col">{t("st_read")}</th><th scope="col">{t("st_last")}</th></tr></thead>
          <tbody>
            {#each s.feeds as f (f.feedId)}
              <tr><td><button class="link clip" onclick={() => go(f.feedId)}>{f.title}</button></td><td>{n1(f.perWeek)}</td><td>{f.total ? (f.readRatio).toLocaleString(app.lang, { style: "percent" }) : "–"}</td><td>{f.lastEntryAt ? shortDate(f.lastEntryAt, app.lang) : t("st_never")}</td></tr>
            {/each}
          </tbody>
        </table>
      </section>
    </div>
  {:else}<p class="hint" role="status">{t("loading")}</p>{/if}
</Dialog>

<style>
  .stack {
    gap: 28px;
  }
  h3 {
    font-size: 14px;
    font-weight: 650;
  }
  .bars {
    display: flex;
    align-items: flex-end;
    gap: 3px;
    height: 110px;
    margin-top: 2px;
    border-top: 1px dashed var(--line);
    border-bottom: 1px solid var(--line);
  }
  .bars div {
    flex: 1;
    height: 100%;
    display: flex;
    align-items: flex-end;
  }
  .bars span {
    width: 100%;
    background: var(--accent);
    border-radius: 3px 3px 0 0;
  }
  .bars div:hover span {
    background: var(--drop);
  }
  .peak {
    margin-top: 10px;
  }
  .axis {
    display: flex;
    justify-content: space-between;
    margin-top: 4px;
  }
  .heat {
    width: 100%;
    margin-top: 8px;
    border-spacing: 2px;
    table-layout: fixed;
  }
  .heat th {
    font-weight: 400;
    font-size: 11px;
    color: var(--ink-2);
    text-align: left;
    white-space: nowrap;
  }
  .heat thead td,
  .heat tbody th {
    width: 38px;
  }
  .heat tbody td {
    height: 20px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--accent) var(--v), var(--hover));
  }
  ul {
    margin: 10px 0 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 5px 0;
  }
  .link {
    font-weight: 550;
    max-width: 360px;
    text-align: left;
  }
  .link:hover {
    color: var(--accent);
    text-decoration: underline;
  }
  .list {
    width: 100%;
    margin-top: 8px;
    border-collapse: collapse;
    font-variant-numeric: tabular-nums;
  }
  .list :is(td, th) {
    padding: 6px 0 6px 16px;
    border-bottom: 1px solid var(--line);
    text-align: right;
  }
  .list th {
    font-weight: 550;
    color: var(--ink-2);
  }
  .list :is(td, th):first-child {
    text-align: left;
    padding-left: 0;
  }
</style>
