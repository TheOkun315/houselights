<script lang="ts">
  // The building's ordinary lights: rooms, lamps, set times and the hubs that reach them (hub/). Apart from the show: nothing here changes
  // it, no scene, Blackout or Panic changes them, and Undo does not know of them. Every change is kept at once.
  import * as api from "../api";
  import { app } from "../app.svelte";
  import { moment, weekdays } from "../clock";
  import HomeAssistant from "../HomeAssistant.svelte";
  import DraftInput from "../DraftInput.svelte";
  import Fold from "../Fold.svelte";
  import { locale, message, t, tn } from "../i18n.svelte";
  import { Latest } from "../latest";
  import { readPlace } from "../place";
  import Rooms from "../Rooms.svelte";
  import RoomsNext from "../RoomsNext.svelte";

  const building = $derived(app.status.building);
  // In the order they came, so a light does not jump away from under the pointer when its room is typed.
  const lights = $derived([...(building?.lights ?? [])].sort((a, b) => a.id.localeCompare(b.id)));
  const rooms = $derived([...new Set(lights.map((l) => l.room).filter(Boolean))].sort((a, b) => a.localeCompare(b)));
  const hubs = $derived(building?.hubs ?? []);
  const away = $derived(building?.away ?? []);
  /** Hubs on the network that are not this LightUsher's: the code on their screen adds them. */
  const strangers = $derived(building?.strangers ?? []);
  let codes = $state<Record<string, string>>({}), adding = $state<string | null>(null);
  async function addHub(id: string) {
    adding = id;
    if ((await app.attempt(() => api.hubJoin(id, codes[id] ?? ""))) !== undefined) delete codes[id];
    adding = null;
  }
  const mains = $derived(hubs.filter((h) => h.main).length);

  // What is unfolded, as it was left on this Mac. At first only what there is nothing of yet, because that is set up next.
  const KEY = "houselights.building.open";
  type Part = "lights" | "times" | "hubs" | "ha";
  const left: Partial<Record<Part, boolean>> = JSON.parse(localStorage.getItem(KEY) ?? "{}");
  const nothingYet = !app.status.building?.lights.length;
  const open = $state<Record<Part, boolean>>({ lights: nothingYet, times: false, hubs: nothingYet, ha: false, ...left });
  const keep = (part: Part) => (is: boolean) => {
    left[part] = is;
    localStorage.setItem(KEY, JSON.stringify(left));
  };

  // Set times. The hub does them by itself, so what is shown of them is what it said.
  // A change shows at once, and the next one builds on it: LightUsher says only up to a quarter of a second later what it has now.
  let mine = $state.raw<api.RoomTime[]>();
  const latest = new Latest<api.RoomTime[]>(async (all) => (await app.attempt(async () => (await api.roomsTimes(all), true))) ?? false, (all) => (mine = all));
  const times = $derived(mine ?? building?.times ?? []);
  $effect(() => latest.heard(building?.times ?? []));
  const clock = $derived(building?.clock);
  const main = $derived(hubs.find((h) => h.main));
  const days = $derived(weekdays());
  const roomsToSet = $derived([...new Set([...rooms, ...(lights.some((l) => !l.room) ? [""] : []), ...times.map((time) => time.room).filter((r) => r !== null)])]);
  const change = (with_: (times: api.RoomTime[]) => void) => {
    const next = structuredClone($state.snapshot(times)) as api.RoomTime[];
    with_(next);
    return latest.set(next);
  };
  const toggle = (i: number, day: number) =>
    change((all) => (all[i].days = all[i].days.includes(day) ? all[i].days.filter((d) => d !== day) : [...all[i].days, day].sort()));
  /** The one that is being changed; the others are one line each. */
  let changing = $state<number | null>(null);
  const inWords = (time: api.RoomTime) => {
    const at = new Date();
    at.setHours(+time.at.slice(0, 2), +time.at.slice(3, 5));
    const from = time.from ? `, ${t(time.from < 0 ? "rooms.before" : "rooms.after", { minutes: Math.abs(time.from) })}` : "";
    const when = time.sun ? t(time.sun === "set" ? "rooms.sunset" : "rooms.sunrise") + from : hour(at.getTime() / 1000);
    const room = time.room === null ? t("rooms.whole") : time.room || t("rooms.other");
    return { what: `${when} · ${room} · ${t(time.on ? "rooms.turnOn" : "rooms.turnOff")}`, days: time.days.length === 7 ? t("clock.everyDay") : days.filter((d) => time.days.includes(d.day)).map((d) => d.short).join(" ") };
  };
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
    if (!main && !clock) return { bad: true, text: t("rooms.timesNoHub") };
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
  // The repeater that is to become the main hub: asked first, then under way.
  let taking = $state<{ id: string; busy: boolean } | null>(null);

  /** One of two main hubs that both have lights, here or away: only one of them may stay. */
  const rival = (h: api.BuildingHub) => h.main && h.canTakePlace && !!h.lights;

  async function takePlace(id: string) {
    taking = { id, busy: true };
    await app.attempt(() => api.hubTakePlace(id));
    taking = null;
  }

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
    // With its new program it is often away once more, for some five seconds.
    if (await app.attempt(() => api.hubUpdate(id))) await new Promise((done) => setTimeout(done, 8000));
    updating = null;
  }

  const troubled = (h: api.BuildingHub) => h.notJoined || ["no-network", "wrong-password"].includes(h.wifi?.state ?? "");

  function where(h: api.BuildingHub): string {
    const wifi = h.wifi;
    if (!h.usb) return wifi?.signal == null ? t("rooms.hubOnWifi") : `${t("rooms.hubOnWifi")}, ${t(`remote.signal.${api.signalWord(wifi.signal)}`)}`;
    if (!wifi || wifi.state === "off") return t(h.main ? "rooms.hubOnUsb" : "rooms.hubNoWifiNeeded");
    if (wifi.state === "on") return t("rooms.hubReady", { network: wifi.network });
    return t({ joining: "rooms.hubJoining", "no-network": "rooms.hubNoNetwork", "wrong-password": "rooms.hubWrongPassword" }[wifi.state], { network: wifi.network });
  }

  // Boards on USB that say nothing: new ones, or a hub whose USB is stuck. A 4" panel's board looks the same until it is asked what it is.
  const panelIds = $derived(new Set((app.status.wifiPanels ?? []).map((p) => p.id)));
  // One without a program says which chip it is: an ESP32-S3 is a touch panel's.
  const boards = $derived((app.status.blankBoards ?? []).filter((b) => b.hub != null || /^esp32c/.test(b.chip ?? "") || (!b.chip && (b.kind === "4-inch panel" && b.known == null && !panelIds.has(b.id)))));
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
  /** The part of the screen that sets things up. The switches stay in use while editing is locked; in practice nothing real may move. */
  const setUp = $derived(!app.locked);

  // Something on USB or on the network waits for an answer: it must not wait behind a folded line. Folded again, it stays so.
  const hubAsks = $derived(!!(strangers.length || boards.length || begun.length || fresh || taking || hubs.some(rival) || wifiBoards.some((b) => b.canUpdate || !b.hasHub)));
  $effect(() => { if (hubAsks) open.hubs = true; });
  $effect(() => { if (building?.pairing) open.lights = true; });

  // Another hub in a building that has a main one can only be a repeater: a new one from here becomes it without being asked.
  const madeHelper = new Set<string>();
  $effect(() => {
    if (!fresh?.main || mains < 2 || !begun.length || madeHelper.has(fresh.id)) return;
    madeHelper.add(fresh.id);
    void app.attempt(() => api.hubMain(fresh.id, false));
  });
  // Leaving the screen ends adding, as closing the window did.
  $effect(() => () => { if (app.status.building?.pairing) void app.attempt(() => api.roomsPair(false)); });
</script>

<fieldset disabled={app.apart}>
<div class="layout">
  <section class="panel">
    <h2>{t("rooms.title")}</h2>
    {#if app.apart}<p class="warn" role="status">{t("building.apart")}</p>{:else}<p class="muted small">{t("rooms.hint")}</p>{/if}
    {#if lights.length}<Rooms /><RoomsNext />{:else}
      <ol>
        <li>{t("building.step1")}</li>
        <li>{t("building.step2")}</li>
        <li>{t("building.step3")}</li>
      </ol>
    {/if}
    {#if setUp && (lights.length || hubs.length)}
      <Fold title={t("building.lights")} bind:open={open.lights} onchoose={keep("lights")}>
      {#snippet beside()}
        <span class="muted small">{tn("inspector.lights", lights.length)}</span>
        {#if lights.some((l) => l.silent)}<span class="warn small">{t("remote.notAnsweringCount", { count: lights.filter((l) => l.silent).length })}</span>{/if}
      {/snippet}
      {#each lights as l (l.id)}
        <div class="light">
          <DraftInput owner={l.id} value={l.name} maxlength={40} aria-label={t("rooms.name")} placeholder={t("rooms.name")} save={(id, name) => app.attempt(() => api.roomsDescribe(id, { name }))} />
          <DraftInput owner={l.id} value={l.room} maxlength={40} aria-label={t("rooms.room")} placeholder={t("rooms.room")} list="building-rooms" save={(id, room) => app.attempt(() => api.roomsDescribe(id, { room }))} />
          <button type="button" class={{ on: l.on }} aria-pressed={!!l.on} disabled={!l.reached} onclick={() => app.attempt(() => api.roomsSet([l.id], !l.on))}>
            {l.silent ? t("rooms.silent") : l.on == null ? t("rooms.unknown") : l.on ? t("live.on") : t("remote.off")}
          </button>
          <button type="button" class="quiet" onclick={() => app.attempt(() => api.roomsForget(l.id))}>{t("messages.remove")}</button>
        </div>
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
      </Fold>
    {/if}
  </section>
  {#if setUp}
    <section class="panel">
      {#if lights.length || times.length}
        <Fold title={t("clock.title")} bind:open={open.times} onchoose={keep("times")}>
        {#snippet beside()}
          <span class="muted small">{tn("clock.count", times.length)}</span>
          {#if times.length}<span class={{ small: true, muted: !hubSays.bad, warn: hubSays.bad }} role="status">{hubSays.text}</span>{/if}
        {/snippet}
        <p class="muted small">{t("rooms.timesHint")}</p>
        {#each times as time, i (i)}
          {const words = $derived(inWords(time))}
          <details class="one" open={changing === i}>
            <summary onclick={(e) => { e.preventDefault(); changing = changing === i ? null : i; }}>
              <span>{words.what}</span>
              {#if words.days}<span class="muted small">{words.days}</span>{:else}<span class="warn small">{t("clock.noDay")}</span>{/if}
            </summary>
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
            <button type="button" class="quiet" onclick={() => { changing = null; void change((all) => all.splice(i, 1)); }}>{t("clock.delete")}</button>
            <div class="days">
              {#each days as d (d.day)}
                <button type="button" class={{ on: time.days.includes(d.day) }} aria-pressed={time.days.includes(d.day)} aria-label={d.long} title={d.long} onclick={() => toggle(i, d.day)}>{d.short}</button>
              {/each}
            </div>
          </div>
          </details>
        {/each}
        {#if times.length && lights.some((l) => l.id.startsWith("ha:"))}<p class="muted small">{t("ha.times")}</p>{/if}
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
          <button type="button" disabled={times.length >= 20} onclick={() => { changing = times.length; void change((all) => all.push({ at: "22:00", sun: null, from: 0, days: [], room: null, on: false })); }}>{t("clock.add")}</button>
        </div>
        </Fold>
      {/if}
      <Fold title={t("rooms.hubsTitle")} bind:open={open.hubs} onchoose={keep("hubs")}>
      {#snippet beside()}
        <span class="muted small">{hubs.length ? t("remote.connectedCount", { count: hubs.length }) : t("rooms.noHub")}</span>
        {#if away.length}<span class="warn small">{t("remote.notAnsweringCount", { count: away.length })}</span>{/if}
        {#if hubs.some((h) => h.canUpdate)}<span class="warn small">{t("remote.needUpdate", { count: hubs.filter((h) => h.canUpdate).length })}</span>{/if}
        {#each hubs.filter((h) => h.notJoined || troubled(h)) as h (h.id)}<span class="warn small">{h.name}: {h.notJoined ? t("rooms.silent") : where(h)}</span>{/each}
      {/snippet}
      {#if hubs.some(rival) && !taking?.busy}<p class="small warn" role="alert">{t("hubs.twoMain")}</p>{/if}
      {#each hubs as h (h.id)}
        <div class="hub">
          <DraftInput owner={h.id} value={h.name} maxlength={20} aria-label={t("rooms.hubName")} placeholder={t("rooms.hubName")} save={(id, name) => app.attempt(() => api.hubName(id, name))} />
          <span class={{ small: true, muted: !troubled(h), warn: troubled(h) }} role="status">
            {updating === h.id ? t("rooms.hubUpdating") : h.notJoined ? t("hubs.notJoined", { add: t("rooms.add") }) : `${h.main ? t("rooms.hubMain") : h.standsIn == null ? t("rooms.hubHelper") : t(h.standsIn ? "hubs.standsIn" : "hubs.standby")}${h.twoBoards ? `, ${t("hubs.twoBoards")}` : ""} · ${where(h)}`}
          </span>
          {#if h.canUpdate}<button type="button" class="primary" disabled={!!updating} onclick={() => update(h.id)}>{t("rooms.hubUpdate")}</button>{/if}
          {#if h.usb && h.wifi && joining !== h.id}
            {#if savedWifi && h.wifi.network !== savedWifi}<button type="button" onclick={() => app.attempt(() => api.hubWifiSame(h.id))}>{t("rooms.hubSameWifi", { network: savedWifi })}</button>{/if}
            <button type="button" class="quiet" onclick={() => { joining = h.id; network = h.wifi?.network ?? ""; password = ""; }}>{t("remote.setUpWifi")}</button>
          {/if}
          <!-- Two main hubs would be two networks. One with lights stays: as a helper it would forget them. -->
          {#if h.main && mains > 1 && h.lights === 0}<button type="button" class={h.usb && !h.wifi?.network ? "primary" : "quiet"} title={t("rooms.hubHelperHelp")} onclick={() => app.attempt(() => api.hubMain(h.id, false))}>{t("rooms.hubMakeHelper")}</button>{/if}
          {#if updating}<!-- The main hub may be away for its update: nobody takes its place now. -->
          {:else if rival(h) && h.unanswered}<span class="small warn">{t("hubs.noAnswer")}</span>
          {:else if h.canTakePlace && taking?.id !== h.id}<button type="button" class={mains === 0 || rival(h) ? "primary" : "quiet"} disabled={!!taking?.busy} onclick={() => (taking = { id: h.id, busy: false })}>{t(rival(h) ? "hubs.keepMain" : "rooms.hubMakeMain")}</button>
          {:else if !h.main && mains === 0 && !h.canTakePlace}<button type="button" class="quiet" title={t("rooms.hubMainHelp")} onclick={() => app.attempt(() => api.hubMain(h.id, true))}>{t("rooms.hubMakeMain")}</button>{/if}
        </div>
        {#if taking?.id === h.id}
          <div class="row">
            <span class="small grow" role="status">{t(taking.busy ? "hubs.taking" : rival(h) ? "hubs.keepHint" : mains === 0 ? "hubs.takeGone" : "hubs.takeSwap")}</span>
            {#if !taking.busy}
              <button type="button" class="primary" onclick={() => takePlace(h.id)}>{t(rival(h) ? "hubs.keepMain" : "rooms.hubMakeMain")}</button>
              <button type="button" class="quiet" onclick={() => (taking = null)}>{t("modal.cancel")}</button>
            {/if}
          </div>
        {/if}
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
      {#each strangers as h (h.id)}
        <div class="hub">
          <b>{h.name}</b>
          <span class="muted small" role="status">{t("hubs.stranger")}</span>
          <!-- Not a form of its own: it stands inside the window's. -->
          <input class="code" placeholder={t("hubs.code")} aria-label={t("hubs.code")} maxlength={9} autocomplete="off" spellcheck="false" bind:value={codes[h.id]}
            onkeydown={(e) => { if (e.key === "Enter") { e.preventDefault(); void addHub(h.id); } }} />
          <button type="button" class="primary" disabled={adding !== null || (codes[h.id] ?? "").replace(/[^a-z0-9]/gi, "").length !== 8} onclick={() => addHub(h.id)}>{t("hubs.addHub")}</button>
        </div>
      {/each}
      {#each away as h (h.id)}
        <div class="hub">
          <b>{h.name}</b>
          <span class={{ small: true, warn: updating !== h.id, muted: updating === h.id }} role="status">{t(updating === h.id ? "rooms.hubUpdating" : "rooms.hubAway")}</span>
          {#if updating !== h.id}<button type="button" class="quiet" onclick={() => app.attempt(() => api.hubForget(h.id))}>{t("messages.remove")}</button>{/if}
        </div>
      {/each}
      {#each boards.filter((b) => !begun.includes(b.device) || installs[b.device]?.done) as b (b.device)}
        <div class="board">
          {#if b.hub != null}
            <p><b>{b.hub}</b> <span class="bad-text small">{t("hubs.stuck")}</span></p>
            <button class="quiet" title={t("hubs.againHint")} onclick={() => install(b.device)}>{t("hubs.again")}</button>
          {:else if b.chip}
            {const helper = $derived(b.chip === "esp32c3")}
            <p><b>{t("hubs.emptyBoard", { chip: b.chip.toUpperCase().replace("ESP32", "ESP32-") })}</b> <span class="muted small">{t(helper ? "hubs.emptyHelper" : "hubs.emptyMain")}</span></p>
            <button class="primary" onclick={() => install(b.device, helper)}>{t(helper ? "hubs.wifiInstall" : "hubs.install")}</button>
          {:else}
            <p><b>{t("hubs.newBoard")}</b> <span class="muted small">{t("hubs.newBoardHint")}</span></p>
            <button class="primary" onclick={() => install(b.device)}>{t("hubs.install")}</button>
          {/if}
        </div>
      {/each}
      {#each wifiBoards as b (b.device)}
        <div class="board">
          <p><b>{t("hubs.wifiBoard")}</b> {#if !b.canUpdate}<span class="muted small">{b.hasHub ? t("hubs.wifiWired") : t("hubs.wifiWire")}</span>{/if}</p>
          {#if b.canUpdate}<button class="primary" onclick={() => install(b.device, true)}>{t("hubs.wifiInstall")}</button>{/if}
        </div>
      {/each}
      {#each maybeWifi.filter((b) => !begun.includes(b.device) || installs[b.device]?.done) as b (b.device)}
        <div class="board">
          <p class="muted small">{t("hubs.wifiMaybe")}</p>
          <button class="quiet" onclick={() => install(b.device, true)}>{t("hubs.wifiInstall")}</button>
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
      <p class="muted small">{hubs.length || away.length ? t("rooms.hubHint") : t("hubs.intro")}</p>
      </Fold>
      <HomeAssistant bind:open={open.ha} onchoose={keep("ha")} />
    </section>
  {/if}
</div>
</fieldset>

<style>
  fieldset { display: contents; }
  .layout { display: grid; grid-template-columns: repeat(auto-fit, minmax(420px, 1fr)); gap: var(--sp-5); min-height: 0; overflow: auto; align-items: start; }
  section { display: flex; flex-direction: column; gap: 14px; }
  ol { margin: 0; padding-left: 22px; display: grid; gap: 8px; }
  h2 { margin: 0; font-size: 16px; }
  .one { border: 1px solid var(--line); border-radius: 8px; background: color-mix(in srgb, var(--raised) 45%, transparent); }
  .one > summary { display: flex; flex-wrap: wrap; align-items: center; gap: 2px 8px; min-height: 40px; padding: 6px 12px; cursor: pointer; list-style: none; }
  .one > summary::-webkit-details-marker { display: none; }
  .one > summary::before { content: "▸"; color: var(--muted); width: 12px; display: inline-block; transition: transform 0.15s; }
  .one[open] > summary::before { transform: rotate(90deg); }
  .one > summary:hover { background: #ffffff04; border-radius: 8px; }
  .board { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  .board p { flex: 1; min-width: 220px; }
  progress { width: 160px; vertical-align: middle; }
  .light { display: grid; grid-template-columns: 1fr 1fr 130px auto; gap: 8px; align-items: center; }
  .time { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; padding: 2px 12px 12px 32px; }
  .time select { max-width: 160px; }
  .time > button { margin-left: auto; }
  .days { display: flex; flex-wrap: wrap; gap: 4px; flex-basis: 100%; }
  .days button { min-width: 44px; padding-inline: 6px; }
  .hub { display: flex; flex-wrap: wrap; gap: 8px; align-items: center; }
  .hub span { flex: 1; min-width: 180px; }
  .warn { color: var(--accent); }
  p { margin: 0; }
</style>
