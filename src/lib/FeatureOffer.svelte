<script lang="ts">
  // At the top of every screen, once each: a Zigbee hub is plugged in and nobody has asked for the building's lights on this Mac yet; or the open
  // show uses tools that are switched off here.
  import { app } from "./app.svelte";
  import { features } from "./features.svelte";
  import { t } from "./i18n.svelte";

  const offer = $derived(!app.service && !app.locked && !features.chosen("building") && !!app.status.building?.hubs.length);
  const unsaid = $derived(app.service || app.locked ? [] : features.unsaid(app.show, app.status.file.path));
</script>

{#if unsaid.length}
  <div class="offer" role="status">
    <span>{t("features.uses", { tools: unsaid.map((which) => t(`settings.${which}`)).join(", ") })}</span>
    <button class="primary" onclick={() => unsaid.forEach((which) => features.set(which, true))}>{t("building.turnOn")}</button>
    <button class="quiet" onclick={() => features.leave(app.show, app.status.file.path)}>{t("features.leave")}</button>
  </div>
{/if}
{#if offer}
  <div class="offer" role="status">
    <span>{t("building.offer", { feature: t("settings.building") })}</span>
    <button class="primary" onclick={() => { features.set("building", true); app.tab = "Building"; }}>{t("building.turnOn")}</button>
    <button class="quiet" onclick={() => features.set("building", false)}>{t("building.notNow")}</button>
  </div>
{/if}

<style>
  .offer { display: flex; align-items: center; gap: 12px; padding: 8px 14px; border-bottom: 1px solid var(--accent); background: var(--panel); }
  span { flex: 1; }
</style>
