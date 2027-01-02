<script lang="ts">
  // One button for every room of the building, on the Building screen.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { t } from "./i18n.svelte";

  const building = $derived(app.status.building);
  const lights = $derived(building?.lights ?? []);
  const reached = $derived(!!building?.hubs.length || lights.some((l) => l.reached));

  const rooms = $derived(
    [...new Set(lights.map((l) => l.room))].sort((a, b) => Number(!a) - Number(!b) || a.localeCompare(b)).map((room) => {
      const own = lights.filter((l) => l.room === room);
      return { room, ids: own.map((l) => l.id), count: own.length, reached: own.some((l) => l.reached), on: own.filter((l) => l.on).length, known: own.some((l) => l.on != null), silent: own.some((l) => l.silent) };
    }),
  );
  type Room = (typeof rooms)[number];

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
    r.silent ? t("rooms.silent") : !r.known ? t("rooms.unknown") : r.on === 0 ? t("remote.off") : r.on === r.count ? t("live.on") : t("rooms.someOn", { on: r.on, count: r.count });
</script>

{#if building && (reached || lights.length || building.away.length)}
  <div class="rooms" role="group" aria-label={t("rooms.title")} title={t("rooms.hint")}>
    {#each rooms as r (r.room)}
      <!-- Any light on: the press turns the room off, as somebody leaving it would want. -->
      <button class={{ lit: r.on > 0, silent: r.silent }} aria-pressed={r.on > 0} disabled={!r.reached} onclick={() => app.attempt(() => api.roomsSet(r.ids, r.on === 0))}>
        <b>{r.room || t("rooms.other")}</b> <span>{says(r)}</span>
      </button>
    {/each}
    {#if rooms.length > 1}<button class={{ sure }} disabled={!reached} title={t("rooms.allOffSure")} onclick={allOff}>{sure ? t("rooms.allOffAgain") : t("rooms.allOff")}</button>{/if}
    {#if !reached}<span class="muted small">{t("rooms.noHub")}</span>{/if}
  </div>
{/if}

<style>
  .rooms { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
  .rooms > button { padding: 12px 16px; }
  button span { color: var(--muted); }
  .lit { border-color: var(--accent); }
  .lit span { color: var(--accent); }
  .sure { border-color: var(--bad); color: var(--bad); }
  .silent, .silent span { border-color: var(--bad); color: var(--bad); }
</style>
