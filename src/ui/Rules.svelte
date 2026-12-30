<script lang="ts">
  import { onMount } from "svelte";
  import { api, type Rule } from "../lib/api";
  import { app, t } from "../lib/state.svelte";

  let rules = $state<Rule[]>([]);
  let edit = $state<(Rule & { labelText: string }) | null>(null);
  let matches = $state<number | null>(null);
  let queryError = $state("");
  let error = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;

  const load = async () => (rules = await api.rules());
  onMount(() => void app.attempt(load));

  function open(r?: Rule) {
    const x = r ? ($state.snapshot(r) as Rule) : { id: 0, name: "", query: "", enabled: true, actions: { markRead: false, star: false, notify: false, labels: [] } };
    edit = { ...x, labelText: x.actions.labels.join(", ") };
    error = "";
    check();
  }
  function check() {
    clearTimeout(timer);
    matches = null;
    queryError = "";
    const q = edit?.query.trim();
    if (!q) return;
    timer = setTimeout(async () => {
      const n = ++seq;
      try {
        const c = await api.count({ query: q });
        if (n === seq) matches = c;
      } catch (e) {
        if (n === seq) queryError = app.describe(e);
      }
    }, 250);
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    const r = edit!;
    const labels = r.labelText.split(",").map((s) => s.trim()).filter(Boolean);
    const a = r.actions;
    if (!a.markRead && !a.star && !a.notify && !labels.length) return void (error = t("ruleNoAction"));
    try {
      await api.saveRule({ id: r.id, name: r.name.trim() || r.query.trim(), query: r.query, enabled: r.enabled, actions: { markRead: a.markRead, star: a.star, notify: a.notify, labels } });
      edit = null;
      await load();
    } catch (x) {
      error = app.describe(x);
    }
  }
  const summary = (r: Rule) =>
    [r.actions.markRead && t("ruleRead"), r.actions.star && t("ruleStar"), r.actions.notify && t("ruleNotify"), r.actions.labels.length && `${t("ruleLabels")}: ${r.actions.labels.join(", ")}`].filter(Boolean).join("; ");
</script>

{#if edit}
  <form class="stack" onsubmit={save}>
    <label class="field"><span>{t("ruleQuery")}</span><input class="code" bind:value={edit.query} oninput={check} required spellcheck="false" aria-invalid={!!queryError} /></label>
    <p class={queryError ? "error" : "hint"} role="status">{queryError || (matches === null ? "" : t("ruleMatches", { n: matches }))}</p>
    <fieldset>
      <legend class="legend">{t("ruleThen")}</legend>
      <label class="check"><input type="checkbox" bind:checked={edit.actions.markRead} /><span>{t("ruleRead")}</span></label>
      <label class="check"><input type="checkbox" bind:checked={edit.actions.star} /><span>{t("ruleStar")}</span></label>
      <label class="check"><input type="checkbox" bind:checked={edit.actions.notify} /><span>{t("ruleNotify")}</span></label>
    </fieldset>
    <label class="field"><span>{t("ruleLabels")}</span><input bind:value={edit.labelText} placeholder={t("ruleLabelsHint")} /></label>
    <label class="field"><span>{t("name")}</span><input bind:value={edit.name} maxlength="120" placeholder={edit.query} /></label>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row"><button class="btn primary" disabled={!!queryError}>{t("save")}</button><button type="button" class="btn" onclick={() => (edit = null)}>{t("cancel")}</button></div>
  </form>
{:else}
  <p class="hint">{t("ruleHint")}</p>
  {#each rules as r (r.id)}
    <div class="rule">
      <input type="checkbox" checked={r.enabled} aria-label="{t('ruleEnabled')}: {r.name}" onchange={(e) => app.attempt(async () => (await api.saveRule({ ...($state.snapshot(r) as Rule), enabled: e.currentTarget.checked }), await load()))} />
      <div class="grow">
        <p class="legend clip">{r.name}</p>
        {#if r.name !== r.query}<p class="code clip">{r.query}</p>{/if}
        <p class="hint">{summary(r)}</p>
        <div class="row">
          <button class="btn" onclick={() => open(r)}>{t("edit")}</button>
          <button class="btn" onclick={() => app.attempt(async () => (app.toast(t("ruleRan", { n: await api.runRule(r.id) })), await app.load()))}>{t("ruleRun")}</button>
          <button class="btn danger" onclick={() => (app.dialog = { type: "confirm", text: t("deleteRuleAsk", { name: r.name }), action: t("delete"), run: () => api.deleteRule(r.id), back: { type: "settings", tab: "rules" } })}>{t("delete")}</button>
        </div>
      </div>
    </div>
  {:else}<p>{t("ruleNone")}</p>{/each}
  <div><button class="btn" onclick={() => open()}>{t("ruleNew")}</button></div>
{/if}

<style>
  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
    display: grid;
    gap: 8px;
  }
  legend {
    margin-bottom: 8px;
  }
  .rule {
    display: flex;
    gap: 10px;
    padding-bottom: 14px;
    border-bottom: 1px solid var(--line);
  }
  .rule .row {
    margin-top: 8px;
  }
</style>
