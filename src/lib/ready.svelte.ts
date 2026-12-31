// Ready for service?: what is worth a look before a service, for its window and for the check that runs by itself.
import { features } from "./features.svelte";
import * as api from "./api";
import { app } from "./app.svelte";
import { moment, named } from "./clock";
import { darkCues } from "./darkCues";
import { message, t, tn } from "./i18n.svelte";
import { colorsOf } from "./looks";
import { knownPanels } from "./knownPanels.svelte";

/** `key` says which check it is, whatever its words are now ("Master is at 80%", then "70%"). `who`: the panels,
 *  lights or cues it names. */
export type Line = { tone: "good" | "bad" | "note"; key: string; who?: string[]; text: string };

/** `dark`: the cues, by their ids, that leave a group dark which should always be lit. Null when no group is ticked for it. */
export type Found = api.ServiceCheck & { dark: { cue: string; groups: string }[] | null };

async function findDark(): Promise<Found["dark"]> {
  for (;;) {
    const show = app.show;
    if (!show.cues.length || !show.groups.some((g) => g.keepLit)) return null;
    const looks = await api.walkCues(true);
    // Changed meanwhile: these looks may belong to other cues.
    if (app.show !== show) continue;
    return darkCues(show, looks).flatMap((groups, i) => (groups.length ? [{ cue: show.cues[i].id, groups: groups.join(", ") }] : []));
  }
}

/** Asks the Mac. A check that fails says so: never "all good" for what could not be looked at (review 10). */
export const askMac = (): Promise<Found> =>
  Promise.all([api.serviceCheck(), findDark()])
    .then(([mac, dark]) => ({ ...mac, dark }))
    .catch(() => ({ otherApp: null, olad: null, panelHelper: null, onPower: null, freeGb: null, atLogin: null, autoRestart: null, dark: null }));

/** `mac`: the Mac's answer, or null while it is still looking. */
export function readyLines(mac: Found | null): Line[] {
  const status = app.status;
  const out: Line[] = [];
  const connection = status.output.connection;
  const network = status.output.selection.mode === "artNet" || status.output.selection.mode === "sacn";
  if (connection.state === "connected") out.push({ tone: "good", key: "ready.dmxGood", text: t("ready.dmxGood", { name: connection.name }) });
  else if (network) out.push({ tone: status.output.rate > 0 ? "good" : "bad", key: "ready.networkGood", text: status.output.rate > 0 ? t("ready.networkGood") : t("ready.networkBad") });
  else out.push({ tone: "bad", key: "ready.dmxBad", text: t("ready.dmxBad") });
  if (app.apart) out.push({ tone: "bad", key: "practice.ready", text: t("practice.ready") });
  // Left over from a rehearsal or a test: any of these makes every scene look wrong.
  const live = app.live;
  if (live) {
    const percent = Math.round(live.master * 100);
    const held = (live.universeTests ?? [live.tests]).reduce((sum, universe) => sum + Object.keys(universe).length, 0);
    if (live.blackout) out.push({ tone: "bad", key: "ready.blackoutOn", text: t("ready.blackoutOn") });
    if (live.panic) out.push({ tone: "bad", key: "ready.panicOn", text: t("ready.panicOn") });
    if (live.byHand) out.push({ tone: "bad", key: "ready.byHandOn", text: t("ready.byHandOn") });
    if (percent < 100) out.push({ tone: "bad", key: "ready.masterLow", text: t("ready.masterLow", { percent }) });
    if (held) out.push({ tone: "bad", key: "header.testsHeld", text: tn("header.testsHeld", held) });
    if (!live.blackout && !live.panic && percent === 100) out.push({ tone: "good", key: "ready.liveGood", text: t("ready.liveGood") });
  }
  if (mac) {
    if (mac.otherApp == null || mac.olad == null || mac.panelHelper == null) out.push({ tone: "bad", key: "ready.macUnknown", text: t("ready.macUnknown") });
    if (mac.otherApp != null) out.push(mac.otherApp ? { tone: "bad", key: "ready.otherAppBad", text: t("ready.otherAppBad") } : { tone: "good", key: "ready.otherAppGood", text: t("ready.otherAppGood") });
    if (mac.olad) out.push({ tone: "bad", key: "ready.oladBad", text: t("ready.oladBad") });
    if (mac.panelHelper) out.push({ tone: "bad", key: "ready.helperBad", text: t("ready.helperBad") });
    if (mac.onPower != null) out.push(mac.onPower ? { tone: "good", key: "ready.powerGood", text: t("ready.powerGood") } : { tone: "bad", key: "ready.powerBad", text: t("ready.powerBad") });
    // Whether the lights would come back by themselves after a power cut. Only worth knowing, so never "bad".
    if (mac.autoRestart === false) out.push({ tone: "note", key: "ready.staysOff", text: t("ready.staysOff") });
    if (mac.atLogin != null) out.push(mac.atLogin ? { tone: "good", key: "ready.loginGood", text: t("ready.loginGood") } : { tone: "note", key: "ready.loginOff", text: t("ready.loginOff") });
    if (mac.freeGb != null && mac.freeGb < 2) out.push({ tone: "bad", key: "ready.diskLow", text: t("ready.diskLow", { free: mac.freeGb }) });
  }
  // How it is on a first day beside another light program: everything changes at the first press, not only that scene's lights.
  if (live && !live.live && !app.apart && app.show.fixtures.length) out.push({ tone: "note", key: "ready.firstPress", text: t("ready.firstPress") });
  const file = status.file;
  out.push(file.edited || !file.path ? { tone: "bad", key: "ready.showUnsaved", text: t("ready.showUnsaved", { name: file.name }) } : { tone: "good", key: "ready.showGood", text: t("ready.showGood", { name: file.name }) });
  const houseLights = app.show.fixtures.filter((f) => f.house);
  // A broken one stays dark in Panic too, unless they are all broken.
  const house = houseLights.filter((f) => !f.outOfOrder).length || houseLights.length;
  out.push(house ? { tone: "good", key: "ready.houseGood", text: tn("ready.houseGood", house) } : { tone: "bad", key: "ready.houseBad", text: t("ready.houseBad") });
  const safe = app.show.scenes.find((s) => s.id === app.show.safeLook);
  if (safe) {
    // Without the lights that are out of order.
    const lit = colorsOf({ ...app.show, fixtures: app.show.fixtures.filter((f) => !f.outOfOrder) }, safe).length > 0;
    out.push({ tone: lit ? "good" : "bad", key: "ready.safeLook", text: t(lit ? "ready.safeGood" : "ready.safeDark", { name: safe.name }) });
  } else if (app.show.scenes.length) out.push({ tone: "note", key: "ready.safeLook", text: t("ready.safeNone") });
  const broken = app.show.fixtures.filter((f) => f.outOfOrder).map((f) => f.name);
  if (broken.length) out.push({ tone: "note", key: "stageView.outOfOrder", text: t("stageView.outOfOrder", { names: broken.join(", ") }) });
  const { show } = app;
  if (mac?.dark) {
    const dark = mac.dark.flatMap(({ cue, groups }) => {
      const at = show.cues.findIndex((c) => c.id === cue && !c.darkOnPurpose);
      const name = show.cues[at]?.name || show.scenes.find((s) => s.id === show.cues[at]?.scene)?.name || t("walk.place", { n: at + 1, total: show.cues.length });
      return at < 0 ? [] : [{ cue, text: `${name} (${groups})` }];
    });
    const kept = show.groups.filter((g) => g.keepLit).map((g) => g.name).join(", ");
    if (dark.length) out.push({ tone: "bad", key: "ready.darkCues", who: dark.map((d) => d.cue), text: t("ready.darkCues", { names: dark.slice(0, 5).map((d) => d.text).join(", ") + (dark.length > 5 ? ` +${dark.length - 5}` : "") }) });
    else if (kept) out.push({ tone: "good", key: "ready.litCues", text: t("ready.litCues", { names: kept }) });
  }
  // Panels: on USB, and on Wi-Fi when they asked in the last few seconds; any other panel this Mac has seen
  // (as Remote lists them) is not answering.
  const wifi = (status.wifiPanels ?? []).filter((p) => !status.panels.some((u) => u.id && u.id === p.id));
  const working = wifi.filter((p) => p.seconds < 5);
  const answeringIds = new Set([...status.panels, ...working].map((p) => p.id).filter(Boolean));
  const quiet = [
    ...wifi.filter((p) => p.seconds >= 5 && !(p.id && knownPanels.all[p.id])).map((p) => p.name || p.address),
    ...Object.values(knownPanels.all).filter((k) => !answeringIds.has(k.id)).map((k) => k.name || k.kind),
  ];
  const answering = status.panels.length + working.length;
  if (answering) out.push({ tone: "good", key: "ready.panelsGood", text: tn("ready.panelsGood", answering) });
  if (quiet.length) out.push({ tone: "bad", key: "ready.panelsQuiet", who: quiet, text: t("ready.panelsQuiet", { names: quiet.join(", ") }) });
  // The usual reason: last seen on USB with its Wi-Fi off, then unplugged or moved to a wall socket.
  const noWifi = Object.values(knownPanels.all).filter((k) => !answeringIds.has(k.id) && k.via === "usb" && k.wifiOff).map((k) => k.name || k.kind);
  if (noWifi.length) out.push({ tone: "note", key: "ready.panelsNoWifi", text: t("ready.panelsNoWifi", { names: noWifi.join(", ") }) });
  // A panel on a weak Wi-Fi signal (program 41 says it) is the likeliest to miss a tap during the service.
  const weak = working.filter((p) => p.signal != null && p.signal < -75).map((p) => p.name || p.address);
  if (weak.length) out.push({ tone: "bad", key: "ready.weakSignal", who: weak, text: t("ready.weakSignal", { names: weak.join(", ") }) });
  const web = status.web;
  out.push(web.state === "listening" ? { tone: "good", key: "ready.phoneGood", text: t("ready.phoneGood") } : web.state === "failed" ? { tone: "bad", key: "ready.phoneBad", text: t("ready.phoneBad") } : { tone: "note", key: "ready.phoneOff", text: t("ready.phoneOff") });
  const following = status.proPresenter;
  const rules = app.show.proPresenter.rules.length;
  if (following.link === "connected") out.push(rules ? { tone: "good", key: "ready.proPresenterGood", text: tn("ready.proPresenterGood", rules) } : { tone: "note", key: "ready.proPresenterNoRules", text: t("ready.proPresenterNoRules") });
  else if (following.link !== "off") out.push({ tone: "bad", key: "ready.proPresenterBad", text: t("ready.proPresenterBad", { reason: message(following.problem ?? "") || t("proPresenter.looking") }) });
  else if (rules) out.push({ tone: "note", key: "ready.proPresenterOff", text: t("ready.proPresenterOff") });
  const left = status.handover;
  if (left) out.push({ tone: "note", key: "handover.ready", text: t("handover.ready", { text: left.text }) });
  // What starts by the clock, so that a scene nobody pressed is no surprise.
  const { enabled, times } = app.show.clock;
  const next = status.clock?.next;
  if (enabled && next) {
    const what = next.rows.map((row) => times[row]).filter(Boolean).map((time) => named(time.action)).join(", ");
    out.push({ tone: next.skipped ? "note" : "good", key: "ready.clockSkipped", text: t(next.skipped ? "ready.clockSkipped" : "ready.clockNext", { what, when: moment(next.at) }) });
  } else if (times.length) out.push({ tone: "note", key: "ready.clockEmpty", text: t(enabled ? "ready.clockEmpty" : "ready.clockOff") });
  // The building's ordinary lights, once there are any.
  const building = features.on("building") ? status.building : undefined;
  if (building?.hubs.length) out.push({ tone: "good", key: "rooms.hubs", text: t("rooms.hubs", { names: building.hubs.map((hub) => hub.name || hub.id).join(", ") }) });
  else if (building?.lights.some((light) => !light.id.startsWith("ha:")) && !building.away.length) out.push({ tone: "bad", key: "rooms.title", text: `${t("rooms.title")}: ${t("rooms.noHub")}` });
  for (const hub of building?.away ?? []) out.push({ tone: "bad", key: `rooms.hubAway ${hub.name}`, text: `${hub.name}: ${t("rooms.hubAway")}` });
  const ha = building?.homeAssistant.status ?? "notConfigured";
  if (ha === "connected") out.push({ tone: "good", key: "ha.connected", text: `Home Assistant: ${t("ha.connected")}` });
  else if (ha !== "notConfigured") out.push({ tone: "bad", key: "ha.notReached", text: t("ha.notReached") });
  const silent = building ? building.lights.filter((light) => light.silent).map((light) => light.name || light.id) : [];
  if (silent.length) out.push({ tone: "bad", key: "rooms.silent", who: silent, text: t("ready.panelsQuiet", { names: silent.join(", ") }) });
  const midi = status.midi;
  if (midi.problem) out.push({ tone: "bad", key: "ready.midiBad", text: t("ready.midiBad", { reason: midi.problem }) });
  else if (midi.enabled && midi.sources.length) out.push({ tone: "good", key: "ready.midiGood", text: tn("ready.midiGood", midi.sources.length) });
  else out.push({ tone: "note", key: "ready.midiNoSource", text: midi.enabled ? t("ready.midiNoSource") : t("ready.midiOff") });
  return out;
}

/** When to look by itself. Kept on this Mac, like the list of its panels: another Mac with the same show has its own services. */
type Plan = { on: boolean; at: string; days: number[]; /** The day and time it last looked for. */ last?: string };
const KEY = "houselights.ready.plan";
/** Opened or woken later than this, it no longer looks: the service has begun. */
const LATE_MINUTES = 30;
/** Just opened or woken, the DMX interface and the panels on Wi-Fi need a moment before they count as missing. */
const SETTLE = 20_000;
/** After two hours the service is over: a panel that is unplugged then is nobody's trouble. */
const GONE_BY = 2 * 3600_000;

const dayOf = (d: Date) => `${d.getFullYear()}-${d.getMonth() + 1}-${d.getDate()}`;

function load(): Plan {
  const plan: Plan = { on: false, at: "08:30", days: [] };
  try {
    return { ...plan, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
  } catch {
    return plan;
  }
}

/** The same trouble still: for quiet panels, when one of those that were quiet then still is. */
const same = (had: Line, line: Line) => had.key === line.key && (!had.who || had.who.some((name) => line.who?.includes(name)));

class Ready {
  plan = $state<Plan>(load());
  /** While a check that ran by itself has something to say: when it ran, and what was wrong and still is. What goes
   *  wrong only later is left out: a Master turned down during the service is no trouble. */
  found = $state.raw<{ at: number; lines: Line[]; mac: Found } | null>(null);
  open = $state(false);
  #asked = 0;
  #awake = 0;
  #ticked = 0;
  /** Unknown at first: the count beside the menu bar icon outlives a window that loads again. */
  #told = -1;

  change(part: Partial<Plan>) {
    this.plan = { ...this.plan, ...part };
    try {
      localStorage.setItem(KEY, JSON.stringify(this.plan));
    } catch {
      // Storage full or blocked: it holds until LightUsher closes.
    }
  }

  /** Called with every piece of news from the engine: once a second at least, also while another app covers the window. */
  tick(now = new Date()) {
    if (Math.abs(now.getTime() - this.#ticked) > 10_000) this.#awake = now.getTime();
    this.#ticked = now.getTime();
    if (now.getTime() - this.#awake < SETTLE) return;
    const due = this.#due(now);
    if (due) {
      this.change({ last: due });
      void this.#look(now);
    } else if (this.found) this.#follow(now);
    else this.#tell(0, false);
  }

  /** The service to look for now, by its day and time, unless that was done. Yesterday's too: 23:50, and it is 00:05. */
  #due(now: Date): string | undefined {
    const { on, at, days, last } = this.plan;
    if (!on) return;
    const [hour, minute] = at.split(":").map(Number);
    for (const back of [0, 1]) {
      const time = new Date(now);
      time.setDate(now.getDate() - back);
      time.setHours(hour, minute, 0, 0);
      const late = now.getTime() - time.getTime();
      const name = `${dayOf(time)} ${at}`;
      if (late >= 0 && late < LATE_MINUTES * 60_000 && days.includes(time.getDay() || 7) && last !== name) return name;
    }
  }

  async #look(now: Date) {
    const mac = await askMac();
    this.#asked = now.getTime();
    const lines = readyLines(mac).filter((line) => line.tone === "bad");
    this.found = lines.length ? { at: now.getTime(), lines, mac } : null;
    this.#tell(lines.length, true);
  }

  /** Drops what has been put right, for good. */
  #follow(now: Date) {
    if (now.getTime() - this.found!.at > GONE_BY) return this.dismiss();
    if (now.getTime() - this.#asked > 60_000) {
      this.#asked = now.getTime();
      void askMac().then((mac) => this.found && (this.found = { ...this.found, mac }));
    }
    const { bad } = this;
    const lines = this.found!.lines.filter((had) => bad.some((line) => same(had, line)));
    if (lines.length < this.found!.lines.length) this.found = lines.length ? { ...this.found!, lines } : null;
    this.#tell(lines.length, false);
  }

  /** Beside the menu bar icon too, where it can be seen when ProPresenter covers the window. */
  #tell(count: number, first: boolean) {
    if (!first && count === this.#told) return;
    this.#told = count;
    void api.readyNotice(count, first);
  }

  /** What it found that is still wrong. */
  get bad(): Line[] {
    const { found } = this;
    return found ? readyLines(found.mac).filter((line) => line.tone === "bad" && found.lines.some((had) => same(had, line))) : [];
  }

  dismiss() {
    this.found = null;
    this.#tell(0, false);
  }
}
export const ready = new Ready();
