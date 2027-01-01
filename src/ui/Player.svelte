<script lang="ts">
  import { onDestroy } from "svelte";
  import { api, type Entry } from "../lib/api";
  import { clock } from "../lib/format";
  import { app, t } from "../lib/state.svelte";
  import Icon from "./Icon.svelte";

  let { entry }: { entry: Entry } = $props();
  let audio = $state<HTMLAudioElement>();
  let paused = $state(true);
  let now = $state(0);
  let duration = $state(0);
  let failed = $state(false);
  let saved = -1;
  const total = $derived(Number.isFinite(duration) && duration > 0 ? duration : (entry.enclosure?.duration ?? 0));
  const RATES = [0.75, 1, 1.25, 1.5, 1.75, 2, 2.5];

  export function toggle() {
    if (!audio) return;
    if (audio.paused) audio.play().catch(() => {});
    else audio.pause();
  }
  const skip = (d: number) => audio && (audio.currentTime = Math.max(0, Math.min(total || Infinity, audio.currentTime + d)));

  function save(force = false) {
    if (!audio || (!force && Math.abs(now - saved) < 10)) return;
    saved = now;
    // Sona gelindiyse bir dahaki sefere baştan başlasın.
    const pos = audio.ended || (total > 60 && now > total - 20) ? 0 : now;
    if (app.entry?.id === entry.id) app.entry.playPos = pos;
    api.playPos(entry.id, pos).catch(() => {});
  }
  function loaded() {
    if (entry.playPos > 15 && audio) audio.currentTime = entry.playPos;
    audio?.play().catch(() => {});
  }
  $effect(() => {
    if (audio) audio.playbackRate = app.settings.playbackRate;
  });
  onDestroy(() => save(true));
</script>

<section aria-label={entry.title}>
  <audio
    bind:this={audio}
    bind:paused
    bind:currentTime={now}
    bind:duration
    src={entry.enclosure!.url}
    preload="auto"
    onloadedmetadata={loaded}
    ontimeupdate={() => save()}
    onpause={() => save(true)}
    onended={() => save(true)}
    onerror={() => ((failed = true), app.toast(t("audioFailed"), { error: true }))}
  ></audio>
  <button class="icon" aria-label={t("back15")} title={t("back15")} disabled={failed} onclick={() => skip(-15)}>−15</button>
  <button class="icon play" aria-label={paused ? t("play") : t("pause")} disabled={failed} onclick={toggle}><Icon name={paused ? "play" : "pause"} fill={paused} /></button>
  <button class="icon" aria-label={t("forward30")} title={t("forward30")} disabled={failed} onclick={() => skip(30)}>+30</button>
  <div class="grow info">
    <button class="clip" onclick={() => (app.entry = entry)}>{entry.title}</button>
    <div class="row">
      <span class="time">{clock(now)}</span>
      <input class="grow" type="range" min="0" max={total || 1} step="1" value={now} disabled={failed || !total} aria-label={t("position")} aria-valuetext={clock(now)} oninput={(e) => audio && (audio.currentTime = e.currentTarget.valueAsNumber)} />
      <span class="time">{clock(total)}</span>
    </div>
  </div>
  <select aria-label={t("speed")} title={t("speed")} value={app.settings.playbackRate} onchange={(e) => app.saveSettings({ playbackRate: Number(e.currentTarget.value) })}>
    {#each RATES as r (r)}<option value={r}>{r.toLocaleString(app.lang)}×</option>{/each}
  </select>
  <button class="icon" aria-label={t("closePlayer")} title={t("closePlayer")} onclick={() => (app.playing = null)}><Icon name="close" /></button>
</section>

<style>
  section {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 60px;
    padding: 0 12px;
    border-top: 1px solid var(--line);
    background: var(--side);
    flex: none;
  }
  .icon {
    font-size: 11.5px;
    font-weight: 600;
    width: 34px;
  }
  .play {
    width: 36px;
    height: 36px;
    border-radius: 50%;
    background: var(--accent);
    color: var(--on-accent);
  }
  .play:hover:not(:disabled) {
    background: var(--accent) !important;
  }
  .info {
    margin: 0 12px;
  }
  .info > button {
    display: block;
    max-width: 100%;
    font-weight: 600;
  }
  .time {
    font-variant-numeric: tabular-nums;
    font-size: 12px;
    color: var(--ink-2);
    min-width: 36px;
  }
  select {
    width: 74px;
  }
</style>
