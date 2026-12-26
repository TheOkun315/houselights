<script lang="ts">
  // The building's ordinary lights, by room, through a hub (hub/). Apart from the show: no scene, Blackout or Panic changes
  // them, and nothing here changes the show. Shown only once a hub has been plugged in.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { moment } from "./clock";
  import { t } from "./i18n.svelte";
  import RoomsDialog from "./RoomsDialog.svelte";

  const building = $derived(app.status.building);
  const lights = $derived(building?.lights ?? []);
  const reached = $derived(!!building?.hubs.length);
  let settingUp = $state(false);

  const rooms = $derived(
    [...new Set(lights.map((l) => l.room))].sort((a, b) => Number(!a) - Number(!b) || a.localeCompare(b)).map((room) => {
      const own = lights.filter((l) => l.room === room);
      return { room, ids: own.map((l) => l.id), count: own.length, on: own.filter((l) => l.on).length, known: own.some((l) => l.on != null), silent: own.some((l) => l.silent) };
    }),
  );
  type Room = (typeof rooms)[number];

  // What the main hub does next by itself, so that nobody is surprised by it, with a button to leave it out this once.
  const clock = $derived(building?.clock);
  const next = $derived(clock?.told && clock.next ? clock.next : 0);
  const skipped = $derived(!!next && clock?.skipped === next);
  const does = $derived.by(() => {
    if (!next) return "";
    return (clock?.rows ?? []).flatMap((row) => building?.times[row] ?? [])
      .map((time) => t(time.on ? "rooms.goesOn" : "rooms.goesOff", { room: time.room === null ? t("rooms.whole") : time.room || t("rooms.other") })).join(", ");
  });

  // Everything off takes a second press: somebody may still be in one of the rooms.
  let sure = $state(false);
  $effect(() => {
    if (!sure) return;
    const timer = setTimeout(() => (sure = false), 4000);
    return () => clearTimeout(timer);
  });
  function allOff() {
    if (sure) void app.attempt(() => api.roomsSet(lights.map((l) => l.id), false));
    sure = !sure;
  }

  const says = (r: Room) =>
    r.silent ? t("rooms.silent") : !r.known ? t("rooms.unknown") : r.on === 0 ? t("live.off") : r.on === r.count ? t("live.on") : t("rooms.someOn", { on: r.on, count: r.count });
</script>

{#if building && (reached || lights.length || building.away.length)}
  <div class="rooms" role="group" aria-label={t("rooms.title")} title={t("rooms.hint")}>
    <span class="muted">{t("rooms.title")}</span>
    {#each rooms as r (r.room)}
      <!-- Any light on: the press turns the room off, as somebody leaving it would want. -->
      <button class={{ lit: r.on > 0, silent: r.silent }} aria-pressed={r.on > 0} disabled={!reached} onclick={() => app.attempt(() => api.roomsSet(r.ids, r.on === 0))}>
        <b>{r.room || t("rooms.other")}</b> <span>{says(r)}</span>
      </button>
    {/each}
    {#if rooms.length > 1}<button class={{ sure }} disabled={!reached} title={t("rooms.allOffSure")} onclick={allOff}>{sure ? t("rooms.allOffAgain") : t("rooms.allOff")}</button>{/if}
    {#if !reached}<span class="muted small">{t("rooms.noHub")}</span>{/if}
    {#if next}
      <span class="muted small" role="status">{moment(next)} → <span class={{ skipped }}>{does}</span>{#if skipped}&nbsp; {t("clock.skipped")}{/if}</span>
      <button class="quiet" onclick={() => app.attempt(() => api.roomsSkip(next, !skipped))}>{skipped ? t("clock.unskip") : t("clock.skip")}</button>
    {/if}
    {#if !app.locked}<button class="quiet" onclick={() => (settingUp = true)}>{t("rooms.setUp")}</button>{/if}
  </div>
{/if}

{#if settingUp}<RoomsDialog onclose={() => (settingUp = false)} />{/if}

<style>
  .rooms { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin: 0 0 12px; }
  button span { color: var(--muted); }
  .lit { border-color: var(--accent); }
  .lit span { color: var(--accent); }
  .sure { border-color: var(--bad); color: var(--bad); }
  .skipped { text-decoration: line-through; }
  .silent, .silent span { border-color: var(--bad); color: var(--bad); }
</style>
