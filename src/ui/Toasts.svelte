<script lang="ts">
  import { app, t } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";
</script>

<!-- Açık bir pencerenin (dialog) üstünde de görünsün diye popover. -->
<div class="toasts" role="status" aria-live="polite" popover="manual" {@attach (n) => {
  if (app.toasts.length) {
    if (n.matches(":popover-open")) n.hidePopover();
    n.showPopover();
  } else if (n.matches(":popover-open")) n.hidePopover();
}}>
  {#each app.toasts as x (x.id)}
    <div class={["toast", { bad: x.error }]}>
      <span class="grow">{x.text}</span>
      {#if x.action}<button class="act" onclick={() => (x.action!.run(), app.dismiss(x.id))}>{x.action.label}</button>{/if}
      <button class="icon" aria-label={t("close")} onclick={() => app.dismiss(x.id)}><Icon name="close" size={14} /></button>
    </div>
  {/each}
</div>

<style>
  .toasts {
    position: fixed;
    inset: auto auto 20px 50%;
    transform: translateX(-50%);
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    overflow: visible;
  }
  .toasts:popover-open {
    display: grid;
    gap: 8px;
    justify-items: center;
  }
  .toast {
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: min(520px, calc(100vw - 40px));
    padding: 6px 6px 6px 16px;
    border-radius: 10px;
    background: var(--ink);
    color: var(--bg);
    box-shadow: var(--shadow);
    user-select: text;
    transition: opacity 250ms var(--ease), transform 250ms var(--ease);
  }
  @starting-style {
    .toast {
      opacity: 0;
      transform: translateY(12px);
    }
  }
  .act {
    font-weight: 650;
    text-decoration: underline;
    text-underline-offset: 3px;
    white-space: nowrap;
  }
  .toast .icon {
    color: inherit;
  }
  .toast .icon:hover {
    background: rgb(128 128 128 / 0.3);
  }
</style>
