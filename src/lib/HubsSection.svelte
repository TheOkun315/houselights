<script lang="ts">
  // Remote › Zigbee hubs: the small boards that switch the building's ordinary lights (hub/). Always here, so that a first hub can be
  // found (Sam, 29 Dec: he looked beside the touch panels); setting one up is the same window as on Live, under Rooms.
  import { app } from "./app.svelte";
  import { t } from "./i18n.svelte";
  import RoomsDialog from "./RoomsDialog.svelte";

  const building = $derived(app.status.building);
  const hubs = $derived(building?.hubs ?? []);
  const away = $derived(building?.away ?? []);
  let open = $state(localStorage.getItem("remote.hubs") !== "closed");
  $effect(() => localStorage.setItem("remote.hubs", open ? "open" : "closed"));
  let settingUp = $state(false);
</script>

<details class="group" data-section="hubs" bind:open>
  <summary class="row">
    <h2>{t("hubs.title")}</h2>
    <span class={hubs.length ? "listening" : "off"}>{t("remote.connectedCount", { count: hubs.length })}</span>
    {#if away.length}<span class="bad-text small">{t("remote.notAnsweringCount", { count: away.length })}</span>{/if}
  </summary>
  {#each hubs as h (h.id)}
    <p><b>{h.name}</b> <span class="muted small">{h.main ? t("rooms.hubMain") : t("rooms.hubHelper")} · {h.usb ? (h.wifi?.state === "on" ? "USB, Wi-Fi" : t("rooms.hubOnUsb")) : t("rooms.hubOnWifi")}</span></p>
  {/each}
  <p class="muted small">{t("hubs.intro")}</p>
  <button disabled={app.locked || (!hubs.length && !away.length && !building?.lights.length)} onclick={() => (settingUp = true)}>{t("rooms.setUp")}</button>
</details>

{#if settingUp}<RoomsDialog onclose={() => (settingUp = false)} />{/if}

<style>
  p { margin: 6px 0; }
</style>
