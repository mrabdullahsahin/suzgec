<script lang="ts" module>
  import type { IconName } from "./Icon.svelte";
  export interface MenuItem {
    label: string;
    icon?: IconName;
    danger?: boolean;
    checked?: boolean;
    run: () => void;
  }
</script>

<script lang="ts">
  import { tick } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    items,
    label,
    icon = "more",
    text = "",
  }: { items: () => (MenuItem | null)[]; label: string; icon?: IconName; text?: string } = $props();

  let open = $state(false);
  let pos = $state({ x: 0, y: 0, up: false });
  let trigger: HTMLButtonElement;
  let panel = $state<HTMLDivElement>();
  let list = $state<(MenuItem | null)[]>([]);

  async function show() {
    list = items();
    open = true;
    await tick();
    // Popover en üst katmandadır; kaydırılan kapsayıcılar onu kırpamaz.
    panel!.showPopover();
    const r = trigger.getBoundingClientRect();
    const p = panel!.getBoundingClientRect();
    const up = r.bottom + p.height + 8 > innerHeight && r.top > p.height;
    pos = { x: Math.max(8, Math.min(r.left, innerWidth - p.width - 8)), y: up ? r.top - p.height - 4 : r.bottom + 4, up };
    panel!.querySelector<HTMLElement>("[role^=menuitem]")?.focus({ preventScroll: true });
  }
  function hide(refocus = true) {
    if (!open) return;
    open = false;
    if (refocus) trigger.focus({ preventScroll: true });
  }
  function onkeydown(e: KeyboardEvent) {
    const all = [...panel!.querySelectorAll<HTMLElement>("[role^=menuitem]")];
    const i = all.indexOf(document.activeElement as HTMLElement);
    const to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: all.length - 1 }[e.key];
    if (to !== undefined) {
      e.preventDefault();
      all[(to + all.length) % all.length]?.focus();
    } else if (e.key === "Escape" || e.key === "Tab") {
      e.preventDefault();
      hide();
    }
    e.stopPropagation();
  }
  function choose(m: MenuItem) {
    hide();
    m.run();
  }
</script>

<svelte:window onresize={() => hide(false)} onblur={() => hide(false)} />

<button
  bind:this={trigger}
  class={text ? "btn" : "icon"}
  aria-haspopup="menu"
  aria-expanded={open}
  aria-label={label}
  title={label}
  onclick={(e) => {
    e.stopPropagation();
    if (open) hide();
    else show();
  }}
>
  <Icon name={icon} />{text}
</button>
{#if open}
  <!-- svelte-ignore a11y_interactive_supports_focus -->
  <div
    bind:this={panel}
    popover="auto"
    role="menu"
    class={["menu", { up: pos.up }]}
   
    style:left="{pos.x}px"
    style:top="{pos.y}px"
    {onkeydown}
    ontoggle={(e) => (e as ToggleEvent).newState === "closed" && hide(false)}
  >
    {#each list as m, i (i)}
      {#if m}
        <button role={m.checked === undefined ? "menuitem" : "menuitemcheckbox"} aria-checked={m.checked} class={{ danger: m.danger }} tabindex="-1" onclick={(e) => { e.stopPropagation(); choose(m); }}>
          <span class="mark">{#if m.checked}<Icon name="check" size={15} />{:else if m.icon}<Icon name={m.icon} size={15} />{/if}</span>
          <span class="clip">{m.label}</span>
        </button>
      {:else}
        <hr />
      {/if}
    {/each}
  </div>
{/if}

<style>
  .menu {
    position: fixed;
    inset: auto;
    margin: 0;
    padding: 5px;
    min-width: 190px;
    max-width: 320px;
    max-height: 70vh;
    overflow: auto;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--raise);
    color: var(--ink);
    box-shadow: var(--shadow);
    transform-origin: top left;
    transition: opacity 120ms var(--ease), transform 120ms var(--ease);
  }
  .menu.up {
    transform-origin: bottom left;
  }
  @starting-style {
    .menu {
      opacity: 0;
      transform: scale(0.97);
    }
  }
  .menu button {
    display: flex;
    gap: 8px;
    align-items: center;
    width: 100%;
    min-height: 30px;
    padding: 0 10px 0 6px;
    border-radius: 6px;
    text-align: left;
  }
  .menu button:hover,
  .menu button:focus-visible {
    background: var(--hover);
  }
  .menu button:focus-visible {
    outline-offset: -2px;
  }
  .mark {
    display: grid;
    place-items: center;
    width: 18px;
    color: var(--ink-2);
    flex: none;
  }
  .danger,
  .danger .mark {
    color: var(--bad);
  }
  hr {
    border: 0;
    border-top: 1px solid var(--line);
    margin: 5px 4px;
  }
</style>
