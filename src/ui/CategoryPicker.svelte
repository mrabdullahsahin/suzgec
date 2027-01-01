<script lang="ts">
  import { app, t } from "../lib/state.svelte";
  let { value = $bindable(), name = $bindable("") }: { value: number | null; name?: string } = $props();
  let creating = $state(false);
</script>

<label class="field">
  <span>{t("category")}</span>
  <select
    value={creating ? -1 : (value ?? 0)}
    onchange={(e) => {
      const v = Number(e.currentTarget.value);
      creating = v === -1;
      if (!creating) name = "";
      value = v > 0 ? v : null;
    }}
  >
    <option value={0}>{t("noCategory")}</option>
    {#each app.side.categories as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
    <option value={-1}>{t("newCategory")}</option>
  </select>
</label>
{#if creating}
  <label class="field"><span>{t("newCategoryName")}</span><input bind:value={name} required maxlength="100" /></label>
{/if}
