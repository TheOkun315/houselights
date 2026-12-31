<script lang="ts">
  // What the main hub does next by itself, so that nobody is surprised by it, with a button to leave it out this once. On Live only when it is
  // close (`within`, in minutes): people may still be in the room.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { moment } from "./clock";
  import { t } from "./i18n.svelte";

  let { within }: { within?: number } = $props();
  const building = $derived(app.status.building);
  const clock = $derived(building?.clock);
  const next = $derived(clock?.told && clock.next ? clock.next : 0);
  const skipped = $derived(!!next && clock?.skipped === next);
  let now = $state(Date.now());
  $effect(() => {
    const timer = setInterval(() => (now = Date.now()), 20_000);
    return () => clearInterval(timer);
  });
  const does = $derived.by(() => {
    if (!next) return "";
    return (clock?.rows ?? []).flatMap((row) => building?.times[row] ?? [])
      .map((time) => t(time.on ? "rooms.goesOn" : "rooms.goesOff", { room: time.room === null ? t("rooms.whole") : time.room || t("rooms.other") })).join(", ");
  });
</script>

{#if next && (within == null || next * 1000 - now < within * 60_000)}
  <div class="next">
    <span class="muted small" role="status">{#if within != null}{t("rooms.title")}: {/if}{moment(next)} → <span class={{ skipped }}>{does}</span>{#if skipped}&nbsp; {t("clock.skipped")}{/if}</span>
    <button class="quiet" onclick={() => app.attempt(() => api.roomsSkip(next, !skipped))}>{skipped ? t("clock.unskip") : t("clock.skip")}</button>
  </div>
{/if}

<style>
  .next { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .skipped { text-decoration: line-through; }
</style>
