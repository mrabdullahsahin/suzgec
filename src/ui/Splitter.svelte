<script lang="ts">
  let { value, label, onchange }: { value: number; label: string; onchange: (v: number) => void } = $props();
  let drag: { x: number; v: number } | null = null;
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  role="separator"
  aria-orientation="vertical"
  aria-label={label}
  aria-valuenow={value}
  tabindex="0"
  onpointerdown={(e) => {
    drag = { x: e.clientX, v: value };
    e.currentTarget.setPointerCapture(e.pointerId);
  }}
  onpointermove={(e) => drag && onchange(drag.v + e.clientX - drag.x)}
  onpointerup={() => (drag = null)}
  onpointercancel={() => (drag = null)}
  onkeydown={(e) => {
    const d = { ArrowLeft: -16, ArrowRight: 16 }[e.key];
    if (d) {
      e.preventDefault();
      e.stopPropagation();
      onchange(value + d);
    }
  }}
></div>

<style>
  div {
    position: relative;
    z-index: 1;
    width: 1px;
    background: var(--line);
    cursor: col-resize;
    touch-action: none;
  }
  div::after {
    content: "";
    position: absolute;
    inset: 0 -4px;
  }
  div:hover,
  div:focus-visible {
    background: var(--accent);
  }
</style>
