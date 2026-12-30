<script lang="ts">
  import { app, t, type DialogState } from "../lib/state.svelte";
  import Dialog from "./Dialog.svelte";

  let { dialog }: { dialog: Extract<DialogState, { type: "confirm" | "prompt" }> } = $props();
  // svelte-ignore state_referenced_locally
  let value = $state(dialog.type === "prompt" ? dialog.value : "");
  let error = $state("");
  let busy = $state(false);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (busy) return;
    busy = true;
    error = "";
    try {
      if (dialog.type === "prompt") await dialog.run(value.trim());
      else await dialog.run();
      if (app.dialog === dialog || app.dialog?.type === dialog.type) app.dialog = null;
    } catch (x) {
      error = app.describe(x);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog title={dialog.type === "prompt" ? dialog.title : dialog.action} width={420}>
  <form class="stack" onsubmit={submit}>
    {#if dialog.type === "prompt"}
      <label class="field">
        <span>{dialog.label}</span>
        <input bind:value data-autofocus required maxlength="200" aria-invalid={!!error} />
      </label>
    {:else}
      <p>{dialog.text}</p>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="row end">
      <button type="button" class="btn" data-autofocus={dialog.type === "confirm" ? "" : undefined} onclick={() => (app.dialog = null)}>{t("cancel")}</button>
      <button class="btn {dialog.type === 'confirm' ? 'danger' : 'primary'}" disabled={busy}>{dialog.type === "prompt" ? t("save") : dialog.action}</button>
    </div>
  </form>
</Dialog>

<style>
  .end {
    justify-content: flex-end;
  }
</style>
