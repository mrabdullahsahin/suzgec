<script lang="ts">
  import type { Snippet } from "svelte";
  import { app, t } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";
  import Toasts from "./Toasts.svelte";

  let { title, width = 480, height, onclose, children, footer }: { title: string; width?: number; height?: string; onclose?: () => void; children: Snippet; footer?: Snippet } = $props();
  let el: HTMLDialogElement;
  $effect(() => {
    el.showModal();
    // İlk düğme (Kapat) yerine ilk alan odaklansın.
    el.querySelector<HTMLElement>("[data-autofocus]")?.focus();
    // Kaldırılmadan önce kapatılırsa tarayıcı odağı açan düğmeye geri verir.
    return () => el.close();
  });
  const close = () => (onclose ? onclose() : (app.dialog = null));
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<dialog
  bind:this={el}
  aria-label={title}
  style:width="min({width}px, calc(100vw - 32px))"
  style:height={height}
  oncancel={(e) => (e.preventDefault(), close())}
  onkeydown={(e) => e.stopPropagation()}
>
  <header>
    <h2>{title}</h2>
    <button class="icon" aria-label={t("close")} title={t("close")} onclick={close}><Icon name="close" /></button>
  </header>
  <div class="body">{@render children()}</div>
  {#if footer}<footer>{@render footer()}</footer>{/if}
  <!-- Açık pencerenin dışındaki her şey tıklanamaz; bildirimler bu yüzden içeride. -->
  <Toasts />
</dialog>

<style>
  dialog {
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--bg);
    color: var(--ink);
    box-shadow: var(--shadow);
    max-height: calc(100vh - 48px);
    overflow: hidden;
    transition: opacity 180ms var(--ease), transform 180ms var(--ease);
  }
  dialog[open] {
    display: flex;
    flex-direction: column;
  }
  dialog::backdrop {
    background: rgb(10 15 30 / 0.4);
  }
  @starting-style {
    dialog[open] {
      opacity: 0;
      transform: scale(0.98);
    }
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 12px 8px 20px;
  }
  h2 {
    font-size: 15px;
    font-weight: 650;
  }
  .body {
    /* Taban 0 olursa WebKit yüksekliği belirsiz pencerede gövdeyi sıfıra indirir. */
    flex: 1 1 auto;
    min-height: 0;
    overflow: auto;
    padding: 8px 20px 20px;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 20px;
    border-top: 1px solid var(--line);
  }
</style>
