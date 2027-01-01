<script lang="ts">
  import { DEFAULT_KEYS, showKey, type Action } from "../lib/keys";
  import { app, t } from "../lib/state.svelte";
  import Dialog from "./Dialog.svelte";
  const rows = $derived((Object.entries(DEFAULT_KEYS) as [Action, string][]).map(([a, d]) => [a, app.settings.keys[a] ?? d] as const).filter(([, k]) => k));
</script>

<Dialog title={t("s_keys")} width={560}>
  <dl>
    {#each rows as [a, k] (a)}
      <div><dt>{t(`k_${a}`)}</dt><dd><kbd>{showKey(k, app.mac)}</kbd></dd></div>
    {/each}
  </dl>
  {#snippet footer()}
    <button class="btn" onclick={() => (app.dialog = { type: "settings", tab: "keys" })}>{t("edit")}</button>
  {/snippet}
</Dialog>

<style>
  dl {
    margin: 0;
    columns: 2;
    column-gap: 32px;
  }
  div {
    display: flex;
    justify-content: space-between;
    align-items: center;
    break-inside: avoid;
    padding: 5px 0;
  }
  dd {
    margin: 0;
  }
</style>
