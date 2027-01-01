// State shared by all screens. The engine owns the truth; this is the UI's copy of it.
import { hasContent } from "./merge";
import { between, putBack, seenFrom, share, wayTime, type View } from "./views";
import { cubicInOut } from "svelte/easing";
import { Tween } from "svelte/motion";
import { difference } from "./changes";
import { knownPanels } from "./knownPanels.svelte";
import { features } from "./features.svelte";
import { listen } from "@tauri-apps/api/event";
import { tick } from "svelte";
import * as api from "./api";
import { message, t } from "./i18n.svelte";
import type { Channel, Fixture, Landing, Library, Live, Look, Part, Profile, Role, Scene, Shape, Show, Status } from "./api";

export const TABS = ["Live", "Stage", "Building", "Patch", "Devices", "Remote", "Monitor"] as const;
export type Tab = (typeof TABS)[number];

const LOCKED_KEY = "houselights.locked";
const SERVICE_KEY = "houselights.service";

class App {
  ready = $state(false);
  tab = $state<Tab>("Live");
  /** LightUsher › Settings… is open. */
  settings = $state(false);
  /** Opens a section of the Remote screen without changing its settings. */
  async openRemoteSection(section: "propresenter" | "clock" | "midi") {
    this.tab = "Remote";
    await tick();
    // Found by its data attribute, not its heading, which is in the chosen language.
    const group = document.querySelector(`[data-section="${section}"]`);
    const heading = group?.querySelector("summary");
    if (group instanceof HTMLDetailsElement) {
      group.open = true;
      (heading as HTMLElement | null | undefined)?.focus();
    }
    group?.scrollIntoView({ block: "start" });
  }
  show = $state.raw<Show>(undefined!);
  live = $state.raw<Live>();
  /** Stage and Live show it from above or from the front (views.ts). Remembered on this Mac. */
  view = $state<View>(localStorage.getItem("stage.view") === "front" ? "front" : "above");
  setView(view: View) {
    this.view = view;
    localStorage.setItem("stage.view", view);
    // The lights slide to their other places, so that one can follow them; at once for whoever asked the Mac for less motion.
    void this.#way.set(view === "front" ? 1 : 0, { duration: wayTime() });
  }
  readonly #way = new Tween(localStorage.getItem("stage.view") === "front" ? 1 : 0, { easing: cubicInOut });
  readonly #seen = $derived.by(() => {
    if (!this.show) return this.show;
    const k = this.#way.current;
    return k === (this.view === "front" ? 1 : 0) ? seenFrom(this.show, this.view) : between(this.show, this.view, k);
  });
  /** The show as that view has it: what draws or arranges the stage uses this one. */
  get seen(): Show {
    return this.#seen;
  }
  /** A change made to the stage as it is seen. */
  editSeen(change: (show: Show) => void): Promise<boolean> {
    const view = this.view;
    return this.edit((s) => {
      const before = structuredClone(s);
      if (view === "above") change(s);
      else {
        const front = structuredClone(seenFrom(s, "front"));
        change(front);
        putBack(s, front);
      }
      share(before, s, view);
    });
  }
  /** The look being prepared off stage, which Stage shows and changes instead of the lights. */
  offStage = $state.raw<Live["fixtures"] | null>(null);
  /** The lights as Stage shows them. */
  get lights(): Live["fixtures"] {
    return this.offStage ?? this.live?.fixtures ?? {};
  }
  /** Which look Stage is working on (see `api.offStage`). Taken when a person does something, not when it is sent. */
  aside = 0;
  #prepared({ number, lights }: api.OffStage) {
    // An answer may come after news of what followed it.
    if (number < this.aside) return;
    this.aside = number;
    this.offStage = lights;
  }
  /** Saves what an editor on Stage has not saved yet. */
  settle?: () => Promise<unknown> | undefined;
  async prepare(step: api.OffStageStep) {
    await streamed();
    await this.settle?.();
    const now = await this.attempt(() => api.offStage(step));
    if (now) this.#prepared(now);
  }
  /** Every channel's level, by universe: kept up to date while Monitor is open. */
  levels = $state.raw<number[][]>([]);
  status = $state.raw<Status>(undefined!);
  /** The note for the next volunteer is being written. */
  noting = $state(false);
  /** Ids of the fixtures being controlled. */
  selected = $state<string[]>([]);
  /** Preset open in preset edit mode, at the bottom of Stage. Null when it is closed. */
  editingPreset = $state<string | null>(null);
  problem = $state("");
  /** The service view: one screen of big buttons for volunteers, until somebody leaves it. Also after a restart. */
  service = $state(localStorage.getItem(SERVICE_KEY) === "1");
  /** The question before the service view, or before leaving it, is open. */
  askingService = $state(false);
  setService(on: boolean) {
    this.service = on;
    // No longer true.
    if (!on && this.problem === t("service.refused")) this.problem = "";
    if (on) localStorage.setItem(SERVICE_KEY, "1");
    else localStorage.removeItem(SERVICE_KEY);
    this.tab = "Live";
    void api.editingLocked(this.locked);
  }
  /** The padlock in the top bar is closed. */
  padlock = $state(localStorage.getItem(LOCKED_KEY) === "1");
  /** Editing is locked on this Mac, by the padlock or the service view: everything runs, nothing in the show changes. */
  get locked() {
    return this.padlock || this.service;
  }
  /** The padlock's question is open. */
  askingLock = $state(false);
  setLocked(locked: boolean) {
    this.padlock = locked;
    if (locked) localStorage.setItem(LOCKED_KEY, "1");
    else localStorage.removeItem(LOCKED_KEY);
    void api.editingLocked(this.locked);
  }
  /** A newer LightUsher, found by a quiet check after start and every 6 hours. Installs only when asked. */
  update = $state<api.UpdateInfo | null>(null);
  /** The update dialog is open. */
  showUpdate = $state(false);
  /** File > Earlier Versions… */
  showVersions = $state(false);
  /** Check the lights was asked for: its dialog also opens by itself while a check is on. */
  showCheck = $state(false);
  /** Check for Updates… found nothing newer, or could not check: said in the update dialog. */
  updateAnswer = $state("");

  async checkForUpdate() {
    try {
      this.update = await api.checkUpdate();
    } catch {
      // No network, or the update folder cannot be reached: try again later, quietly.
    }
  }

  /** The Open Fixture Library, once a search has needed it. */
  library = $state.raw<Library>();
  generic: Profile[] = [];
  virtualDimmer = "";

  async connect() {
    // Somebody with a phone said what a light is or where it lands, during Check the lights. Heard from before the show is asked for, so
    // that none falls between.
    type Told = [string, { about: string } | { lands: Landing }];
    const early: Told[] = [];
    const described = ([id, told]: Told) =>
      (this.show = { ...this.show, fixtures: this.show.fixtures.map((f) => (f.id === id ? { ...f, ...("about" in told ? { description: told.about } : told) } : f)) });
    let started = false;
    await listen<Told>("described", (e) => (started ? described(e.payload) : early.push(e.payload)));
    const start = await api.start();
    this.generic = start.genericProfiles;
    this.virtualDimmer = start.virtualDimmer;
    this.status = start.status;
    // First: whether this Mac has used LightUsher before shows by what it has kept.
    features.start(start.status, start.show);
    knownPanels.record(start.status);
    this.problem = message(start.notice ?? "");
    this.accept(start.show);
    started = true;
    early.forEach(described);
    if (start.show.fixtures.length === 0) this.tab = "Patch";
    await listen<Live>("live", (e) => (this.live = e.payload));
    await listen<api.OffStage>("offStage", (e) => this.#prepared(e.payload));
    this.#prepared(await api.offStage({ do: "look" }));
    await listen<number[][]>("channels", (e) => (this.levels = e.payload));
    await listen<Status>("status", (e) => {
      this.status = e.payload;
      knownPanels.record(e.payload);
    });
    await listen<string>("menu", (e) => this.menu(e.payload));
    // Something LightUsher had to change to open a show (an easy phone PIN): said in the bar at the top.
    await listen<string>("notice", (e) => (this.problem = message(e.payload)));
    void api.editingLocked(this.locked);
    await listen("library", () => this.library && this.loadLibrary(true));
    // LightUsher > Check for Updates… found one.
    await listen<api.UpdateInfo & { newest?: string; error?: string }>("update", (e) => {
      const p = e.payload;
      if (p.version) this.update = { version: p.version, notes: p.notes };
      this.updateAnswer = p.newest ? t("app.newestVersion", { version: p.newest }) : p.error ? t("app.updateCheckFailed", { reason: message(p.error) }) : "";
      this.showUpdate = true;
    });
    this.ready = true;
    setTimeout(() => this.checkForUpdate(), 15_000);
    setInterval(() => this.checkForUpdate(), 6 * 60 * 60 * 1000);
  }

  accept(show: Show) {
    this.show = show;
    this.selected = this.selected.filter((id) => show.fixtures.some((f) => f.id === id));
  }

  async loadLibrary(again = false) {
    if (!this.library || again) this.library = await this.attempt(api.library);
  }

  /** A device type from this show, the built-in ones or the library. */
  async anyProfile(id: string): Promise<Profile | undefined> {
    return this.profile(id) ?? (await this.attempt(() => api.libraryProfile(id)));
  }

  /** Runs something that can fail, and shows why if it does. A later success does not dismiss it. */
  async attempt<T>(action: () => Promise<T>): Promise<T | undefined> {
    try {
      return await action();
    } catch (e) {
      this.problem = message(String(e));
    }
  }

  /** Edits waiting for the one before them. */
  private editing: Promise<unknown> = Promise.resolve();

  /** Changes the show. `change` gets a copy to modify. Returns false if the engine refused it.
   * Edits run one after another, so that one made while another is on its way starts from the
   * show that one returns instead of overwriting it. `running`: a switch used while running a service (follow
   * ProPresenter, set times), which works while editing is locked. */
  edit(change: (show: Show) => void, running = false): Promise<boolean> {
    if (this.locked && !running) return Promise.resolve(this.refuse());
    const run = this.editing.then(() => {
      const copy = structuredClone(this.show);
      change(copy);
      return this.load(() => api.saveShow(copy));
    });
    this.editing = run.catch(() => undefined);
    return run;
  }

  /** Says why nothing changed. */
  private refuse(): false {
    this.problem = t(this.service ? "service.refused" : "lock.refused");
    // So that a typed value disappears from its field again.
    this.accept({ ...this.show });
    return false;
  }

  /** Takes over the show a command returns. */
  async load(command: () => Promise<Show | null>): Promise<boolean> {
    const show = await this.attempt(command);
    // Also after a refusal, so that a rejected value disappears from its text field.
    this.accept(show ?? { ...this.show });
    return !!show;
  }

  /** Lights from another app. Into the example they would land among a made-up church's cues, in practice: a new show is opened for them. */
  async readImport() {
    const file = await this.attempt(api.readImport);
    if (file && this.status.example && !(await this.load(api.newShow))) return undefined;
    return file;
  }

  perform(action: api.Action) {
    return this.attempt(() => api.perform(action));
  }

  profile(id: string): Profile | undefined {
    return this.show.profiles.find((p) => p.id === id) ?? this.generic.find((p) => p.id === id);
  }

  get profiles(): Profile[] {
    return [...this.generic, ...this.show.profiles];
  }

  /** What kind of channel this is, as the engine sorts them for presets. */
  partOf(fixtureId: string, channel: string): Part {
    if (channel === this.virtualDimmer) return "intensity";
    const fixture = this.show.fixtures.find((f) => f.id === fixtureId);
    const channels = (fixture && this.profile(fixture.profile)?.channels) || [];
    const found = channels.find((c) => c.name === channel);
    const coarse = (found?.fineOf && channels.find((c) => c.name === found.fineOf)) || found;
    return partOfRole(coarse?.role ?? "other");
  }

  /** Every light a scene changes: those in its presets and its own. */
  lightsOf(scene: Scene): string[] {
    const looks = [...scene.presets.map((id) => this.show.presets.find((p) => p.id === id)?.look ?? {}), scene.look];
    return [...new Set(looks.flatMap((look) => Object.keys(look)))];
  }

  /** The kinds of channel a look holds. */
  partsOf(look: Look): Part[] {
    return [...new Set(Object.entries(look).flatMap(([id, values]) => Object.keys(values).map((c) => this.partOf(id, c))))];
  }

  channels(fixture: Fixture): number {
    return this.profile(fixture.profile)?.channels.length ?? 1;
  }

  /** Resolves once every edit sent so far has been taken by the engine. */
  settled() {
    return this.editing;
  }

  /** Lets a text field being typed in save first, then waits for that edit. */
  async commitTyping() {
    (document.activeElement as HTMLElement | null)?.blur?.();
    await new Promise((resolve) => setTimeout(resolve, 0));
    await this.settled();
  }

  /** Before another show takes this one's place: offers to save unsaved changes. */
  async mayReplace(): Promise<boolean> {
    await this.commitTyping();
    return (await this.attempt(api.keepChanges)) ?? false;
  }

  /** An import, already merged (merge.ts). Into a show with something in it that is a change like any other: Undo takes it back and
   * the show stays in its file. Into an empty one it is a new show, named after what came in (a list of lights has no name to give). */
  async bringIn(merge: (current: Show) => Show, name: string): Promise<boolean> {
    // Merged with the show as it is when its turn comes: an edit on its way is not lost.
    if (!name || hasContent(this.show)) return !!(await this.edit((s) => { Object.assign(s, { ...merge(structuredClone(s)), name: s.name }); }));
    if (!(await this.mayReplace())) return false;
    return !!(await this.load(() => { const merged = merge(this.show); return api.replaceShow({ ...merged, name }); }));
  }

  /** Something may go by the beat: a tool on this Mac that does, or what runs right now, hidden or not. */
  get beats(): boolean {
    const effects = this.show.effects ?? [], counts = (m: Show["macros"][number]) => m.steps.some((s) => s.beats != null);
    if ((features.on("songs") || features.on("macros")) && (effects.some((e) => e.beats) || this.show.macros.some(counts))) return true;
    return effects.some((e) => e.beats && this.live?.effects?.includes(e.id)) || this.show.macros.some((m) => this.live?.macros.includes(m.id) && counts(m));
  }

  /** What this window shows and does is not on the stage. */
  get apart() {
    return !!(this.status.practising || this.status.example);
  }

  /** This window's presses go to a copy of the lights, or to the lights again. */
  async practise(on: boolean) {
    await this.commitTyping();
    // A fader still being sent belongs to where it was moved.
    await streamed();
    if (this.status.example) { this.tab = "Live"; return; }
    const done = await this.attempt(async () => (await api.practise(on), true));
    if (!done) return;
    // At once: the next status is up to a quarter of a second away.
    this.status = { ...this.status, practising: on };
    if (on) this.tab = "Live";
  }

  /** Undo and Redo. In a text field they take back typing first; when there is none left, the show's last change. */
  private async travel(id: "undo" | "redo") {
    if (typing()) {
      const field = document.activeElement as HTMLInputElement;
      const was = field.value;
      document.execCommand(id);
      // A dialog's changes are not in the show yet: what is behind it stays.
      if (field.value !== was || field.closest("dialog")) return;
      if (this.locked) return void this.refuse();
      await this.commitTyping();
    }
    await this.settled();
    let changed: api.Version["changed"] | null = null;
    const done = await this.load(async () => {
      const [show, what] = await (id === "undo" ? api.undo() : api.redo());
      changed = what;
      return show;
    });
    if (!done) return;
    if (changed) this.say(t(id === "undo" ? "undo.undone" : "undo.redone", { what: difference(changed) }));
    else this.say(id === "undo" ? t("undo.nothing", { before: t("live.before") }) : t("undo.nothingToRedo"));
  }

  /** One line at the bottom of the window, gone by itself: what was just done. */
  said = $state("");
  private saying?: ReturnType<typeof setTimeout>;
  say(text: string) {
    this.said = text;
    clearTimeout(this.saying);
    this.saying = setTimeout(() => (this.said = ""), 3000 + text.length * 50);
  }

  /** A File or Edit menu command, also used by the Save button in the top bar. */
  async menu(id: string) {
    if (this.locked && (id === "new" || id === "example" || id === "versions" || ((id === "undo" || id === "redo") && !typing()))) {
      this.refuse();
      return;
    }
    if (id === "settings") {
      this.settings = true;
    } else if (id === "versions") {
      await this.commitTyping();
      this.showVersions = true;
    } else if (id === "service") {
      await this.commitTyping();
      this.askingService = true;
    } else if (id === "practice") {
      await this.practise(!this.status.practising);
    } else if (id === "handover") {
      this.tab = "Live";
      this.noting = true;
    } else if (id === "cueSheet") {
      await this.commitTyping();
      if (!this.show.cues.length && !this.show.scenes.length) this.problem = t("cueSheet.empty");
      else {
        const { cueSheet } = await import("./cueSheet");
        await this.attempt(() => api.openCueSheet(cueSheet(this.show, this.status.file?.name || this.show.name)));
      }
    } else if (id === "undo" || id === "redo") {
      await this.travel(id);
    } else if (id === "save" || id === "saveAs") {
      await this.commitTyping();
      const was = this.status.file.path;
      if (await this.attempt(id === "save" ? api.saveShowFile : api.saveShowAs)) {
        // The next status says which file it is in now.
        setTimeout(() => features.moved(was, this.status.file.path), 600);
      }
    } else if (id === "new" || id === "example" || id === "open" || id.startsWith("recent:")) {
      const recent = id.startsWith("recent:") ? this.status.file.recent[Number(id.slice(7))] : undefined;
      if (id.startsWith("recent:") && !recent) return;
      if (!(await this.mayReplace())) return;
      if (id === "new") {
        features.begin();
        this.load(api.newShow);
      }
      else if (id === "example") {
        if (await this.load(api.openExample)) this.tab = "Live";
      }
      else if (id === "open") this.load(api.openShow);
      else this.load(() => api.openRecent(recent!.path));
    }
  }
}

export const app = new App();

/** Roles that make coloured light. */
export const EMITTERS = new Set<Role>(["red", "green", "blue", "white", "warmWhite", "coldWhite", "amber", "lime", "cyan", "magenta", "yellow"]);

/** A device type's channels, with the virtual dimmer the engine adds to colour lights without one. */
export function channelsOf(profileId: string): Channel[] {
  const channels = app.profile(profileId)?.channels ?? [];
  const virtual = channels.some((c) => EMITTERS.has(c.role) || c.role === "uv") && !channels.some((c) => c.role === "dimmer");
  // Subtractive colour (CMY) alone has nothing a virtual dimmer could dim.
  const additive = channels.some((c) => (EMITTERS.has(c.role) && !["cyan", "magenta", "yellow"].includes(c.role)) || c.role === "uv");
  return virtual && additive ? [...channels, { name: app.virtualDimmer, role: "dimmer", default: 0 }] : channels;
}

export function partOfRole(role: Role): Part {
  if (role === "dimmer" || role === "switch") return "intensity";
  if (role === "pan" || role === "tilt") return "position";
  const colour: Role[] = ["red", "green", "blue", "white", "warmWhite", "coldWhite", "amber", "lime", "uv", "cyan", "magenta", "yellow", "colorWheel"];
  return colour.includes(role) ? "color" : "other";
}

/** A guess from the device type's name, as the engine makes it. */
export function guessShape(device: string): Shape {
  const name = device.toLowerCase();
  const has = (words: string[]) => words.some((w) => name.includes(w));
  if (has(["moving", "head", "beam"])) return "movingHead";
  if (has(["strip", "tape", "pixel"])) return "strip";
  if (has(["bar", "batten"])) return "bar";
  if (has(["profile", "ellipsoidal", "leko", "source four"])) return "spot";
  if (has(["can", "house", "downlight"])) return "small";
  return "round";
}


/** A text field has the keyboard. */
export function typing(): boolean {
  const el = document.activeElement;
  return el instanceof HTMLInputElement ? el.type !== "range" && el.type !== "checkbox" : el instanceof HTMLTextAreaElement;
}

export function newId(name: string): string {
  const words = name.toLowerCase().match(/[a-z0-9]+/g) ?? ["item"];
  return `${words.join("-").slice(0, 30)}-${crypto.randomUUID().slice(0, 6)}`;
}

const waiting = new Map<string, () => Promise<unknown>>();
let sending: Promise<void> | undefined;

/** For faders: while one message is on its way, only the newest per `key` waits behind it. `send` gets the look the person
 * is changing now, which may be over by the time it is sent. */
export function stream(key: string, send: (aside: number) => Promise<unknown>) {
  const aside = app.aside;
  waiting.set(key, () => send(aside));
  sending ??= (async () => {
    while (waiting.size > 0) {
      const [[first, next]] = waiting;
      waiting.delete(first);
      await app.attempt(next);
    }
    sending = undefined;
  })();
}

/** Until everything the faders have to say is sent. */
async function streamed() {
  while (sending) await sending;
}

/** The faders on Live beside the house lights' own, as `Show::live_faders` in the engine: until chosen, the stage once there
 * are house lights. */
export const liveFaders = (show: Show): string[] => show.faders ?? (show.fixtures.some((f) => f.house) ? [api.STAGE] : []);
export const faderName = (id: string): string => id === api.STAGE ? t("live.stageLights") : (app.show.groups.find((g) => g.id === id)?.name ?? id);
/** Puts one on Live, or takes it off. */
export function putFader(show: Show, id: string, on: boolean) {
  const others = liveFaders(show).filter((x) => x !== id);
  show.faders = on ? [...others, id] : others;
}

/** Black or white, whichever is readable on this colour. */
export function inkOn(color: string): string {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16));
  return r * 0.299 + g * 0.587 + b * 0.114 > 150 ? "#111" : "#fff";
}

/** Where the nth light starts on the stage plan: ten to a row. */
export const spot = (n: number) => ({ x: 0.08 + (n % 10) * 0.093, y: 0.12 + (Math.floor(n / 10) % 8) * 0.11 });

/** Gives the show its own copy of a device type, so that library updates never change it. */
export function keepProfile(show: Show, profile: Profile) {
  if (![...app.generic, ...show.profiles].some((p) => p.id === profile.id)) show.profiles.push(profile);
}

export const PALETTE = ["#ffb84d", "#ff7b54", "#f2555a", "#e665b5", "#a97bff", "#5b8cff", "#3fc1d9", "#4ccb8a", "#b5cf4f", "#9aa3ad"];
export const percent = (v: number) => `${Math.round(v * 100)}%`;
/** Reads a number field. Empty means null. */
export const numberOf = (e: Event) => {
  const n = (e.currentTarget as HTMLInputElement).valueAsNumber;
  return Number.isFinite(n) ? n : null;
};
