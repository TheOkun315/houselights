<script lang="ts">
  import { onMount, tick as flush, untrack } from "svelte";
  import ActionEditor from "../ActionEditor.svelte";
  import * as api from "../api";
  import { HOUSE_BUTTONS, PANEL_BUTTONS, STAGE } from "../api";
  import type { Action, Argument, LogEntry, Mapping, MidiMapping, PanelRole } from "../api";
  import { app, faderName, liveFaders, numberOf } from "../app.svelte";
  import { knownPanels } from "../knownPanels.svelte";
  import { kindOf, panelUpdates } from "../panelUpdates.svelte";
  import DraftInput from "../DraftInput.svelte";
  import ClockSection from "../ClockSection.svelte";
  import { features } from "../features.svelte";
  import HiddenHere from "../HiddenHere.svelte";
  import ProPresenterSection from "../ProPresenterSection.svelte";
  import Modal from "../Modal.svelte";
  import { t, tn, pieces, message } from "../i18n.svelte";
  import qrcode from "qrcode-generator";

  const osc = $derived(app.show.osc);
  const midi = $derived(app.show.midi);
  const midiLink = $derived(app.status.midi);
  const link = $derived(app.status.osc);
  const web = $derived(app.status.web);
  // A QR code of the phone page's address (never the PIN), so a volunteer points a camera instead of typing it.
  let qrChoice = $state(0);
  /** By the Mac's name, which stays when its address changes: for a phone's home screen. */
  let qrByName = $state(false);
  const qrAddress = $derived(web.state === "listening" && web.addresses.length ? `http://${(qrByName && web.name) || web.addresses[Math.min(qrChoice, web.addresses.length - 1)]}:${web.port}` : "");
  const qrSvg = $derived.by(() => {
    if (!qrAddress) return "";
    const code = qrcode(0, "M");
    code.addData(qrAddress);
    code.make();
    return code.createSvgTag({ cellSize: 4, margin: 2, scalable: true });
  });
  const webSettings = $derived(app.show.web);
  const webSetting = (part: object) => app.edit((s) => Object.assign(s.web, part));
  /** What happened to the panels when the PIN last changed. */
  let pinNote = $state("");
  // Panels on Wi-Fi carry the PIN: they get the new one first (over USB, or over Wi-Fi with the old one).
  async function changePin(pin: string) {
    const old = webSettings.pin;
    pinNote = "";
    // Before any panel is told.
    if (pin && pin === webSettings.messagePin) return void (app.problem = message("The PIN for messages only has to differ from the PIN"));
    // Also when the PIN was cleared first: panels on USB still get the new one (those on Wi-Fi need the old one to
    // be let in, so they are skipped then).
    if (pin && old !== pin && /^\d{4,8}$/.test(pin) && (app.status.panels.length || (app.status.wifiPanels ?? []).length)) {
      const note = await app.attempt(() => api.panelsNewPin(old, pin));
      // Refused (too easy to guess): keep the old PIN everywhere.
      if (note === undefined) return;
      pinNote = note;
    }
    webSetting({ pin });
  }
  const panels = $derived(app.status.panels);
  // A panel plugged in by USB uses that, not Wi-Fi, so it is listed once, with its USB line.
  const wifiPanels = $derived((app.status.wifiPanels ?? []).filter((w) => !panels.some((p) => p.wifi?.address === w.address)));
  const wifiWorking = $derived(wifiPanels.filter((p) => p.seconds < 5));
  const ago = (s: number) => (s < 90 ? t("remote.agoSeconds", { amount: s }) : s < 90 * 60 ? t("remote.agoMinutes", { amount: Math.round(s / 60) }) : s < 36 * 3600 ? t("remote.agoHours", { amount: Math.round(s / 3600) }) : t("remote.agoDays", { amount: Math.round(s / 86400) }));
  /** Every panel LightUsher knows, on USB or on Wi-Fi, as one list. */
  type AnyPanel = {
    key: string; device?: string; address?: string; kind: string; board: string; version: string;
    name: string; about: string; id: string; role: PanelRole; ota: boolean; working: boolean; seconds: number; usb?: (typeof panels)[number];
    /** Not answering: known from an earlier connection on this Mac, but gone now. */
    missing?: boolean;
    /** A missing panel last seen on USB with its Wi-Fi off: it cannot answer unplugged until it has Wi-Fi. */
    noWifi?: boolean;
    /** It has LightUsher's panel key (program 25 gets it over USB), or is too old to need it. */
    secured: boolean;
    /** Its Wi-Fi signal in dBm (program 41, on Wi-Fi). */
    signal?: number | null;
  };
  const livePanels = $derived<AnyPanel[]>([
    ...panels.map((p) => ({
      key: p.device, device: p.device, address: p.wifi?.address || undefined, kind: p.kind, board: p.board, version: p.version,
      name: p.name ?? "", about: p.about ?? "", id: p.id ?? "", role: p.role ?? "house", ota: p.ota ?? false, working: true, seconds: 0, usb: p, secured: true,
    })),
    ...wifiPanels.map((w) => ({
      key: w.address, address: w.address, kind: kindOf(w.board) ?? t("remote.kindPanel"), board: w.board, version: w.version,
      name: w.name ?? "", about: w.about ?? "", id: w.id ?? "", role: w.role ?? "house", ota: w.ota ?? false, working: w.seconds < 5, seconds: w.seconds,
      secured: Number(w.version) < 25 || (w.key ?? false), signal: w.signal,
    })),
  ]);

  const known = $derived(knownPanels.all);
  let clock = $state(Date.now());
  onMount(() => {
    const timer = setInterval(() => (clock = Date.now()), 5000);
    return () => clearInterval(timer);
  });
  const forget = (id: string) => knownPanels.forget(id);
  /** One row per panel: USB first, then Wi-Fi, then the ones not answering, a panel's chip ID never twice. */
  const allPanels = $derived.by<AnyPanel[]>(() => {
    const rows: AnyPanel[] = [];
    const ids = new Set<string>();
    // By name within each kind, so a row does not move under the pointer each time another panel answers.
    const answering = [...livePanels].sort((a, b) => Number(!!b.device) - Number(!!a.device) || Number(b.working) - Number(a.working)
      || a.name.localeCompare(b.name, undefined, { numeric: true }) || a.key.localeCompare(b.key));
    for (const p of answering) {
      if (p.id && ids.has(p.id)) continue;
      // A Wi-Fi panel gone quiet is shown below, from what this Mac remembers of it.
      if (!p.device && !p.working && p.id && known[p.id]) continue;
      if (p.id) ids.add(p.id);
      rows.push(p);
    }
    for (const k of Object.values(known)) {
      if (ids.has(k.id)) continue;
      rows.push({
        key: `known:${k.id}`, kind: k.kind, board: k.board, version: k.version, name: k.name, about: k.about, id: k.id, role: k.role,
        ota: false, working: false, seconds: Math.max(0, Math.round((clock - k.seen) / 1000)), secured: true, missing: true,
        noWifi: k.via === "usb" && k.wifiOff === true,
      });
    }
    return rows;
  });
  const missingPanels = $derived(allPanels.filter((p) => p.missing).length);
  let phonesOpen = $state(true);
  let panelsOpen = $state(true);
  let proPresenterOpen = $state(false);
  let clockOpen = $state(false);
  let midiOpen = $state(false);
  let oscOpen = $state(false);
  // Sound input for Listen and Follow (23 Dec): a microphone, an audio interface, or Dante (Dante Virtual Soundcard or
  // a Dante AVIO USB adapter appear here as inputs). Kept on this Mac, like the language.
  let soundOpen = $state(false);
  let soundInputs = $state<string[]>([]);
  let soundInput = $state(localStorage.getItem(api.INPUT_KEY) ?? "");
  let metering = $state(false);
  let meter = $state<[number, number, number]>([0, 0, 0]);
  let meterTimer: ReturnType<typeof setInterval> | undefined;
  $effect(() => {
    if (soundOpen && !soundInputs.length) api.songInputs().then((names) => (soundInputs = names));
  });
  // 4" panels on program 40 or later can lend their microphone to Follow (the ear sends beat figures, never sound).
  const earPanels = $derived.by(() => {
    const seen = new Map<string, string>();
    for (const p of [...app.status.panels, ...(app.status.wifiPanels ?? [])])
      if (p.board === "es3c40p" && Number(p.version) >= 40 && p.id && !seen.has(p.id)) seen.set(p.id, p.name || p.id);
    return [...seen].map(([id, name]) => ({ id, name }));
  });
  const soundInputName = $derived.by(() => {
    if (!soundInput.startsWith("panel:")) return soundInput || t("remote.soundInputDefault");
    const id = soundInput.slice(6);
    return t("remote.earPanel", { name: earPanels.find((p) => p.id === id)?.name ?? id });
  });
  function chooseInput(name: string) {
    soundInput = name;
    if (name) localStorage.setItem(api.INPUT_KEY, name);
    else localStorage.removeItem(api.INPUT_KEY);
    if (metering) startMeter();
  }
  async function startMeter() {
    if (!(await app.attempt(() => api.meterStart(soundInput || null).then(() => true)))) return;
    metering = true;
    clearInterval(meterTimer);
    meterTimer = setInterval(async () => {
      const now = await api.meterLevel();
      if (now) meter = now;
    }, 200);
  }
  async function stopMeter() {
    clearInterval(meterTimer);
    metering = false;
    meter = [0, 0, 0];
    await api.meterStop();
  }
  $effect(() => () => {
    // Leaving the Remote screen turns the meter off: it never keeps listening unseen.
    clearInterval(meterTimer);
    api.meterStop();
  });
  let groupsLoaded = $state(false);
  const groupKey = "houselights.remote.groups";
  // A hub whose USB is stuck shows under Zigbee hubs.
  const blankBoards = $derived((app.status.blankBoards ?? []).filter((b) => b.hub == null && !/^esp32c/.test(b.chip ?? "")));
  const installs = $derived(app.status.installs ?? {});
  const installingOn = (device?: string) => (device ? installs[device] && !installs[device].done : false);
  /** The new board whose install waits for a second click. */
  let confirmInstall = $state("");
  let panelNotes = $state<Record<string, { text: string; failed: boolean }>>({});
  /** Keep a panel's result beside that panel; another action cannot erase it. */
  /** A panel's name, description and location go together in one message, and the panel reports them back a moment
   *  later. Until it has, the next change starts from what was sent, not from the older report: otherwise renaming a
   *  panel and then changing its description quickly would put the old name back. */
  /** The building's rooms, and the one a room panel controls instead of the show. */
  const rooms = $derived([...new Set((app.status.building?.lights ?? []).map((l) => l.room).filter(Boolean))].sort((a, b) => a.localeCompare(b)));
  const roomOf = (id: string) => (id ? app.status.building?.panels[id.toUpperCase()] : undefined);
  async function changePlace(p: Parameters<typeof changeAbout>[0], role: PanelRole) {
    if (roomOf(p.id)) await app.attempt(() => api.panelRoom(p.id, null));
    if (p.role !== role) await changeAbout(p, t("remote.changeLocation"), { role });
  }

  type About = { name: string; about: string; role: PanelRole };
  let sentAbout = $state<Record<string, About>>({});
  $effect(() => {
    for (const [key, sent] of Object.entries(sentAbout)) {
      const p = allPanels.find((x) => x.key === key);
      if (!p || (p.name === sent.name && p.about === sent.about && p.role === sent.role)) delete sentAbout[key];
    }
  });
  async function changeAbout(p: AnyPanel, label: string, change: Partial<About>) {
    const next = { ...(sentAbout[p.key] ?? { name: p.name, about: p.about, role: p.role }), ...change };
    sentAbout[p.key] = next;
    const done = await panelAction(p.key, label, () => api.panelAbout(p, next.name, next.about, next.role));
    if (!done && sentAbout[p.key] === next) delete sentAbout[p.key];
    return done;
  }
  /** "Find this panel" (panel program 43): its screen flashes for a few seconds. Over USB when it is plugged in, else
   *  by its chip ID over Wi-Fi. */
  const FIND_PROGRAM = 43;
  async function findPanel(p: AnyPanel, row: HTMLDetailsElement | null) {
    const sent = await panelAction(p.key, t("remote.findThisPanel"), () => api.panelFind(p.device ? { device: p.device } : { id: p.id }));
    if (!sent && row) row.open = true; // its note is inside the row
  }
  async function panelAction(key: string, label: string, action: () => Promise<unknown>, success = "") {
    delete panelNotes[key];
    try {
      await action();
      if (success) panelNotes[key] = { text: success, failed: false };
      return true;
    } catch (e) {
      panelNotes[key] = { text: t("remote.actionFailed", { label, error: message(String(e)) }), failed: true };
      return false;
    }
  }
  /** The programs for the boards with the usual ESP32 and its USB chip (CH340): a board that got the wrong one shows a
   *  dark or garbled screen, so after a USB install LightUsher asks, and offers the others (settings kept). */
  const SCREEN_PROGRAMS = ["cyd28", "cyd28-ili9341", "cyd24", "e32r40t"];
  const PROGRAM_KEYS: Record<string, string> = { cyd28: "remote.programCyd28", "cyd28-ili9341": "remote.programCyd28Ili9341", cyd24: "remote.programCyd24", e32r40t: "remote.programE32r40t" };
  let screenAsk = $state<Record<string, "ask" | "no">>({});
  /** Panels whose screen someone has said works, as "chip ID:board", kept on this Mac: a routine update of the same
   *  board's program cannot change the screen, so only a panel never confirmed with that program is asked again. */
  const SCREENS_KEY = "houselights.remote.screensConfirmed";
  let screensOk = $state<string[]>((() => { try { return JSON.parse(localStorage.getItem(SCREENS_KEY) ?? "[]"); } catch { return []; } })());
  const screenKey = (id: string, board: string) => `${id}:${board}`;
  function screenWorks(device: string, id: string, board: string) {
    delete screenAsk[device];
    if (!id || screensOk.includes(screenKey(id, board))) return;
    screensOk = [...screensOk, screenKey(id, board)];
    try { localStorage.setItem(SCREENS_KEY, JSON.stringify(screensOk)); } catch { /* storage full: asked again next time */ }
  }
  const doneSeen = new Set<string>();
  /** The board each panel said it was as its install began: an update that keeps the same board's program cannot
   *  break a screen that worked, so only an install that changes it (or a new board) asks. */
  const boardBefore: Record<string, string> = {};
  /** The last board and chip ID heard on each USB port, kept while the panel is away for its install. */
  const lastBoard: Record<string, string> = {};
  const lastId: Record<string, string> = {};
  /** The chip ID the question on each port is about: the panel installed, or the first one that answers after an
   *  install on a board with none yet. Another panel on that port later is not asked about the first one's screen,
   *  nor switched to another program by its answer (review 12). */
  const askId: Record<string, string> = {};
  $effect(() => {
    for (const p of panels) {
      if (!p.device) continue;
      if (p.board) lastBoard[p.device] = p.board;
      if (p.id) lastId[p.device] = p.id;
      if (!screenAsk[p.device] || !p.id) continue;
      if (!askId[p.device]) askId[p.device] = p.id;
      else if (askId[p.device] !== p.id) delete screenAsk[p.device];
    }
    // A board with no program on a port: a chip ID heard there before was another panel's (its USB chip gives its
    // own ID, or none).
    for (const b of blankBoards) lastId[b.device] = b.id;
  });
  let primed = false;
  $effect(() => {
    for (const [device, state] of Object.entries(installs)) {
      if (!state.done) {
        if (doneSeen.delete(device) || !(device in boardBefore)) {
          boardBefore[device] = lastBoard[device] ?? "";
          askId[device] = lastId[device] ?? "";
        }
      } else if (!doneSeen.has(device)) {
        doneSeen.add(device);
        // Installs that ended before this screen opened were asked about then.
        if (primed && !state.error && !state.silent) screenAsk[device] = "ask";
      }
    }
    primed = true;
  });
  /** Whether to ask about this panel's screen now: asked after its install, and not a routine update of a board that
   *  was already answering with the same program, nor a panel and board someone has already said works. */
  const asksScreen = (p: AnyPanel) =>
    !!p.device && !!screenAsk[p.device] && (!askId[p.device] || askId[p.device] === p.id)
    && (screenAsk[p.device] === "no" || (boardBefore[p.device] !== p.board && !(p.id && screensOk.includes(screenKey(p.id, p.board)))));
  async function switchProgram(device: string, board: string) {
    delete screenAsk[device];
    delete boardBefore[device]; // the next install changes the program on purpose: ask again after it
    await install(device, false, board);
  }
  async function install(device: string, fresh: boolean, board?: string) {
    confirmInstall = "";
    return await panelAction(device, t("remote.install"), () => api.installPanel(device, fresh, board));
  }
  let lockPins = $state<Record<string, string>>({});
  async function setLockPin(p: AnyPanel, pin: string) {
    if (await panelAction(p.key, pin ? t("remote.actionSetLockPin") : t("remote.actionPinLockOff"), () => api.panelLockPin(p, pin))) lockPins[p.key] = "";
  }
  const newest = $derived(app.status.panelProgram ?? 0);
  const needsUpdate = $derived(allPanels.filter((p) => !p.missing && p.version && Number(p.version) < newest).length);
  const needsKey = $derived(allPanels.filter((p) => !p.missing && !p.secured).length);
  let showPin = $state(false);
  const updatePanel = (address: string, board: string) =>
    panelAction(address, t("remote.actionUpdate"), () => panelUpdates.overWifi(address, board), t("remote.sentRestarts"));
  let wifiFor = $state("");
  let wifiNetwork = $state("");
  let wifiPassword = $state("");
  /** The panels' Wi-Fi kept in the Keychain (its name), so the next panel needs one click: Same Wi-Fi. */
  let savedWifi = $state<string | null>(null);
  let wifiRemember = $state(true);
  /** What the Keychain holds, asked rather than assumed: a save it refused leaves the old one (review 12). */
  const refreshSavedWifi = () => void api.panelWifiSaved().then((name) => (savedWifi = name), () => {});
  onMount(refreshSavedWifi);
  async function forgetWifi() {
    try { await api.panelWifiForget(); savedWifi = null; } catch { /* the Keychain said no: it stays */ }
  }
  const WIFI_STATE_KEYS: Record<string, string> = {
    off: "remote.wifiStateOff", joining: "remote.wifiStateJoining", ok: "remote.wifiStateOk",
    "no-network": "remote.wifiStateNoNetwork",
    "wrong-password": "remote.wifiStateWrongPassword",
    // A panel on USB does not use Wi-Fi, so it has not tried to reach LightUsher that way.
    "no-house": "remote.wifiStateNoHouse",
    "wrong-pin": "remote.wifiStateWrongPin", locked: "remote.wifiStateLocked",
  };
  function wifiText(p: (typeof panels)[number]) {
    if (!p.wifi) return t("remote.unknown");
    const state = WIFI_STATE_KEYS[p.wifi.state] ? t(WIFI_STATE_KEYS[p.wifi.state]) : p.wifi.state;
    return p.wifi.address ? t("remote.wifiAt", { state, network: p.wifi.network, address: p.wifi.address }) : p.wifi.network ? t("remote.wifiOn", { state, network: p.wifi.network }) : state;
  }
  // A panel on Wi-Fi only (program 26 and later): moved to another network over its current one, with the panel key.
  async function moveWifi(address: string) {
    if (await panelAction(address, t("remote.actionSetUpWifi"), () => api.panelWifiOverWifi(address, wifiNetwork, wifiPassword), t("remote.wifiMoving")))
      [wifiFor, wifiPassword] = ["", ""];
  }
  async function sendWifi(device: string) {
    if (await panelAction(device, t("remote.actionSetUpWifi"), () => api.panelWifi(device, wifiNetwork, wifiPassword, wifiRemember))) {
      if (wifiRemember && wifiNetwork) refreshSavedWifi();
      [wifiFor, wifiPassword] = ["", ""];
    }
  }
  const panelSettings = $derived(app.show.panel);
  const panelSetting = (part: object) => app.edit((s) => Object.assign(s.panel, part));
  const panelActions = $derived([
    { id: "@blackout", name: t("remote.blackout"), color: "#8f3038" },
    { id: "@panic", name: t("remote.panic"), color: "#ff5148" },
    // Only when ticked, never in Automatic (OPTIONAL_PANEL_ACTIONS in show.rs).
    { id: "@go", name: t("remote.goButton"), color: "#ffb84d" },
    { id: "@before", name: t("remote.beforeButton"), color: "#8fb7ff" },
    ...(app.show.safeLook ? [{ id: "@safe", name: t("remote.safeButton"), color: "#7fd6a4" }] : []),
    ...(app.show.fixtures.some((f) => f.house) ? [{ id: "@house", name: t("remote.houseButton"), color: "#ffd28a" }] : []),
    // The faders of Live (program 52); `panel_fader` in show.rs.
    ...liveFaders(app.show).map((id) => ({ id: id === STAGE ? STAGE : `@f.${id}`, name: t("remote.levelButton", { name: faderName(id) }), color: id === STAGE ? "#8fe0c8" : "#c8b6ff" })),
  ]);
  const optional = (id: string) => id.startsWith("@") && id !== "@blackout" && id !== "@panic";
  const availableButtons = $derived([...panelActions, ...app.show.scenes]);
  /** Actions first, then scenes, within the total for this panel kind. */
  const shownOn = (role: PanelRole) => {
    const ticked = (role === "booth" ? panelSettings.booth : panelSettings.scenes) ?? [];
    const most = ticked.length ? PANEL_BUTTONS : role === "house" ? HOUSE_BUTTONS : 12;
    return availableButtons.filter((s) => (ticked.length ? ticked.includes(s.id) : !optional(s.id))).slice(0, most).map((s) => s.id);
  };
  const onPanel = $derived({ house: shownOn("house"), booth: shownOn("booth") });
  const panelKey = (role: PanelRole) => role === "booth" ? "booth" : "scenes";
  function chooseButtons(role: PanelRole) {
    if (panelSettings[panelKey(role)]?.length) return;
    panelSetting({ [panelKey(role)]: onPanel[role] });
  }
  function restoreAutomatic(role: PanelRole) {
    panelSetting({ [panelKey(role)]: [] });
  }
  function buttonPages(role: PanelRole) {
    const shown = new Set(onPanel[role]);
    const scenes = availableButtons.filter((s) => shown.has(s.id));
    return Array.from({ length: Math.ceil(scenes.length / 12) }, (_, i) => scenes.slice(i * 12, (i + 1) * 12));
  }
  function tick(role: PanelRole, id: string, on: boolean) {
    const key = panelKey(role);
    const list = panelSettings[key] ?? [];
    const there = availableButtons.map((s) => s.id);
    const chosen = there.filter((sceneId) => list.includes(sceneId));
    if (on && chosen.length >= PANEL_BUTTONS) return;
    if (!on && chosen.length <= 1) return;
    // A fader that is off Live for now keeps its tick, as long as there is room for it.
    const away = list.filter((sceneId) => !there.includes(sceneId));
    panelSetting({ [key]: [...(on ? [...chosen, id] : chosen.filter((sceneId) => sceneId !== id)), ...away].slice(0, PANEL_BUTTONS) });
  }

  const setupSteps = $derived([t("remote.stepProgram"), t("remote.stepName"), t("remote.stepPhone"), t("remote.stepWifi"), t("remote.stepButtons"), t("remote.stepUnplug")]);
  let setupTarget = $state<{ device: string; id: string; kind: string } | null>(null);
  let setupOpen = $state(false);
  let setupStep = $state(0);
  let setupSending = $state(false);
  let setupConfirm = $state(false);
  let setupNote = $state("");
  let setupFailed = $state(false);
  let setupName = $state("");
  let setupAbout = $state("");
  let setupRole = $state<PanelRole>("house");
  let setupSavedRole = $state<PanelRole>("house");
  let setupNetwork = $state("");
  let setupPassword = $state("");
  // Empty until a panel has reported its Wi-Fi state; shown as "unknown" then.
  let setupLastWifi = $state("");
  let setupTestStarted = $state(0);
  let setupUsbAbsentAt = $state(0);
  let setupHeartbeatAt = $state(0);
  let setupNow = $state(Date.now());
  const setupUsb = $derived.by(() => {
    const target = setupTarget;
    return target ? panels.find((p) => p.device === target.device && (!target.id || p.id === target.id)) : undefined;
  });
  const setupBlank = $derived.by(() => {
    const target = setupTarget;
    return target ? blankBoards.find((b) => b.device === target.device && (!target.id || b.id === target.id)) : undefined;
  });
  const setupWifi = $derived(setupTarget?.id ? (app.status.wifiPanels ?? []).find((p) => p.id === setupTarget!.id) : undefined);
  const setupBusy = $derived(setupSending || !!installingOn(setupTarget?.device));
  const setupButtonRole = $derived(setupUsb?.role ?? setupWifi?.role ?? setupSavedRole);
  const setupConnected = $derived(!!setupHeartbeatAt && setupNow - setupHeartbeatAt < 5000 &&
    !panels.some((p) => p.id === setupTarget?.id || p.device === setupTarget?.device));
  const setupTimedOut = $derived(!!setupTestStarted && setupNow - setupTestStarted >= 120000);

  function openSetup(device: string, kind: string, id = "") {
    if (setupTarget?.device === device && (!id || !setupTarget.id || id === setupTarget.id)) {
      setupOpen = true;
      return;
    }
    setupTarget = { device, kind, id };
    const p = panels.find((p) => p.device === device && (!id || p.id === id));
    setupName = p?.name ?? "";
    setupAbout = p?.about ?? "";
    setupRole = setupSavedRole = p?.role ?? "house";
    setupNetwork = p?.wifi?.network ?? "";
    setupPassword = setupNote = "";
    setupFailed = setupConfirm = false;
    setupLastWifi = p ? wifiText(p) : "";
    setupTestStarted = setupUsbAbsentAt = setupHeartbeatAt = 0;
    setupStep = 0;
    setupOpen = true;
  }
  function closeSetup() {
    if (setupBusy) return;
    setupOpen = false;
    setupTarget = null;
    setupPassword = "";
    setupTestStarted = setupUsbAbsentAt = setupHeartbeatAt = 0;
  }
  function startSetupTest() {
    setupNow = Date.now();
    setupTestStarted = setupNow;
    setupUsbAbsentAt = setupHeartbeatAt = 0;
  }
  function goSetupStep(step: number) {
    if (setupBusy) return;
    setupNote = "";
    setupFailed = setupConfirm = false;
    setupPassword = "";
    setupStep = step;
    if (step === 1) {
      setupName = setupUsb?.name ?? setupName;
      setupAbout = setupUsb?.about ?? setupAbout;
      setupRole = setupUsb?.role ?? setupSavedRole;
    }
    if (step === 5) startSetupTest();
  }
  async function setupAction(label: string, action: () => Promise<unknown>, success: string) {
    if (setupBusy || !setupTarget) return false;
    setupSending = true;
    setupNote = "";
    try {
      const ok = await panelAction(setupTarget.device, label, action);
      setupFailed = !ok;
      setupNote = ok ? success : panelNotes[setupTarget.device]?.text ?? t("remote.actionFailedTryAgain", { label });
      return ok;
    } finally { setupSending = false; }
  }
  async function setupProgram() {
    if (!setupTarget || setupBusy) return;
    const fresh = !setupUsb && !!setupBlank;
    if ((!setupUsb && !fresh) || (fresh && !setupConfirm)) return;
    const device = setupTarget.device;
    setupConfirm = false;
    await setupAction(t("remote.install"), () => api.installPanel(device, fresh), t("remote.programSent"));
  }
  async function setupSaveAbout() {
    const p = setupUsb;
    if (!p || Number(p.version) < 11) return;
    const role = Number(p.version) >= 13 ? setupRole : p.role ?? "house";
    if (await setupAction(t("remote.saveNameAndPlace"), () => api.panelAbout({ device: p.device }, setupName, setupAbout, role), t("remote.nameAndPlaceSent"))) setupSavedRole = role;
  }
  async function setupSendWifi() {
    const p = setupUsb;
    if (!p || Number(p.version) < 4 || !setupNetwork.trim() || !webSettings.enabled || !webSettings.pin || web.state !== "listening") return;
    try {
      await setupAction(t("remote.actionSetUpWifi"), () => api.panelWifi(p.device, setupNetwork, setupPassword, true), t("remote.wifiSettingsSent"));
      if (setupNetwork) refreshSavedWifi();
    } finally { setupPassword = ""; }
  }
  async function setupShowSettings(destination: "phones" | PanelRole) {
    if (setupBusy) return;
    setupOpen = false;
    setupPassword = "";
    if (destination === "phones") phonesOpen = true;
    else panelsOpen = true;
    await flush();
    const section = document.getElementById(destination === "phones" ? "phone-remote-settings" : `panel-buttons-${destination}`);
    if (section instanceof HTMLDetailsElement) section.open = true;
    section?.scrollIntoView({ block: "nearest" });
    section?.querySelector<HTMLElement>("summary")?.focus();
  }
  // Observe actual status deliveries, never the clock timer: an old Wi-Fi row must not become
  // a new heartbeat just because the dialog has been open for another second.
  $effect(() => {
    const status = app.status;
    const usb = status.panels;
    const wifi = status.wifiPanels ?? [];
    untrack(() => {
      const target = setupTarget;
      if (!target) return;
      const p = usb.find((p) => p.device === target.device && (!target.id || p.id === target.id));
      if (p) {
        if (!target.id && p.id) target.id = p.id;
        setupLastWifi = wifiText(p);
        setupSavedRole = p.role ?? setupSavedRole;
      }
      if (setupStep !== 5 || !setupTestStarted) return;
      const now = Date.now();
      if (usb.some((p) => p.device === target.device || (!!target.id && p.id === target.id))) {
        setupUsbAbsentAt = setupHeartbeatAt = 0;
        return;
      }
      if (!setupUsbAbsentAt) setupUsbAbsentAt = now;
      const report = target.id ? wifi.find((w) => w.id === target.id) : undefined;
      if (!report || !Number.isFinite(report.seconds) || report.seconds < 0 || report.seconds >= 5) return;
      // seconds is rounded by the existing status API. Allow a full second of margin,
      // requiring a heartbeat after we observed the USB connection disappear.
      const heartbeat = now - report.seconds * 1000;
      if (heartbeat > setupUsbAbsentAt + 1000) setupHeartbeatAt = heartbeat;
    });
  });
  let log = $state<LogEntry[]>([]);

  onMount(() => {
    try {
      const saved = JSON.parse(localStorage.getItem(groupKey) ?? "null");
      if (saved && typeof saved === "object") {
        if (typeof saved.phones === "boolean") phonesOpen = saved.phones;
        if (typeof saved.panels === "boolean") panelsOpen = saved.panels;
        if (typeof saved.proPresenter === "boolean") proPresenterOpen = saved.proPresenter;
        if (typeof saved.clock === "boolean") clockOpen = saved.clock;
        if (typeof saved.midi === "boolean") midiOpen = saved.midi;
        if (typeof saved.osc === "boolean") oscOpen = saved.osc;
      }
    } catch { /* Storage can be unavailable in a web view. */ }
    groupsLoaded = true;
    const refresh = async () => (log = await api.oscLog());
    refresh();
    const timer = setInterval(refresh, 400);
    const updateTimer = setInterval(() => (setupNow = Date.now()), 500);
    return () => { clearInterval(timer); clearInterval(updateTimer); };
  });

  $effect(() => {
    if (!groupsLoaded) return;
    try { localStorage.setItem(groupKey, JSON.stringify({ phones: phonesOpen, panels: panelsOpen, proPresenter: proPresenterOpen, clock: clockOpen, midi: midiOpen, osc: oscOpen })); }
    catch { /* Keep the groups usable without storage. */ }
  });

  const setting = (part: object) => app.edit((s) => Object.assign(s.osc, part));
  const change = (i: number, part: Partial<Mapping>) => app.edit((s) => Object.assign(s.osc.mappings[i], part));

  function add(address: string) {
    const action: Action = app.show.scenes.length ? { do: "fireScene", scene: app.show.scenes[0].id, fade: null } : { do: "go" };
    app.edit((s) => s.osc.mappings.push({ address, argument: "button", action }));
  }

  let learning = $state<{ index: number; sequence: number } | null>(null);
  $effect(() => {
    const last = midiLink.lastMessage;
    if (learning && last && last.sequence !== learning.sequence) {
      const index = learning.index;
      learning = null;
      if (midi.mappings[index]) changeNote(index, { kind: last.kind, channel: last.channel, note: last.number });
    }
  });
  const changeNote = (i: number, part: Partial<MidiMapping>) => app.edit((s) => Object.assign(s.midi.mappings[i], part));

  function addNote(note: number, channel: number | null = null) {
    const action: Action = app.show.scenes.length ? { do: "fireScene", scene: app.show.scenes[0].id, fade: null } : { do: "go" };
    app.edit((s) => s.midi.mappings.push({ kind: "note", note, channel, action }));
  }

  /** "MIDI note 3, channel 1" → 3 */
  const noteOf = (e: LogEntry) => Number(e.message.match(/^MIDI note (\d+)/)?.[1] ?? NaN);
  const freeNote = () => [...Array(128).keys()].find((n) => !midi.mappings.some((m) => m.note === n)) ?? 0;
  const addressOf = (e: LogEntry) => e.message.split(" ")[0];
  const readsLevel = (a: Action) => "level" in a && a.level === null;
  const time = (ms: number) => new Date(ms).toLocaleTimeString([], { hour12: false });
</script>

{#snippet otherPrograms(device: string, board: string)}
  {#if SCREEN_PROGRAMS.includes(board)}{t("remote.tryProgram")}
    {#each SCREEN_PROGRAMS.filter((other) => other !== board) as other (other)}<button class="quiet" onclick={() => switchProgram(device, other)}>{t(PROGRAM_KEYS[other])}</button>{/each}
  {:else}{t("remote.onlyProgram")}{/if}
{/snippet}
{#snippet screenCheck(device: string, board: string, id: string)}
  {#if screenAsk[device] === "ask"}
    <b>{t("remote.screenCheck")}</b>
    <button class="quiet" onclick={() => screenWorks(device, id, board)}>{t("remote.screenYes")}</button>
    <button class="quiet" onclick={() => (screenAsk[device] = "no")}>{t("remote.screenNo")}</button>
    <span class="muted small">{t("remote.screenLater")}</span>
  {:else}
    {@render otherPrograms(device, board)}
    <button class="quiet" onclick={() => delete screenAsk[device]}>{t("remote.dismiss")}</button>
  {/if}
{/snippet}

{#snippet installLine(device: string | undefined)}
  {#if device && installs[device]}
    {const job = $derived(installs[device])}
    {#if !job.done}
      <span class="installing">{t("remote.installingProgram", { percent: job.percent })}<progress max="100" value={job.percent}></progress></span>
    {:else if job.error}
      <span class="failed">{message(job.error)}</span>
    {:else if job.silent}
      <span class="failed">{t("remote.installedSilent")}</span>
    {:else}
      <span class="listening">{t("remote.installedDone")}</span>
    {/if}
  {/if}
{/snippet}

{#snippet program(address: string | undefined, board: string, version: string, device?: string, ota = false)}
  {#if version && !installingOn(device)}
    <span class="program">
      {#if panelUpdates.updating[address ?? ""]}
        {t("remote.updatingWifi")}
      {:else if Number(version) >= newest}
        {t("remote.programNewest", { version })}
      {:else if device}
        {t("remote.programVersion", { version })} <button class="primary update" onclick={() => install(device, false)}>{t("remote.updateOverUsb", { newest })}</button>
        <span class="muted">{t("remote.keepsSettings")}</span>
      {:else if ((board === "es3c40p" && Number(version) >= 9) || ota) && address}
        {t("remote.programVersion", { version })} <button class="primary update" onclick={() => updatePanel(address, board)}>{t("remote.updateOverWifi", { newest })}</button>
      {:else}
        {t("remote.versionReady", { version, newest })}
      {/if}
    </span>
  {/if}
{/snippet}

{#if setupOpen && setupTarget}
  <Modal title={t("remote.setupThisPanel")} width={620} onclose={closeSetup} busy={setupBusy}
    onsubmit={() => { if (setupStep === 5) closeSetup(); else goSetupStep(setupStep + 1); }}
    submit={setupStep === 5 ? (setupConnected ? t("remote.finish") : t("remote.closeWithoutVerifying")) : t("remote.nextStep")}
    cancel={t("remote.close")} disabled={setupBusy}>
    <p class="muted small setup-identity">{setupTarget.kind} · {setupTarget.id ? t("remote.idLabel", { id: setupTarget.id }) : t("remote.waitingForId")}<br />{setupTarget.device}</p>
    <nav class="setup-steps" aria-label={t("remote.setupStepsLabel")}>
      {#each setupSteps as name, i (name)}
        <button type="button" class={{ current: setupStep === i }} aria-current={setupStep === i ? "step" : undefined}
          disabled={setupBusy} onclick={() => goSetupStep(i)}>{i + 1}. {name}</button>
      {/each}
    </nav>
    <h3>{setupStep + 1}. {setupSteps[setupStep]}</h3>
    {#if setupStep === 0}
      {#if setupUsb && newest > 0 && Number(setupUsb.version) >= newest}
        <p class="listening">{t("remote.upToDateVersion", { version: setupUsb.version })}</p>
      {:else if setupUsb}
        <p>{newest > 0 ? t("remote.versionAvailable", { version: setupUsb.version || t("remote.unknown"), newest }) : t("remote.versionWaiting", { version: setupUsb.version || t("remote.unknown") })}</p>
        <p class="muted">{t("remote.keepsSettingsNotDuring")}</p>
        <button type="button" class="primary" disabled={setupBusy || !newest} onclick={setupProgram}>{t("remote.updateOverUsbShort")}</button>
      {:else if setupBlank}
        <p>{setupBlank.known !== null && setupBlank.known !== undefined ? t("remote.blankNotAnswering") : t("remote.blankNoProgram")}</p>
        {#if setupConfirm}
          <p class="warn">{t("remote.replacesBoard")}</p>
          <div class="row">
            <button type="button" class="primary" disabled={setupBusy} onclick={setupProgram}>{t("remote.install")}</button>
            <button type="button" disabled={setupBusy} onclick={() => setupConfirm = false}>{t("remote.cancelInstall")}</button>
          </div>
        {:else}
          <button type="button" disabled={setupBusy} onclick={() => setupConfirm = true}>{setupBlank.known !== null && setupBlank.known !== undefined ? t("remote.installFromScratch") : t("remote.installProgram")}</button>
        {/if}
      {:else}
        <p>{t("remote.waitingUsb")}</p>
      {/if}
      <div aria-live="polite">{@render installLine(setupTarget.device)}</div>
    {:else if setupStep === 1}
      <label class="setup-field">{t("remote.name")} <input maxlength={24} bind:value={setupName} disabled={setupBusy} /></label>
      <label class="setup-field">{t("remote.description")} <input maxlength={60} bind:value={setupAbout} disabled={setupBusy} /></label>
      <label class="setup-field">{t("remote.place")}
        <select bind:value={setupRole} disabled={setupBusy || !setupUsb || Number(setupUsb.version) < 13}>
          <option value="house">{t("remote.house")}</option><option value="booth">{t("remote.soundBooth")}</option>
        </select>
      </label>
      <button type="button" disabled={setupBusy || !setupUsb || Number(setupUsb.version) < 11} onclick={setupSaveAbout}>{t("remote.saveNameAndPlace")}</button>
      {#if !setupUsb}<p class="muted">{t("remote.reconnectToSave")}</p>
      {:else if Number(setupUsb.version) < 13}<p class="muted">{t("remote.namesNeedProgram")}</p>{/if}
      <p class="muted small">{t("remote.skipLeavesUnsaved")}</p>
    {:else if setupStep === 2}
      <p>{t("remote.wifiPanelsNeedRemote")}</p>
      {#if !webSettings.pin}<p class="warn">{t("remote.remoteNoPin")}</p>{/if}
      {#if !webSettings.enabled}
        <p>{t("remote.remoteOff")}</p>
        <button type="button" disabled={setupBusy || !webSettings.pin} onclick={() => setupAction(t("remote.turnOnPhoneRemote"), async () => { await webSetting({ enabled: true }); }, t("remote.remoteEnabled"))}>{t("remote.turnOnPhoneRemote")}</button>
      {:else if web.state === "failed"}
        <p class="failed">{t("remote.remoteFailed", { reason: message(web.reason) })}</p>
      {:else if web.state === "listening" && webSettings.pin}
        <p class="listening">{t("remote.remoteOnPinSet")}</p>
      {:else}<p class="muted">{t("remote.waitingRemote")}</p>{/if}
      <button type="button" class="quiet" disabled={setupBusy} onclick={() => setupShowSettings("phones")}>{t("remote.openPhonesSettings")}</button>
      <p class="muted small">{t("remote.continueAfterPin")}</p>
    {:else if setupStep === 3}
      <p>{#each pieces("remote.useWifi24") as piece}{#if piece.slot === "band"}<b>{t("remote.ghz24")}</b>{:else}{piece.text}{/if}{/each}</p>
      <label class="setup-field">{t("remote.networkName")} <input bind:value={setupNetwork} disabled={setupBusy} autocomplete="off" /></label>
      <label class="setup-field">{t("remote.wifiPassword")} <input type="password" bind:value={setupPassword} disabled={setupBusy} autocomplete="off" /></label>
      <button type="button" class="primary" disabled={setupBusy || !setupUsb || Number(setupUsb.version) < 4 || !setupNetwork.trim() || !webSettings.enabled || !webSettings.pin || web.state !== "listening"} onclick={setupSendWifi}>{t("remote.sendToThisPanel")}</button>
      {#if !setupUsb}<p class="warn">{t("remote.reconnectSamePanel")}</p>
      {:else if Number(setupUsb.version) < 4}<p class="warn">{t("remote.updateProgramFirst")}</p>{/if}
      {#if !webSettings.enabled || !webSettings.pin || web.state !== "listening"}<p class="warn">{t("remote.finishRemoteFirst")}</p>{/if}
      <p class="muted small">{t("remote.sentOverUsb")}</p>
      <p class="muted small">{t("remote.lastWifiState", { state: setupLastWifi || t("remote.wifiNoState") })}</p>
    {:else if setupStep === 4}
      <p><b>{setupButtonRole === "house" ? t("remote.housePanels") : t("remote.boothPanels")}</b> · {(panelSettings[panelKey(setupButtonRole)] ?? []).length ? t("remote.chosenButtons") : t("remote.automaticAnd", { count: (setupButtonRole === "house" ? HOUSE_BUTTONS : 12) - 2 })}</p>
      <ol class="setup-buttons">
        {#each availableButtons.filter((s) => onPanel[setupButtonRole].includes(s.id)) as scene (scene.id)}<li>{scene.name}</li>
        {:else}<li>{t("remote.noSavedButtons")}</li>{/each}
      </ol>
      <p class="muted small">{t("remote.choicesApply")}</p>
      <button type="button" class="quiet" disabled={setupBusy} onclick={() => setupShowSettings(setupButtonRole)}>{t("remote.openButtonList")}</button>
    {:else}
      <p><b>{t("remote.unplugCable")}</b></p>
      <div role="status">
        {#if setupConnected}<p class="listening"><b>{t("remote.connectedOverWifi")}</b></p><p class="muted small">{t("remote.idReported")}</p>
        {:else if !setupTarget.id}<p class="warn">{t("remote.noIdReported")}</p>
        {:else if setupTimedOut}
          <p class="warn">{t("remote.noHeartbeat", { state: setupLastWifi || t("remote.wifiNoState") })}</p>
          <p>{t("remote.checkCharger")}</p>
        {:else}
          <p>{setupUsb ? t("remote.waitingDisconnect") : t("remote.waitingReport")}</p>
          <p class="muted small">{t("remote.checksTwoMinutes")}</p>
        {/if}
      </div>
      {#if setupTimedOut && !setupConnected}<button type="button" disabled={setupBusy} onclick={startSetupTest}>{t("remote.tryUnplugAgain")}</button>{/if}
    {/if}
    {#if setupNote}<p class={{ failed: setupFailed }} role="status">{setupNote}</p>{/if}
    <div class="row">
      {#if setupStep > 0}<button type="button" class="quiet" disabled={setupBusy} onclick={() => goSetupStep(setupStep - 1)}>{t("remote.back")}</button>{/if}
      <button type="button" class="quiet" disabled={setupBusy} onclick={() => { if (setupStep === 5) closeSetup(); else goSetupStep(setupStep + 1); }}>{setupStep === 5 ? t("remote.skipTestClose") : t("remote.skipStep")}</button>
      {#if setupBusy}<span class="muted" role="status">{setupSending ? t("remote.sending") : t("remote.installingLeave")}</span>{/if}
    </div>
  </Modal>
{/if}

{#if setupTarget && !setupOpen}
  <p class="row setup-resume"><span>{t("remote.panelSetupLine", { kind: setupTarget.kind, id: setupTarget.id || setupTarget.device })}</span><button onclick={() => setupOpen = true}>{t("remote.continueSetup")}</button><button class="quiet" disabled={setupBusy} onclick={closeSetup}>{t("remote.endSetup")}</button></p>
{/if}

<div class="layout">
  <!-- Scrolls on its own: opened panel rows and lists can make it taller than the window. -->
  <section class="panel scroll">
    <details id="phone-remote-settings" class="group" bind:open={phonesOpen}>
      <summary class="row">
        <h2>{t("remote.phonesAndTablets")}</h2>
        <span class={web.state === "failed" ? "failed" : web.state === "listening" ? "listening" : "off"}>
          {web.state === "listening" ? t("remote.on") : web.state === "failed" ? t("remote.failedReason", { reason: message(web.reason) }) : t("remote.off")}
        </span>
        <span class="muted small group-status">
          {web.state === "listening" ? (web.addresses.length ? web.addresses.map((address) => `http://${address}:${web.port}`).join(` ${t("remote.or")} `) : t("remote.addressUnavailable", { port: web.port })) : t("remote.portNumber", { port: webSettings.port })}
          · {webSettings.pin ? t("remote.pinSet") : t("remote.pinNeeded")}
        </span>
      </summary>
    <div class="row">
      <label class="row" title={webSettings.pin ? "" : t("remote.choosePinFirst")}><input type="checkbox" checked={webSettings.enabled} disabled={!webSettings.pin} onchange={(e) => webSetting({ enabled: e.currentTarget.checked })} /> {t("remote.on")}</label>
      <label class="row">{t("remote.pin")} <DraftInput class="pin" type={showPin ? "text" : "password"} autocomplete="off" inputmode="numeric" maxlength={8} placeholder={t("remote.pinPlaceholder")} aria-label={t("remote.webRemotePin")} owner="web" value={webSettings.pin}
        save={(_, pin) => changePin(pin.trim())} /></label>
      <!-- Enter or a click elsewhere saves too; the button says so plainly. -->
      <button onclick={() => app.commitTyping()}>{t("remote.savePin")}</button>
      <!-- Hidden by default: the booth screen is in view of the room. -->
      <button class="quiet" aria-pressed={showPin} onclick={() => (showPin = !showPin)}>{showPin ? t("remote.hide") : t("remote.show")}</button>
      <label class="row">{t("remote.port")} <input type="number" min="1024" max="65535" value={webSettings.port} onchange={(e) => webSetting({ port: Math.min(65535, Math.max(1024, Math.round(numberOf(e) ?? 7701))) })} /></label>
    </div>
    <label class="row small" title={t("remote.phoneCuesHelp")}><input type="checkbox" checked={webSettings.cues ?? false} onchange={(e) => webSetting({ cues: e.currentTarget.checked })} /> {t("remote.phoneCues")}</label>
    <label class="row small" title={t("remote.phoneMessagesHelp")}><input type="checkbox" checked={webSettings.messages ?? false} onchange={(e) => webSetting({ messages: e.currentTarget.checked })} /> {t("remote.phoneMessages")}</label>
    {#if webSettings.messages}
      <label class="row small" title={t("remote.messagePinHelp")}>{t("remote.messagePin")} <DraftInput class="pin" type={showPin ? "text" : "password"} autocomplete="off" inputmode="numeric" maxlength={8} placeholder={t("remote.pinPlaceholder")} aria-label={t("remote.messagePin")} owner="web" value={webSettings.messagePin ?? ""}
        save={(_, pin) => webSetting({ messagePin: pin.trim() })} /><span class="muted">{t("remote.messagePinHelp")}</span></label>
    {/if}
    {#if web.state === "listening"}
      <p class="small">
        {#each pieces("remote.openAddress") as piece}{#if piece.slot === "addresses"}{#each web.addresses as address, i (address)}{i ? ` ${t("remote.or")} ` : ""}<b class="address">http://{address}:{web.port}</b>{:else}<b>{t("remote.thisMacAddress", { port: web.port })}</b>{/each}{:else}{piece.text}{/if}{/each}
      </p>
      {#if qrSvg}
        <div class="row qr-row">
          <div class="qr" role="img" aria-label={t("remote.qrLabel", { address: qrAddress })}>{@html qrSvg}</div>
          <p class="small">{t("remote.qrHelp")}
            {#if web.addresses.length > 1}<br />{t("remote.moreAddresses")}
              {#each web.addresses as address, i (address)}{#if qrByName || i !== Math.min(qrChoice, web.addresses.length - 1)}<button class="quiet" onclick={() => { qrChoice = i; qrByName = false; }}>{address}</button>{/if}{/each}{/if}
            <br /><button class="quiet" onclick={() => navigator.clipboard?.writeText(qrAddress)}>{t("remote.copyAddress")}</button>
            <br /><br />{t("remote.homeScreen")}
            {#if web.name}{t("remote.homeScreenName", { address: `http://${web.name}:${web.port}` })}
              <button class="quiet" aria-pressed={qrByName} onclick={() => (qrByName = !qrByName)}>{t(qrByName ? "remote.codeByNumber" : "remote.codeByName")}</button>{/if}
          </p>
        </div>
      {/if}
    {:else}
      <p class="muted small">{t("remote.phonesIntro")}</p>
    {/if}

    {#if pinNote}<p class="small pin-note">{message(pinNote)}</p>{/if}

    </details>

    <details class="group" bind:open={panelsOpen}>
      <summary class="row">
        <h2>{t("remote.touchPanels")}</h2>
        <span class={panels.length || wifiWorking.length ? "listening" : "off"}>
          {t("remote.connectedCount", { count: allPanels.filter((p) => p.working).length })}
        </span>
        {#if missingPanels}<span class="bad-text small">{t("remote.notAnsweringCount", { count: missingPanels })}</span>{/if}
        <span class="muted small group-status">{needsUpdate ? t("remote.needUpdate", { count: needsUpdate }) : t("remote.upToDate")} · {needsKey ? t("remote.needKey", { count: needsKey }) : t("remote.keyOk")}</span>
        <span class="grow"></span>
        {#if panelUpdates.active}
          <button class="quiet installing" onclick={(e) => { e.preventDefault(); panelUpdates.review(); }}>{t("remote.updatingPanels")}</button>
        {:else if panelUpdates.outdated.length}
          <button class="primary update"
            onclick={(e) => { e.preventDefault(); panelUpdates.review(); }}>{t("remote.reviewUpdates", { count: panelUpdates.outdated.length })}</button>
        {/if}
      </summary>
      <div class="row">
        <label class="row" title={t("remote.panelsOffHelp")}><input type="checkbox" checked={panelSettings.enabled} onchange={(e) => panelSetting({ enabled: e.currentTarget.checked })} /> {t("remote.on")}</label>
        <label class="row">{t("remote.brightness")} <input type="range" class="small-range" min="10" max="100" step="5" value={panelSettings.brightness} onchange={(e) => panelSetting({ brightness: Math.round(numberOf(e) ?? 60) })} /></label>
        <label class="row"><input type="checkbox" checked={panelSettings.upsideDown} onchange={(e) => panelSetting({ upsideDown: e.currentTarget.checked })} /> {t("remote.upsideDown")}</label>
        <label class="row" title={t("remote.dimHelp")}><input type="checkbox" checked={panelSettings.dim ?? true} onchange={(e) => panelSetting({ dim: e.currentTarget.checked })} /> {t("remote.dim")}</label>
      </div>
      <p class="muted small">
        {t("remote.panelsIntro")}
      </p>

      {#each blankBoards as b (b.device)}
        <!-- A board that is quiet on USB: a new one, or a panel LightUsher knows whose USB connection is stuck. -->
        {const known = $derived(b.known ?? (b.id ? allPanels.find((p) => p.id === b.id)?.name ?? (allPanels.some((p) => p.id === b.id) ? "" : null) : null))}
        <div class="panel-row new-board">
          <div class="row">
            <i class="dot"></i>
            {#if known !== null && known !== undefined}
              <b>{known || t("remote.aKind", { kind: message(b.kind) })}</b>
              <span class="failed">{t("remote.pluggedNotAnswering")}</span>
            {:else}
              <b>{t("remote.newKind", { kind: message(b.kind) })}</b>
              <span class="muted">{t("remote.onUsbNoProgram")}</span>
            {/if}
            <span class="grow"></span>
            <button class="quiet" disabled={!!installingOn(b.device)} onclick={() => openSetup(b.device, b.kind, b.id)}>{t("remote.setupThisPanel")}</button>
            {#if installingOn(b.device)}
              {@render installLine(b.device)}
            {:else if known !== null && known !== undefined && confirmInstall !== b.device}
              <button class="quiet" onclick={() => (confirmInstall = b.device)}>{t("remote.installFromScratch")}</button>
            {:else if confirmInstall === b.device}
              <span class="muted">{t("remote.replacesBoard")}</span>
              <button class="primary update" onclick={() => install(b.device, true)}>{t("remote.install")}</button>
              <button class="quiet" onclick={() => (confirmInstall = "")}>{t("remote.cancel")}</button>
            {:else}
              <button class="primary update" onclick={() => (confirmInstall = b.device)}>{t("remote.installProgram")}</button>
            {/if}
          </div>
          {#if !installingOn(b.device)}
            <!-- b.kind is the engine's own English name for the board, so this test stays on it in every language. -->
            <p class="muted small">{@render installLine(b.device)}
              {#if b.kind === "2.8-inch panel"}
                <span class="ask">{t("remote.garbled")} <button class="quiet" onclick={() => install(b.device, true, "cyd28-ili9341")}>{t("remote.otherChip")}</button></span>
                <span class="ask">{t("remote.is24")} <button class="quiet" onclick={() => install(b.device, true, "cyd24")}>{t("remote.install24")}</button></span>
                <span class="ask">{t("remote.is4e")} <button class="quiet" onclick={() => install(b.device, true, "e32r40t")}>{t("remote.install4e")}</button></span>
              {/if}
              {#if known === null || known === undefined}<button class="quiet" onclick={() => { features.set("building", true); app.tab = "Building"; }}>{t("hubs.orHub", { section: t("tabs.building") })}</button>{/if}
            </p>
          {/if}
          {#if panelNotes[b.device]}<p role="status" class={{ failed: panelNotes[b.device].failed }}>{panelNotes[b.device].text} <button class="quiet" onclick={() => delete panelNotes[b.device]}>{t("remote.dismiss")}</button></p>{/if}
        </div>
      {/each}

      {#each allPanels as p (p.key)}
        <details class="panel-row">
          <summary>
            <i class={["dot", { good: p.working }]}></i>
            <b>{p.name || t("remote.unnamedKind", { kind: message(p.kind) })}</b>
            {#if p.about}<span class="muted">{p.about}</span>{/if}
            <span class="grow"></span>
            <span class={p.missing ? "bad-text" : "muted"}>{p.device ? "USB" : p.working ? "Wi-Fi" : p.missing ? t("remote.notAnsweringSeen", { ago: ago(p.seconds) }) : t("remote.wifiLastHeard", { ago: ago(p.seconds) })}</span>
            {#if !p.device && p.working && p.signal != null}<span class={["signal", api.signalWord(p.signal)]} title={t("remote.signalDbm", { dbm: p.signal })}>{t(`remote.signal.${api.signalWord(p.signal)}`)}</span>{/if}
            {#if p.missing}<button class="quiet" onclick={(e) => { e.preventDefault(); forget(p.id); }}>{t("remote.remove")}</button>{/if}
            {#if p.device && p.usb?.wifi?.state === "off" && Number(p.version) >= 4}
              <!-- Unplugged from this Mac, a panel with no Wi-Fi does nothing (Lobby, moved to a wall socket): say so before it moves. -->
              <span class="tag warn-tag" title={t("remote.noWifiTagHint")}>{t("remote.noWifiTag")}</span>
              {#if savedWifi}<button class="quiet" disabled={!!installingOn(p.device)} onclick={(e) => { e.preventDefault(); panelAction(p.key, t("remote.actionSetUpWifi"), () => api.panelWifiSame(p.key), t("remote.wifiSettingsSent")); }}>{t("remote.sameWifi", { network: savedWifi })}</button>{/if}
            {/if}
            {#if Number(p.version) >= 13}<span class="tag">{roomOf(p.id) ?? (p.role === "booth" ? t("remote.booth") : t("remote.house"))}</span>{/if}
            {#if p.version}<span class="tag version">v{p.version}</span>{/if}
            {#if p.version && Number(p.version) < newest}<span class="tag update-tag">{t("remote.updateTag")}</span>{/if}
            {#if !p.missing && p.working && (p.device || p.id)}
              {const canFind = $derived(Number(p.version) >= FIND_PROGRAM)}
              <button class="quiet" disabled={!canFind || !!installingOn(p.device)} title={canFind ? t("remote.findThisPanelHint") : t("remote.findNeedsUpdate")}
                onclick={(e) => { e.preventDefault(); findPanel(p, e.currentTarget.closest("details")); }}>{t("remote.findThisPanel")}</button>
            {/if}
            {#if p.device}<button class="quiet" disabled={!!installingOn(p.device)} onclick={(e) => { e.preventDefault(); openSetup(p.device!, p.kind, p.id); }}>{t("remote.setupThisPanel")}</button>{/if}
          </summary>
          <div class="panel-body">
            {#if p.missing}
              {#if p.noWifi}
                <!-- The likeliest cause first: it was on USB with no Wi-Fi, then unplugged (or moved to a wall socket). -->
                <p class="first-fix">{#each pieces("remote.missingNoWifi", { kind: message(p.kind) }) as piece}{#if piece.slot === "fix"}<b>{savedWifi ? t("remote.sameWifi", { network: savedWifi }) : t("remote.setUpWifi")}</b>{:else}{piece.text}{/if}{/each}</p>
              {/if}
              <p>{#each pieces("remote.missingHelp") as piece}{#if piece.slot === "remove"}<b>{t("remote.remove")}</b>{:else}{piece.text}{/if}{/each}</p>
              <p class="muted">{#each pieces("remote.missingInfo", { kind: message(p.kind), version: p.version }) as piece}{#if piece.slot === "id"}<span class="selectable">{p.id}</span>{:else}{piece.text}{/if}{/each}</p>
            {:else}
            {#if Number(p.version) >= 11}
              <div class="row">
                <label class="row">{t("remote.name")} <DraftInput maxlength={24} placeholder={t("remote.namePlaceholder")} aria-label={t("remote.panelName")} owner={`name-${p.key}`} value={p.name}
                  save={(_, name) => changeAbout(p, t("remote.changeName"), { name })} /></label>
                <label class="row grow">{t("remote.description")} <DraftInput class="grow" maxlength={60} placeholder={t("remote.descriptionPlaceholder")} aria-label={t("remote.panelDescription")} owner={`about-${p.key}`} value={p.about}
                  save={(_, about) => changeAbout(p, t("remote.changeDescription"), { about })} /></label>
              </div>
              {#if Number(p.version) >= 13}
                <div class="row">
                  {t("remote.where")}
                  {#each [["house", t("remote.house")], ["booth", t("remote.soundBooth")]] as [value, label] (value)}
                    <button class={{ on: !roomOf(p.id) && p.role === value }} aria-pressed={!roomOf(p.id) && p.role === value} onclick={() => changePlace(p, value as PanelRole)}>{label}</button>
                  {/each}
                  {#if p.id && (rooms.length || roomOf(p.id))}
                    <select class={{ on: roomOf(p.id) }} aria-label={t("rooms.room")} value={roomOf(p.id) ?? ""} onchange={(e) => app.attempt(() => api.panelRoom(p.id, e.currentTarget.value || null))}>
                      <option value="">{t("remote.aRoom")}</option>
                      {#each [...new Set([...rooms, roomOf(p.id) ?? ""])].filter(Boolean) as room (room)}<option value={room}>{room}</option>{/each}
                    </select>
                  {:else if p.id && features.on("building")}
                    <button onclick={() => app.say(t("remote.noRooms", { rooms: t("tabs.building") }))}>{t("remote.aRoom")}</button>
                  {/if}
                  <span class="muted">{roomOf(p.id) ? t("remote.showsRoom") : p.role === "booth" ? t("remote.showsBooth") : t("remote.showsHouse")}</span>
                </div>
              {/if}
              <form class="row" onsubmit={(e) => { e.preventDefault(); setLockPin(p, lockPins[p.key] ?? ""); }}>
                {t("remote.lockPin")}
                <input class="lock-pin" type="password" inputmode="numeric" maxlength={4} placeholder={t("remote.fourDigits")} autocomplete="off" aria-label={t("remote.newLockPin")}
                  value={lockPins[p.key] ?? ""} oninput={(e) => (lockPins[p.key] = e.currentTarget.value.replace(/\D/g, ""))} />
                <button disabled={(lockPins[p.key] ?? "").length !== 4}>{t("remote.setAndLock")}</button>
                <button type="button" class="quiet" onclick={() => setLockPin(p, "")}>{t("remote.turnLockOff")}</button>
                <span class="muted">{t("remote.overridesPin")}</span>
              </form>
            {:else if p.version}
              <p class="muted">{t("remote.namesComeWith11")}</p>
            {/if}
            {#if p.usb}
              <div class="row wifi">
                <span>{#each pieces("remote.wifiLine") as piece}{#if piece.slot === "state"}<b>{wifiText(p.usb)}</b>{:else}{piece.text}{/if}{/each}</span>
                {#if Number(p.version) >= 4}
                  <button class="quiet" onclick={() => (wifiFor = wifiFor === p.key ? "" : p.key)}>{p.usb.wifi?.state && p.usb.wifi.state !== "off" ? t("remote.changeWifi") : t("remote.setUpWifi")}</button>
                  {#if p.usb.wifi?.state && p.usb.wifi.state !== "off"}<button class="quiet" onclick={() => panelAction(p.key, t("remote.turnWifiOff"), () => api.panelWifi(p.key, "", ""))}>{t("remote.turnWifiOff")}</button>{/if}
                  {#if savedWifi && p.usb.wifi?.network !== savedWifi}<button class="primary" onclick={() => panelAction(p.key, t("remote.actionSetUpWifi"), () => api.panelWifiSame(p.key), t("remote.wifiSettingsSent"))}>{t("remote.sameWifi", { network: savedWifi })}</button>{/if}
                {:else}
                  <span class="muted">{t("remote.noWifiProgram")}</span>
                {/if}
              </div>
              {#if wifiFor === p.key}
                <form class="row wifi" onsubmit={(e) => { e.preventDefault(); sendWifi(p.key); }}>
                  <input placeholder={t("remote.wifiNetwork")} aria-label={t("remote.wifiNetwork")} bind:value={wifiNetwork} />
                  <input type="password" placeholder={t("remote.wifiPassword")} aria-label={t("remote.wifiPassword")} bind:value={wifiPassword} autocomplete="off" />
                  <button class="primary" disabled={!wifiNetwork.trim()}>{t("remote.sendToPanel")}</button>
                  <span class="muted">{t("remote.goesStraight")}</span>
                  <label class="row small"><input type="checkbox" bind:checked={wifiRemember} /> {t("remote.keepWifi")}</label>
                  {#if savedWifi}<button type="button" class="quiet" onclick={forgetWifi}>{t("remote.forgetWifi", { network: savedWifi })}</button>{/if}
                </form>
              {/if}
            {:else if p.address && Number(p.version) >= 26 && p.secured}
              <div class="row wifi">
                <button class="quiet" onclick={() => (wifiFor = wifiFor === p.key ? "" : p.key)}>{t("remote.changeWifi")}</button>
              </div>
              {#if wifiFor === p.key}
                <form class="row wifi" onsubmit={(e) => { e.preventDefault(); moveWifi(p.address!); }}>
                  <input placeholder={t("remote.wifiNetwork")} aria-label={t("remote.wifiNetwork")} bind:value={wifiNetwork} />
                  <input type="password" placeholder={t("remote.wifiPassword")} aria-label={t("remote.wifiPassword")} bind:value={wifiPassword} autocomplete="off" />
                  <button class="primary" disabled={!wifiNetwork.trim()}>{t("remote.sendToPanel")}</button>
                  <span class="muted">{t("remote.wifiMoveNote")}</span>
                </form>
              {/if}
            {/if}
            {#if Number(p.version) >= 6 && p.address}
              <p class="muted">{#each pieces("remote.settingsPage") as piece}{#if piece.slot === "address"}<b class="selectable">http://{p.address}</b>{:else}{piece.text}{/if}{/each}</p>
            {/if}
            {#if !p.secured}
              <p class="warn small">{t("remote.plugInOnce")}</p>
            {/if}
            <p>{@render program(p.address, p.board, p.version, p.device, p.ota)}</p>
            <p>{@render installLine(p.device)}</p>
            {#if p.device && !installingOn(p.device) && SCREEN_PROGRAMS.includes(p.board)}<p class="muted small">{t("remote.wrongScreen")} {@render otherPrograms(p.device, p.board)}</p>{/if}
            {#if panelNotes[p.key]}<p role="status" class={{ failed: panelNotes[p.key].failed }}>{panelNotes[p.key].text} <button class="quiet" onclick={() => delete panelNotes[p.key]}>{t("remote.dismiss")}</button></p>{/if}
            {#if p.id}<p class="muted">{#each pieces("remote.kindId", { kind: message(p.kind) }) as piece}{#if piece.slot === "id"}<span class="selectable">{p.id}</span>{:else}{piece.text}{/if}{/each}</p>{/if}
            {/if}
          </div>
        </details>
        <!-- Outside the row, so the question shows while the row is closed. -->
        {#if asksScreen(p)}<div class="screen-check">{@render screenCheck(p.device!, p.board, p.id)}</div>{/if}
      {:else}
        <div class="no-panel"><img src="/art/empty-panel.png" alt="" width="150" height="100" /><p class="muted small">{t("remote.noPanelYet")}</p></div>
      {/each}

        {#each [["booth", t("remote.boothButtons"), 12], ["house", t("remote.houseButtons"), HOUSE_BUTTONS]] as [role, title, automaticCount] (role)}
          {const r = $derived(role as PanelRole)}
          {const list = $derived((r === "booth" ? panelSettings.booth : panelSettings.scenes) ?? [])}
          {const pages = $derived(buttonPages(r))}
          <details id={`panel-buttons-${r}`} class="panel-row list-row">
          <summary>
            <b>{title}</b>
            <span class="grow"></span>
            <span class="muted">{list.length ? t("remote.chooseButtonsShown", { count: onPanel[r].length }) : t("remote.automaticPlus", { count: Number(automaticCount) - 2 })}</span>
          </summary>
          <div class="panel-button-choice">
            <p class="muted small">{r === "house" ? t("remote.appliesHouse") : t("remote.appliesBooth")}</p>
            <p class="muted small">{t("remote.secondTap")}</p>
            <div class="panel-mode" role="group" aria-label={r === "house" ? t("remote.houseChoiceLabel") : t("remote.boothChoiceLabel")}>
              <label class="row"><input type="radio" name={`panel-choice-${r}`} checked={!list.length} onchange={() => restoreAutomatic(r)} /> {t("remote.automaticRadio", { count: Number(automaticCount) - 2 })}</label>
              <label class="row"><input type="radio" name={`panel-choice-${r}`} checked={!!list.length} onchange={() => chooseButtons(r)} /> {t("remote.chooseButtons")}</label>
            </div>
            {#if list.length}
              <p class="muted small">{t("remote.chooseUpTo", { count: PANEL_BUTTONS })}</p>
              <div class="panel-scenes">
                {#each availableButtons as s (s.id)}
                  {const ticked = $derived(list.includes(s.id))}
                  {const last = $derived(ticked && onPanel[r].length <= 1)}
                  <label class={["row", "tick", { shown: ticked, action: s.id.startsWith("@") }]} style:--color={s.color} title={last ? t("remote.keepOneHelp") : ""}>
                    <input type="checkbox" checked={ticked} disabled={last || (!ticked && onPanel[r].length >= PANEL_BUTTONS)} onchange={(e) => tick(r, s.id, e.currentTarget.checked)} />
                    {s.name}{#if last}<span class="muted">{t("remote.keepOne")}</span>{/if}
                  </label>
                {/each}
              </div>
              <div class="button-preview">
                <b>{t("remote.orderAndPages")}</b>
                <p class="muted small">{t("remote.perPage")}</p>
                <div class="preview-pages">
                  {#each pages as page, pageIndex (pageIndex)}
                    <div class="preview-page">
                      <b>{t("remote.pageNumber", { number: pageIndex + 1 })}</b>
                      <ol>
                        {#each page as scene (scene.id)}<li style:--color={scene.color}>{scene.name}</li>{/each}
                      </ol>
                    </div>
                  {:else}
                    <p class="muted small">{t("remote.noneInShow")}</p>
                  {/each}
                </div>
              </div>
              <button type="button" class="quiet" onclick={() => restoreAutomatic(r)}>{t("remote.backToAutomatic")}</button>
            {/if}
          </div>
          </details>
        {/each}
    </details>


    <ProPresenterSection bind:open={proPresenterOpen} />

    {#if features.on("times")}<ClockSection bind:open={clockOpen} />{:else}<div data-section="clock"><HiddenHere which="times" /></div>{/if}

    <details class="group" data-section="midi" bind:open={midiOpen}>
      <summary class="row">
        <h2>{t("remote.midiTitle")}</h2>
        <span class={midiLink.problem ? "failed" : midi.enabled ? "listening" : "off"}>
          {midiLink.problem ? message(midiLink.problem) : midi.enabled ? t("remote.listeningAs") : t("remote.off")}
        </span>
        <span class="muted small">{tn("remote.controlsMapped", midi.mappings.length)}</span>
      </summary>
      <div class="row">
        <label class="row"><input type="checkbox" checked={midi.enabled} onchange={(e) => app.edit((s) => (s.midi.enabled = e.currentTarget.checked))} /> {t("remote.on")}</label>
        <button onclick={() => addNote(freeNote())}>{t("remote.addMapping")}</button>
      </div>
      <p class="muted small">
        {t("remote.proPresenterHelp")}
      </p>
      {#each midiLink.sources as source (source.id)}
        <label class="row"><input type="checkbox" aria-label={t("remote.listenTo", { name: source.name })} checked={!midi.offSources?.includes(source.id)}
          onchange={(e) => { const on = e.currentTarget.checked; app.edit((s) => {
            s.midi.offSources ??= [];
            s.midi.offSources = on
              ? s.midi.offSources.filter((id) => id !== source.id)
              : [...new Set([...s.midi.offSources, source.id])];
          }); }} /> {t("remote.onSource", { name: source.name })}</label>
      {/each}
      <p class="muted small">{t("remote.ccHelp")}</p>
      {#if midiLink.lastMessage}
        <p class="small" aria-live="polite">{t(midiLink.lastMessage.kind === "control" ? "remote.lastReceivedCc" : "remote.lastReceivedNote", { number: midiLink.lastMessage.number, channel: midiLink.lastMessage.channel, value: midiLink.lastMessage.value })}</p>
      {:else}<p class="muted small">{t("remote.noMidiYet")}</p>{/if}
      {#if learning}<p role="status">{t("remote.moveControl")} <button onclick={() => learning = null}>{t("remote.cancelLearn")}</button></p>{/if}
      {#each midi.mappings as m, i (i)}
        <div class="mapping">
          <select aria-label={t("remote.midiMessageType")} value={m.kind ?? "note"} onchange={(e) => changeNote(i, { kind: e.currentTarget.value as "note" | "control" })}>
            <option value="note">{t("remote.notePad")}</option><option value="control">{t("remote.controlChange")}</option>
          </select>
          <button onclick={() => learning = { index: i, sequence: midiLink.lastMessage?.sequence ?? 0 }}>{learning?.index === i ? t("remote.learning") : t("remote.learn")}</button>
          <label class="row">{t("remote.number")} <input type="number" min="0" max="127" aria-label={t("remote.midiNumber")} value={m.note} onchange={(e) => changeNote(i, { note: Math.min(127, Math.max(0, Math.round(numberOf(e) ?? 0))) })} /></label>
          <select aria-label={t("remote.midiChannel")} value={m.channel ?? 0} onchange={(e) => changeNote(i, { channel: Number(e.currentTarget.value) || null })}>
            <option value={0}>{t("remote.anyChannel")}</option>
            {#each Array.from({ length: 16 }, (_, c) => c + 1) as c (c)}<option value={c}>{t("remote.channelNumber", { number: c })}</option>{/each}
          </select>
          <ActionEditor action={m.action} onchange={(action) => changeNote(i, { action })} />
          <button class="quiet delete" onclick={() => { learning = null; app.edit((s) => s.midi.mappings.splice(i, 1)); }}>{t("remote.delete")}</button>
        </div>
      {/each}
    </details>

    <!-- While the microphone is being tested its stop stays in sight. -->
    {#if features.on("songs") || features.on("macros") || metering}
    <details class="group" bind:open={soundOpen}>
      <summary class="row">
        <h2>{t("remote.soundInput")}</h2>
        <span class="muted">{soundInputName}</span>
      </summary>
      <p class="muted small">{t("remote.soundInputHelp")}</p>
      <div class="row">
        <select aria-label={t("remote.soundInput")} value={soundInput} onchange={(e) => chooseInput(e.currentTarget.value)}>
          <option value="">{t("remote.soundInputDefault")}</option>
          {#each soundInputs as name (name)}<option value={name}>{name}</option>{/each}
          {#if earPanels.length || soundInput.startsWith("panel:")}
            <optgroup label={t("remote.earPanels")}>
              {#each earPanels as panel (panel.id)}<option value="panel:{panel.id}">{t("remote.earPanel", { name: panel.name })}</option>{/each}
              {#if soundInput.startsWith("panel:") && !earPanels.some((p) => `panel:${p.id}` === soundInput)}<option value={soundInput}>{soundInputName}</option>{/if}
            </optgroup>
          {/if}
        </select>
        {#if metering}
          <span class="meter" aria-hidden="true"><span style:width="{Math.min(100, Math.sqrt(meter[0]) * 140)}%"></span></span>
          <span class="muted small">{t("remote.channelsWithSound", { used: meter[1], all: meter[2] })}</span>
          <button onclick={stopMeter}>{t("remote.stopTest")}</button>
        {:else}
          <button onclick={startMeter}>{t("remote.testInput")}</button>
        {/if}
      </div>
      <p class="muted small">{t("remote.danteHelp")}</p>
      <p class="muted small">{t("remote.earHelp")}</p>
    </details>
    {/if}

    <details class="group" bind:open={oscOpen}>
      <summary class="row">
        <h2>OSC</h2>
        <span class={link.state}>{link.state === "listening" ? t("remote.oscOn", { port: link.port }) : link.state === "failed" ? t("remote.failedReason", { reason: message(link.reason) }) : t("remote.oscOff", { port: osc.port })}</span>
        {#if osc.network}<span class="warn small">{t("remote.networkNoPin")}</span>{/if}
      </summary>
    <div class="row">
      <label class="row"><input type="checkbox" checked={osc.enabled} onchange={(e) => setting({ enabled: e.currentTarget.checked })} /> {t("remote.on")}</label>
      <label class="row">{t("remote.port")} <input type="number" min="1" max="65535" value={osc.port} onchange={(e) => setting({ port: Math.min(65535, Math.max(1, Math.round(numberOf(e) ?? 7700))) })} /></label>
      <label class="row" title={t("remote.acceptHelp")}><input type="checkbox" checked={osc.network} onchange={(e) => setting({ network: e.currentTarget.checked })} /> {t("remote.acceptNetwork")}</label>
      {#if osc.network}<p class="warn small">{t("remote.oscNoPin")}</p>{/if}
    </div>

    <div class="row"><h2 class="grow">{t("remote.ownAddresses")}</h2><button onclick={() => add("/my/button")}>{t("remote.add")}</button></div>
    <div class="scroll">
      {#each osc.mappings as m, i (i)}
        <div class="mapping">
          <input aria-label={t("remote.oscAddress")} value={m.address} onchange={(e) => change(i, { address: e.currentTarget.value.trim() })} />
          <ActionEditor action={m.action} onchange={(action) => change(i, { action })} />
          {#if !readsLevel(m.action)}
            <select aria-label={t("remote.numberSent")} value={m.argument} onchange={(e) => change(i, { argument: e.currentTarget.value as Argument })}>
              <option value="button">{t("remote.ignoreWhenZero")}</option>
              <option value="fade">{t("remote.numberIsFade")}</option>
              <option value="ignore">{t("remote.ignoreNumber")}</option>
            </select>
          {/if}
          <button class="quiet delete" onclick={() => app.edit((s) => s.osc.mappings.splice(i, 1))}>{t("remote.delete")}</button>
        </div>
      {:else}
        <p class="empty">{t("remote.maybeNone")}</p>
      {/each}
    </div>

    <details open>
      <summary>{t("remote.alwaysWork")}</summary>
      <dl>
        <dt>/live/selected/cue/House_Full/activate</dt><dd>{t("remote.addrSceneOn")}</dd>
        <dt>/live/selected/cue/House_Full/deactivate</dt><dd>{#each pieces("remote.addrSceneOff") as piece}{#if piece.slot === "toggle"}<code>toggle</code>{:else}{piece.text}{/if}{/each}</dd>
        <dt>/output/master 0.5</dt><dd>{t("remote.addrMaster")}</dd>
        <dt>/lightusher/house 0.5</dt><dd>{t("remote.addrHouse")}</dd>
        <dt>/live/nextCue, /live/previousCue</dt><dd>{t("remote.addrCue")}</dd>
        <dt>/lightusher/blackout 1</dt><dd>{t("remote.addrBlackout")}</dd>
        <dt>/lightusher/panic</dt><dd>{t("remote.addrPanic")}</dd>
        <dt>/lightusher/safe</dt><dd>{t("remote.safeButton")}</dd>
        <dt>/lightusher/macro/Name</dt><dd>{t("remote.addrMacro")}</dd>
      </dl>
    </details>
    </details>
  </section>

  <section class="panel">
    <div class="row"><h2 class="grow">{t("remote.incoming")}</h2><button class="quiet" onclick={() => api.clearOscLog()}>{t("remote.clear")}</button></div>
    <div class="scroll log">
      {#each log as e (e.id)}
        <div class={{ ignored: !e.ok }}>
          <span class="muted">{t("remote.logFrom", { time: time(e.time), from: message(e.from) })}</span>
          <b>{message(e.message)}</b>
          <span>{message(e.result)}</span>
          {#if !e.ok && e.message.startsWith("/")}<button onclick={() => add(addressOf(e))}>{t("remote.mapThis")}</button>{/if}
          {#if !e.ok && e.message.startsWith("MIDI note") && midi.enabled}<button onclick={() => addNote(noteOf(e))}>{t("remote.mapThisNote")}</button>{/if}
        </div>
      {:else}
        <p class="empty">{t("remote.pressButton")}</p>
      {/each}
    </div>
  </section>
</div>

<style>
  .meter { flex: 1; min-width: 120px; max-width: 260px; height: 8px; border-radius: 4px; background: var(--raised); overflow: hidden; }
  .meter span { display: block; height: 100%; background: var(--good); transition: width 0.2s; }
  .setup-identity { overflow-wrap: anywhere; margin: 0; }
  .setup-steps { display: flex; flex-wrap: wrap; gap: 6px; }
  .setup-steps button { font-size: 12px; }
  .setup-steps .current { border-color: var(--accent); color: var(--accent); }
  .setup-field { display: grid; gap: 6px; }
  .setup-buttons { margin: 0; padding-left: 24px; }
  .setup-buttons li { padding: 3px 0; overflow-wrap: anywhere; }
  .setup-resume { flex-wrap: wrap; margin: 0 0 12px; }
  .qr-row { align-items: center; gap: 16px; margin-top: 4px; }
  .qr { flex: none; width: 132px; height: 132px; padding: 6px; border-radius: 8px; background: #fff; }
  .qr :global(svg) { display: block; width: 100%; height: 100%; }
  .layout { display: grid; grid-template-columns: 1fr 330px; gap: var(--sp-5); min-height: 0; }
  .layout > .panel { min-height: 0; }
  section { display: flex; flex-direction: column; gap: 14px; }
  .listening { color: var(--good); }
  .failed { color: var(--bad); }
  .off { color: var(--muted); }
  input[type="number"] { width: 78px; }
  section :global(.pin) { width: 118px; font-family: ui-monospace, monospace; }
  .panel-scenes { display: flex; flex-wrap: wrap; gap: 4px 6px; }
  .panel-scenes .tick { gap: 5px; padding: 3px 8px 3px 6px; border-radius: 6px; border-left: 4px solid var(--color); background: #ffffff08; font-size: 12.5px; color: var(--muted); }
  .panel-scenes .tick.shown { color: var(--text); background: #ffffff14; }
  .panel-scenes .tick.action { flex-basis: 100%; }
  .panel-scenes input { min-height: 0; accent-color: var(--accent); }
  .small-range { width: 110px; }
  .wifi { gap: 8px; }
  .group > summary, .panel-row > summary { cursor: pointer; list-style: none; }
  .group > summary::-webkit-details-marker, .panel-row > summary::-webkit-details-marker { display: none; }
  .group > summary::before, .panel-row > summary::before { content: "▸"; color: var(--muted); width: 12px; display: inline-block; transition: transform 0.15s; }
  .group[open] > summary::before, .panel-row[open] > summary::before { transform: rotate(90deg); }
  .group { display: block; margin-top: 0; padding: 10px 12px; border: 1px solid var(--line); border-radius: 8px; background: color-mix(in srgb, var(--raised) 35%, transparent); }
  .group > summary { min-width: 0; white-space: nowrap; }
  .ask { display: block; }  /* each question with its own button beside it */
  .ask button { color: var(--text); }
  .group > summary h2 { flex: none; }
  .group > :not(summary) { margin-top: 10px; }
  .group-status { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .panel-row { border: 1px solid var(--line); border-radius: 8px; background: color-mix(in srgb, var(--raised) 45%, transparent); }
  .panel-row > summary { display: flex; align-items: center; gap: 8px; padding: 8px 12px; font-size: 13px; }
  .panel-row > summary .muted { font-size: 12px; }
  .panel-body { display: grid; gap: 8px; padding: 2px 12px 12px 32px; font-size: 13px; }
  .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--bad); flex: none; }
  .dot.good { background: var(--good); }
  .bad-text { color: var(--bad); }
  .version { font-size: 11px; }
  .panel-button-choice { display: grid; gap: 10px; padding: 2px 12px 12px 32px; }
  .panel-button-choice p { margin: 0; }
  .panel-mode { display: flex; flex-wrap: wrap; gap: 8px 18px; }
  .panel-mode input { accent-color: var(--accent); }
  .button-preview { display: grid; gap: 6px; }
  .preview-pages { display: flex; flex-wrap: wrap; gap: 10px; }
  .preview-page { min-width: 150px; padding: 8px 12px; border: 1px solid var(--line); border-radius: 6px; background: #ffffff08; }
  .preview-page ol { margin: 6px 0 0; padding-left: 22px; }
  .preview-page li { padding: 2px 0 2px 4px; border-left: 3px solid var(--color); overflow-wrap: anywhere; }
  .update-tag { font-size: 11px; color: var(--accent); border-color: var(--accent); }
  .warn-tag { font-size: 11px; color: var(--bad); border-color: var(--bad); cursor: help; }
  .lock-pin { width: 90px; letter-spacing: 4px; }
  .new-board { padding: 8px 12px; display: grid; gap: 4px; border-style: dashed; }
  .installing { display: inline-flex; align-items: center; gap: 10px; color: var(--accent); }
  .installing progress { width: 160px; accent-color: var(--accent); }
  .pin-note { color: var(--muted); }
  .update { min-height: 28px; padding: 3px 14px; margin-left: 6px; }
  .wifi input { width: 170px; }
  .address { font-family: ui-monospace, monospace; -webkit-user-select: text; user-select: text; color: var(--accent); }
  .mapping { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding: 8px 0; border-top: 1px solid var(--line); }
  .mapping > input { width: 210px; }
  details { margin-top: auto; }
  summary { color: var(--muted); padding: 4px 0; }
  dl { margin: 8px 0 0; display: grid; grid-template-columns: auto 1fr; gap: 5px 16px; }
  dt, code, .log b { font-family: ui-monospace, monospace; font-size: 12px; -webkit-user-select: text; user-select: text; }
  dd { margin: 0; color: var(--muted); }
  .log > div { display: grid; gap: 2px; padding: 7px 0; border-bottom: 1px solid var(--line); overflow-wrap: anywhere; font-size: 12px; }
  .log b { font-weight: 600; }
  .log .ignored > span:last-of-type { color: var(--accent); }
  .log button { justify-self: start; }
  .no-panel { display: flex; align-items: center; gap: 14px; }
  .warn { color: #ffb84d; margin: 2px 0 6px; }
  .group > summary { color: var(--text); min-height: 32px; }
  .panel-row > summary { min-height: 44px; }
  .group-status { color: var(--muted); }
  .group-status.listening { color: var(--good); }
  .group-status.failed { color: var(--bad); }
  .log > div { padding: 12px 0; gap: 5px; }
  .group > summary:hover, .panel-row > summary:hover { background: #ffffff04; border-radius: 4px; }
  .signal { font-size: 12px; }
  .signal.strong { color: var(--good); }
  .signal.fair { color: var(--muted, #8a929c); }
  .signal.weak { color: #ffb84d; }
  .screen-check { margin: -2px 0 8px 28px; padding: 8px 10px; border-radius: 8px; background: color-mix(in srgb, #ffb84d 14%, transparent); }
  .first-fix { padding: 8px 10px; border-radius: 8px; background: color-mix(in srgb, #ffb84d 14%, transparent); }
</style>
