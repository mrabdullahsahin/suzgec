<script lang="ts" module>
  // Tek çizgi kalınlığında, 20'lik ızgarada kendi çizimlerimiz.
  const PATHS = {
    plus: "M10 4v12M4 10h12",
    refresh: "M16 5.5V9h-3.5M4 14.5V11h3.5M15.6 9A6 6 0 0 0 5 6.6M4.4 11A6 6 0 0 0 15 13.4",
    star: "M10 3.2l2.1 4.3 4.7.7-3.4 3.3.8 4.7L10 14l-4.2 2.2.8-4.7L3.2 8.2l4.7-.7z",
    check: "M4 10.5l4 4 8-9",
    checks: "M2 10.5l3.5 3.5L12 6.5M9.5 13l1 1L18 6.5",
    circle: "M10 5.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9z",
    search: "M8.8 3.8a5 5 0 1 0 0 10 5 5 0 0 0 0-10zM12.5 12.5l4 4",
    external: "M11 4h5v5M16 4l-7 7M8 5H4.5v10.5H15V12",
    text: "M4 5h12M4 9h12M4 13h12M4 17h7",
    share: "M10 12V3.5M6.8 6.5L10 3.3l3.2 3.2M5.5 9.5H4v7h12v-7h-1.5",
    tag: "M3.5 3.5h6l7 7-6 6-7-7zM7 7h.01",
    more: "M5 10h.01M10 10h.01M15 10h.01",
    close: "M5 5l10 10M15 5L5 15",
    back: "M12.5 4.5L7 10l5.5 5.5",
    chevron: "M7.5 5l5 5-5 5",
    gear: "M10 7.3a2.7 2.7 0 1 0 0 5.4 2.7 2.7 0 0 0 0-5.4zM10 2.5v2M10 15.5v2M2.5 10h2M15.5 10h2M4.7 4.7l1.4 1.4M13.9 13.9l1.4 1.4M4.7 15.3l1.4-1.4M13.9 6.1l1.4-1.4",
    chart: "M4 16V9.5M8 16V4M12 16v-4.5M16 16V7",
    play: "M6.5 4.2v11.6L16 10z",
    pause: "M7 4.5v11M13 4.5v11",
    panels: "M3 4.5h14v11H3zM7.5 4.5v11M12 4.5v11",
    cards: "M3.5 3.5h5.5v5.5H3.5zM11 3.5h5.5v5.5H11zM3.5 11h5.5v5.5H3.5zM11 11h5.5v5.5H11z",
    focus: "M5.5 3.5h9v13h-9zM8 7h4M8 10h4M8 13h2.5",
    sidebar: "M3 4.5h14v11H3zM8 4.5v11",
    question: "M7.3 7.3a2.7 2.7 0 1 1 4 2.4c-.9.5-1.3 1-1.3 1.9M10 14.7h.01",
    warn: "M10 3.5l7 12.5H3zM10 8.5v3.5M10 14h.01",
    headphones: "M4 12v-2a6 6 0 0 1 12 0v2M4 11.5h2.5v4H4zM13.5 11.5H16v4h-2.5z",
    all: "M4 5.5h12M4 10h12M4 14.5h12",
    folder: "M3 5.5h5l1.5 2H17v8H3z",
    feed: "M4.5 15.5h.01M4.5 10.5a5 5 0 0 1 5 5M4.5 5.5a10 10 0 0 1 10 10",
  } as const;
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name, size = 18, fill = false }: { name: IconName; size?: number; fill?: boolean } = $props();
  const thick = $derived(name === "more" || name === "warn" || name === "question");
</script>

<svg width={size} height={size} viewBox="0 0 20 20" fill={fill ? "currentColor" : "none"} stroke="currentColor" stroke-width={thick && name === "more" ? 2.4 : 1.5} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={PATHS[name]} />
</svg>
