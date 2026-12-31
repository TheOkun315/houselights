<script lang="ts">
  // Remote › Zigbee hubs: the small boards that switch the building's ordinary lights (hub/). Always here, so that a first hub can be
  // found (Sam, 29 Dec: he looked beside the touch panels); setting one up is the same window as on Live, under Rooms.
  import { app } from "./app.svelte";
  import * as api from "./api";
  import { message, t } from "./i18n.svelte";
  import RoomsDialog from "./RoomsDialog.svelte";

  const building = $derived(app.status.building);
  const hubs = $derived(building?.hubs ?? []);
  const away = $derived(building?.away ?? []);
  let open = $state(localStorage.getItem("remote.hubs") !== "closed");
  $effect(() => localStorage.setItem("remote.hubs", open ? "open" : "closed"));
  let settingUp = $state(false);

  // Boards on USB that say nothing: new ones, or a hub whose USB is stuck. A 4" panel's board looks the same until it is asked what it is.
  const panelIds = $derived(new Set((app.status.wifiPanels ?? []).map((p) => p.id)));
  const boards = $derived((app.status.blankBoards ?? []).filter((b) => b.hub != null || (b.kind === "4-inch panel" && b.known == null && !panelIds.has(b.id))));
  /** An ordinary ESP32 may be a hub's Wi-Fi board, or a touch panel: only the person knows. */
  const maybeWifi = $derived((app.status.blankBoards ?? []).filter((b) => b.kind === "2.8-inch panel" && b.known == null));
  const wifiBoards = $derived(app.status.wifiBoards ?? []);
  const installs = $derived(app.status.installs ?? {});
  /** Installs begun here: the others belong to the touch panels. */
  let begun = $state<string[]>([]);
  async function install(device: string, wifi = false) {
    if (await app.attempt(() => api.hubInstall(device, wifi))) begun = [...new Set([...begun, device])];
  }
  /** One that has just got its program and nothing else yet. */
  const fresh = $derived(hubs.find((h) => h.usb && h.name === "Hub" && !h.wifi?.network && !h.lights));
</script>

<details class="group" data-section="hubs" bind:open>
  <summary class="row">
    <h2>{t("hubs.title")}</h2>
    <span class={hubs.length ? "listening" : "off"}>{t("remote.connectedCount", { count: hubs.length })}</span>
    {#if away.length}<span class="bad-text small">{t("remote.notAnsweringCount", { count: away.length })}</span>{/if}
  </summary>
  {#each hubs as h (h.id)}
    <p><b>{h.name}</b> <span class="muted small">{h.main ? t("rooms.hubMain") : t("rooms.hubHelper")}{h.twoBoards ? `, ${t("hubs.twoBoards")}` : ""} · {h.usb ? (h.wifi?.state === "on" ? "USB, Wi-Fi" : t("rooms.hubOnUsb")) : t("rooms.hubOnWifi")}</span></p>
  {/each}
  {#each boards.filter((b) => !begun.includes(b.device) || installs[b.device]?.done) as b (b.device)}
    <div class="board">
      {#if b.hub != null}
        <p><b>{b.hub}</b> <span class="bad-text small">{t("hubs.stuck")}</span></p>
        <button class="quiet" disabled={app.locked} title={t("hubs.againHint")} onclick={() => install(b.device)}>{t("hubs.again")}</button>
      {:else}
        <p><b>{t("hubs.newBoard")}</b> <span class="muted small">{t("hubs.newBoardHint")}</span></p>
        <button class="primary" disabled={app.locked} onclick={() => install(b.device)}>{t("hubs.install")}</button>
      {/if}
    </div>
  {/each}
  {#each wifiBoards as b (b.device)}
    <div class="board">
      <p><b>{t("hubs.wifiBoard")}</b> <span class="muted small">{b.hasHub ? t("hubs.wifiWired") : t("hubs.wifiWire")}</span></p>
      {#if b.canUpdate}<button class="primary" disabled={app.locked} onclick={() => install(b.device, true)}>{t("hubs.wifiInstall")}</button>{/if}
    </div>
  {/each}
  {#each maybeWifi.filter((b) => !begun.includes(b.device) || installs[b.device]?.done) as b (b.device)}
    <div class="board">
      <p class="muted small">{t("hubs.wifiMaybe")}</p>
      <button class="quiet" disabled={app.locked} onclick={() => install(b.device, true)}>{t("hubs.wifiInstall")}</button>
    </div>
  {/each}
  {#each begun.filter((device) => installs[device]) as device (device)}
    {const job = $derived(installs[device])}
    <p role="status" class="small">
      {#if !job.done}{t("hubs.installing", { percent: job.percent })} <progress max="100" value={job.percent}></progress>
      {:else if job.error}<span class="bad-text">{message(job.error)}</span>
      {:else if job.silent}<span class="bad-text">{t("hubs.stuck")}</span>
      {:else if !hubs.some((h) => h.usb) && !wifiBoards.some((b) => b.device === device)}<span class="muted">{t("hubs.installed")}</span>{/if}
    </p>
  {/each}
  {#if fresh}<p class="small" role="status">{t("hubs.next", { button: t("rooms.setUp") })}</p>{/if}
  <p class="muted small">{t("hubs.intro")}</p>
  <button disabled={app.locked || (!hubs.length && !away.length && !building?.lights.length)} onclick={() => (settingUp = true)}>{t("rooms.setUp")}</button>
</details>

{#if settingUp}<RoomsDialog onclose={() => (settingUp = false)} />{/if}

<style>
  p { margin: 6px 0; }
  .board { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  .board p { flex: 1; min-width: 240px; }
  progress { width: 160px; vertical-align: middle; }
</style>
