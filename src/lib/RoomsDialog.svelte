<script lang="ts">
  // Names the building's lights, puts them in rooms, and lets a new wall switch in. Every change is kept at once: there is
  // nothing to save, and Undo does not know of it, because it is not in the show.
  import * as api from "./api";
  import { app } from "./app.svelte";
  import { moment, weekdays } from "./clock";
  import DraftInput from "./DraftInput.svelte";
  import { locale, t } from "./i18n.svelte";
  import Modal from "./Modal.svelte";
  import { readPlace } from "./place";

  let { onclose }: { onclose: () => void } = $props();

  const building = $derived(app.status.building);
  // In the order they came, so a light does not jump away from under the pointer when its room is typed.
  const lights = $derived([...(building?.lights ?? [])].sort((a, b) => a.id.localeCompare(b.id)));
  const rooms = $derived([...new Set(lights.map((l) => l.room).filter(Boolean))].sort((a, b) => a.localeCompare(b)));
  const hubs = $derived(building?.hubs ?? []);
  const away = $derived(building?.away ?? []);
  const mains = $derived(hubs.filter((h) => h.main).length);

  // Set times. The hub does them by itself, so what is shown of them is what it said.
  const times = $derived(building?.times ?? []);
  const clock = $derived(building?.clock);
  const main = $derived(hubs.find((h) => h.main));
  const days = $derived(weekdays());
  const roomsToSet = $derived([...new Set([...rooms, ...(lights.some((l) => !l.room) ? [""] : []), ...times.map((time) => time.room).filter((r) => r !== null)])]);
  const change = (with_: (times: api.RoomTime[]) => void) => {
    const next = $state.snapshot(times) as api.RoomTime[];
    with_(next);
    return app.attempt(() => api.roomsTimes(next));
  };
  const toggle = (i: number, day: number) =>
    change((all) => (all[i].days = all[i].days.includes(day) ? all[i].days.filter((d) => d !== day) : [...all[i].days, day].sort()));
  // At a time of day, or by the sun there.
  const FROM = [-120, -90, -60, -45, -30, -15, 0, 15, 30, 45, 60, 90, 120];
  const by = $derived(times.some((time) => time.sun));
  const place = $derived(building?.place);
  const hour = (at: number) => new Date(at * 1000).toLocaleTimeString(locale(), { hour: "numeric", minute: "2-digit" });
  let noPlace = $state(false);
  async function goTo(text: string) {
    const at = readPlace(text);
    noPlace = !at;
    return at ? app.attempt(() => api.roomsPlace(...at)) : undefined;
  }
  const hubSays = $derived.by(() => {
    if (!main) return { bad: true, text: t("rooms.timesNoHub") };
    if (!clock) return { bad: true, text: t("rooms.timesOld") };
    if (by && !clock.sun) return { bad: true, text: t("rooms.timesNoSun") };
    if (by && !place) return { bad: true, text: t("rooms.placeMissing") };
    if (!clock.told) return { bad: true, text: t("rooms.timesWaiting") };
    if (!clock.knowsTime) return { bad: true, text: t("rooms.timesNoClock") };
    if (clock.missed) return { bad: true, text: t("rooms.timesMissed", { missed: clock.missed, count: clock.lights, when: moment(clock.ran) }) };
    return { bad: false, text: clock.next ? t("clock.next", { when: moment(clock.next) }) : t("clock.nothing") };
  });

  // Wi-Fi for a hub on USB: once it is on, the hub hangs where it is needed and the cable stays in the drawer.
  let savedWifi = $state<string | null>(null);
  void api.panelWifiSaved().then((name) => (savedWifi = name), () => {});
  let joining = $state<string | null>(null);
  let network = $state("");
  let password = $state("");
  let remember = $state(true);
  let updating = $state<string | null>(null);

  async function join(id: string) {
    if (!network.trim()) return;
    await app.attempt(async () => {
      await api.hubWifi(id, network, password, remember);
      [joining, password] = [null, ""];
      if (remember) savedWifi = network;
    });
  }

  async function update(id: string) {
    updating = id;
    await app.attempt(() => api.hubUpdate(id));
    updating = null;
  }

  function where(h: api.BuildingHub): string {
    const wifi = h.wifi;
    if (!h.usb) return wifi?.signal == null ? t("rooms.hubOnWifi") : `${t("rooms.hubOnWifi")}, ${t(`remote.signal.${api.signalWord(wifi.signal)}`)}`;
    if (!wifi || wifi.state === "off") return t(h.main ? "rooms.hubOnUsb" : "rooms.hubNoWifiNeeded");
    if (wifi.state === "on") return t("rooms.hubReady", { network: wifi.network });
    return t({ joining: "rooms.hubJoining", "no-network": "rooms.hubNoNetwork", "wrong-password": "rooms.hubWrongPassword" }[wifi.state], { network: wifi.network });
  }

  function close() {
    if (building?.pairing) void app.attempt(() => api.roomsPair(false));
    onclose();
  }
</script>

<Modal title={t("rooms.title")} submit={t("presetEditor.done")} cancel={false} width={640} onclose={close} onsubmit={close}>
  <p class="muted small">{t("rooms.hint")}</p>
  {#each lights as l (l.id)}
    <div class="light">
      <DraftInput owner={l.id} value={l.name} maxlength={40} aria-label={t("rooms.name")} placeholder={t("rooms.name")} save={(id, name) => app.attempt(() => api.roomsDescribe(id, { name }))} />
      <DraftInput owner={l.id} value={l.room} maxlength={40} aria-label={t("rooms.room")} placeholder={t("rooms.room")} list="building-rooms" save={(id, room) => app.attempt(() => api.roomsDescribe(id, { room }))} />
      <button type="button" class={{ on: l.on }} aria-pressed={!!l.on} disabled={!hubs.length} onclick={() => app.attempt(() => api.roomsSet([l.id], !l.on))}>
        {l.silent ? t("rooms.silent") : l.on == null ? t("rooms.unknown") : l.on ? t("live.on") : t("live.off")}
      </button>
      <button type="button" class="quiet" onclick={() => app.attempt(() => api.roomsForget(l.id))}>{t("messages.remove")}</button>
    </div>
  {:else}
    <p>{t("rooms.empty")}</p>
  {/each}
  <datalist id="building-rooms">{#each rooms as r (r)}<option value={r}></option>{/each}</datalist>
  <div class="row">
    {#if building?.pairing}
      <p class="grow" role="status">{t("rooms.adding")}</p>
      <button type="button" onclick={() => app.attempt(() => api.roomsPair(false))}>{t("rooms.stopAdding")}</button>
    {:else}
      <button type="button" disabled={!hubs.length} onclick={() => app.attempt(() => api.roomsPair(true))}>{t("rooms.add")}</button>
      {#if !hubs.length}<span class="muted small">{t("rooms.noHub")}</span>{/if}
    {/if}
  </div>
  {#if lights.length || times.length}
    <h3>{t("clock.title")}</h3>
    <p class="muted small">{t("rooms.timesHint")}</p>
    {#each times as time, i (i)}
      <div class="time">
        <select aria-label={t("clock.time")} value={time.sun ?? "clock"} onchange={(e) => { const sun = e.currentTarget.value; void change((all) => (all[i].sun = sun === "clock" ? null : (sun as "rise" | "set"))); }}>
          <option value="clock">{t("rooms.byClock")}</option>
          <option value="rise">{t("rooms.sunrise")}</option>
          <option value="set">{t("rooms.sunset")}</option>
        </select>
        {#if time.sun}
          <select aria-label={t("rooms.fromSun")} value={time.from} onchange={(e) => { const from = +e.currentTarget.value; void change((all) => (all[i].from = from)); }}>
            {#each FROM as n (n)}<option value={n}>{n ? t(n < 0 ? "rooms.before" : "rooms.after", { minutes: Math.abs(n) }) : t("rooms.exactly")}</option>{/each}
          </select>
        {:else}<input type="time" aria-label={t("clock.time")} value={time.at} onchange={(e) => { const at = e.currentTarget.value; if (at) void change((all) => (all[i].at = at.slice(0, 5))); }} />{/if}
        <select aria-label={t("rooms.room")} value={time.room === null ? "whole" : `room ${time.room}`} onchange={(e) => { const to = e.currentTarget.value; void change((all) => (all[i].room = to === "whole" ? null : to.slice(5))); }}>
          <option value="whole">{t("rooms.whole")}</option>
          {#each roomsToSet as r (r)}<option value={`room ${r}`}>{r || t("rooms.other")}</option>{/each}
        </select>
        <select aria-label={t("rooms.does")} value={time.on ? "on" : "off"} onchange={(e) => { const on = e.currentTarget.value === "on"; void change((all) => (all[i].on = on)); }}>
          <option value="off">{t("rooms.turnOff")}</option>
          <option value="on">{t("rooms.turnOn")}</option>
        </select>
        <button type="button" class="quiet" onclick={() => change((all) => all.splice(i, 1))}>{t("clock.delete")}</button>
        <div class="days">
          {#each days as d (d.day)}
            <button type="button" class={{ on: time.days.includes(d.day) }} aria-pressed={time.days.includes(d.day)} aria-label={d.long} title={d.long} onclick={() => toggle(i, d.day)}>{d.short}</button>
          {/each}
        </div>
        {#if !time.days.length}<p class="small warn">{t("clock.noDay")}</p>{/if}
      </div>
    {/each}
    {#if by}
      <div class="row">
        <label class="small" for="building-place">{t("rooms.place")}</label>
        <DraftInput id="building-place" owner="place" value={place ? `${place.north / 100}, ${place.east / 100}` : ""} maxlength={60} placeholder="33.45, -112.07" save={(_, text) => goTo(text)} />
        <span class="muted small grow" role="status">{building?.sun ? t("rooms.sunToday", { rise: hour(building.sun[0]), set: hour(building.sun[1]) }) : ""}</span>
      </div>
      {#if noPlace}<p class="small warn" role="alert">{t("rooms.notPlace")}</p>
      {:else if building?.placeGuessed && place}<p class="muted small">{t("rooms.placeGuessed")}</p>{/if}
    {/if}
    <div class="row">
      <button type="button" disabled={times.length >= 20} onclick={() => change((all) => all.push({ at: "22:00", sun: null, from: 0, days: [], room: null, on: false }))}>{t("clock.add")}</button>
      {#if times.length}<span class={{ small: true, muted: !hubSays.bad, warn: hubSays.bad }} role="status">{hubSays.text}</span>{/if}
    </div>
  {/if}
  {#if hubs.length || away.length}
    <h3>{t("rooms.hubsTitle")}</h3>
    {#each hubs as h (h.id)}
      <div class="hub">
        <DraftInput owner={h.id} value={h.name} maxlength={20} aria-label={t("rooms.hubName")} placeholder={t("rooms.hubName")} save={(id, name) => app.attempt(() => api.hubName(id, name))} />
        <span class={{ small: true, muted: !["no-network", "wrong-password"].includes(h.wifi?.state ?? ""), warn: ["no-network", "wrong-password"].includes(h.wifi?.state ?? "") }} role="status">
          {updating === h.id ? t("rooms.hubUpdating") : `${h.main ? t("rooms.hubMain") : t("rooms.hubHelper")} · ${where(h)}`}
        </span>
        {#if h.canUpdate}<button type="button" class="primary" disabled={!!updating} onclick={() => update(h.id)}>{t("rooms.hubUpdate")}</button>{/if}
        {#if h.usb && h.wifi && joining !== h.id}
          {#if savedWifi && h.main && h.wifi.network !== savedWifi}<button type="button" onclick={() => app.attempt(() => api.hubWifiSame(h.id))}>{t("rooms.hubSameWifi", { network: savedWifi })}</button>{/if}
          <button type="button" class="quiet" onclick={() => { joining = h.id; network = h.wifi?.network ?? ""; password = ""; }}>{t("remote.setUpWifi")}</button>
        {/if}
        <!-- Two main hubs would be two networks. One with lights stays: as a helper it would forget them. -->
        {#if h.main && mains > 1 && h.lights === 0}<button type="button" class={h.usb && !h.wifi?.network ? "primary" : "quiet"} title={t("rooms.hubHelperHelp")} onclick={() => app.attempt(() => api.hubMain(h.id, false))}>{t("rooms.hubMakeHelper")}</button>{/if}
        {#if !h.main && mains === 0}<button type="button" class="quiet" title={t("rooms.hubMainHelp")} onclick={() => app.attempt(() => api.hubMain(h.id, true))}>{t("rooms.hubMakeMain")}</button>{/if}
      </div>
      {#if joining === h.id}
        <!-- Not a form of its own: it stands inside the window's. -->
        <div class="row">
          <input class="grow" placeholder={t("remote.networkName")} aria-label={t("remote.networkName")} bind:value={network} autocomplete="off" />
          <input class="grow" type="password" placeholder={t("remote.wifiPassword")} aria-label={t("remote.wifiPassword")} bind:value={password} autocomplete="off" />
          <label class="small"><input type="checkbox" bind:checked={remember} /> {t("rooms.hubRemember")}</label>
          <button type="button" class="primary" disabled={!network.trim()} onclick={() => join(h.id)}>{t("rooms.hubJoin")}</button>
          <button type="button" class="quiet" onclick={() => { joining = null; password = ""; }}>{t("modal.cancel")}</button>
        </div>
      {/if}
    {/each}
    {#each away as h (h.id)}
      <div class="hub">
        <b>{h.name}</b>
        <span class="warn small" role="status">{t("rooms.hubAway")}</span>
        <button type="button" class="quiet" onclick={() => app.attempt(() => api.hubForget(h.id))}>{t("messages.remove")}</button>
      </div>
    {/each}
    <p class="muted small">{t("rooms.hubHint")}</p>
  {/if}
</Modal>

<style>
  .light { display: grid; grid-template-columns: 1fr 1fr 130px auto; gap: 8px; align-items: center; }
  .time { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; padding-top: 8px; border-top: 1px solid var(--line); }
  .time select { max-width: 160px; }
  .time > button { margin-left: auto; }
  .time > p { flex-basis: 100%; }
  .days { display: flex; flex-wrap: wrap; gap: 4px; flex-basis: 100%; }
  .days button { min-width: 44px; padding-inline: 6px; }
  .hub { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  .hub span { flex: 1; min-width: 180px; }
  .warn { color: var(--accent); }
  p, h3 { margin: 0; }
  h3 { font-size: 15px; }
</style>
