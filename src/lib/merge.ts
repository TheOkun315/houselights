// One way to bring another file into a show that has something in it already, for every import (Sam, 28 Dec 2026). Pure, so that
// scripts/merge-check.ts can try it. Two ways:
//   replace   what is in both becomes the file's; what is only here stays.
//   both      nothing here changes; what comes in is added.
// Either way, where the name of something new is taken it gets the start of an id behind it, and what is the same already comes in once.
// What is here keeps its id either way, so cues, macros, MIDI notes, panels and phones go on finding it.
import type { Action, Cue, Effect, Fixture, Group, Look, Macro, MidiMapping, Preset, Profile, ProPresenterRule, Scene, Show, StageObject, Target } from "./api";

export type MergeWay = "replace" | "both";
/** What a file brings. A part that is not wanted is left out. */
export type Incoming = {
  profiles?: Profile[]; fixtures?: Fixture[]; groups?: Group[]; presets?: Preset[]; effects?: Effect[]; scenes?: Scene[];
  cues?: Cue[]; macros?: Macro[]; stage?: StageObject[]; front?: StageObject[]; midi?: MidiMapping[]; rules?: ProPresenterRule[];
  /** The file's lights when they are not wanted themselves: what comes in still finds the lights here by id or address. */
  knownLights?: Fixture[];
};
export type Merged = {
  show: Show;
  /** What came in under another name: kind-free, for a line in the window. */
  renamed: { from: string; to: string }[];
  /** Lights that came in without an address, since another light has those channels. */
  unpatched: string[];
  /** MIDI notes that kept starting what they start here. */
  notesKept: number[];
  /** Lights of the file that were not wanted and are not here either: their part of what came in is left out. */
  missing: string[];
};
type Named = { id: string; name: string };

const same = (a: unknown, b: unknown): boolean => {
  if (a === b) return true;
  if (typeof a !== "object" || typeof b !== "object" || !a || !b) return (a ?? null) === (b ?? null);
  const [x, y] = [a as Record<string, unknown>, b as Record<string, unknown>];
  return [...new Set([...Object.keys(x), ...Object.keys(y)])].every((k) => same(x[k], y[k]));
};
const plain = (name: string) => name.trim().toLowerCase();

/** The start of an id for behind a name: "White 09B1". From the id itself when it has one, so it is the same next time. */
function mark(id: string, name: string, taken: Set<string>, random: () => string): string {
  const own = /-([0-9a-f]{4,})$/i.exec(id)?.[1] ?? "";
  for (let n = 4; n <= own.length; n++) {
    const fresh = `${name} ${own.slice(0, n).toUpperCase()}`;
    if (!taken.has(plain(fresh))) return fresh;
  }
  for (;;) {
    const fresh = `${name} ${random().slice(0, 4).toUpperCase()}`;
    if (!taken.has(plain(fresh))) return fresh;
  }
}

/** Whether there is anything in a show that an import could touch. */
export const hasContent = (s: Show) => [s.fixtures, s.groups, s.presets, s.effects ?? [], s.scenes, s.cues, s.macros, s.stage, s.front ?? [], s.midi.mappings, s.proPresenter.rules].some((list) => list.length);

/** Random signs that come out the same each time round: the names a window shows are the names that come in. */
export function repeatable(random: () => string = () => crypto.randomUUID()) {
  const said: string[] = [];
  return () => { let n = 0; return () => (said[n++] ??= random()); };
}

/** `generic`: LightUsher's own device types, which no show carries. */
export function merge(current: Show, from: Incoming, way: MergeWay, random: () => string = () => crypto.randomUUID(), generic: Profile[] = []): Merged {
  const show: Show = structuredClone(current);
  const renamed: Merged["renamed"] = [], unpatched: string[] = [], notesKept: number[] = [];
  const maps = { profile: new Map<string, string>(), fixture: new Map<string, string>(), group: new Map<string, string>(), preset: new Map<string, string>(),
    effect: new Map<string, string>(), scene: new Map<string, string>(), cue: new Map<string, string>(), macro: new Map<string, string>() };
  const to = (map: Map<string, string>, id: string) => map.get(id) ?? id;
  const freshId = (id: string, taken: Set<string>) => {
    if (!taken.has(id)) return id;
    for (;;) { const next = `${id.replace(/-m[0-9a-f]{6}$/, "")}-m${random().slice(0, 6)}`; if (!taken.has(next)) return next; }
  };

  // Everything that points at something else, pointed at where that is now.
  const target = (t: Target): Target => (typeof t === "string" ? t : "group" in t ? { group: to(maps.group, t.group) } : { fixture: to(maps.fixture, t.fixture) });
  const action = (a: Action): Action => {
    const x = { ...a } as Record<string, unknown>;
    if (typeof x.scene === "string") x.scene = to(maps.scene, x.scene);
    if (typeof x.cue === "string") x.cue = to(maps.cue, x.cue);
    if (typeof x.macro === "string") x.macro = to(maps.macro, x.macro);
    if (typeof x.fader === "string") x.fader = to(maps.group, x.fader);
    if ("target" in x) x.target = target(x.target as Target);
    return x as Action;
  };
  const look = (l: Look): Look => Object.fromEntries(Object.entries(l).map(([id, values]) => [to(maps.fixture, id), values]));

  /** One kind of thing with an id and a name. `turn` points its insides at the right things. */
  function bring<T extends Named>(here: T[], coming: T[], map: Map<string, string>, turn: (item: T) => T, marks = true) {
    const ids = new Set(here.map((x) => x.id)), names = new Set(here.map((x) => plain(x.name)));
    const before = [...here];
    // Each thing here is replaced once: a file can have several of one name.
    const used = new Set<string>();
    const pairs = coming.map((item) => {
      const twin = before.find((x) => x.id === item.id && !used.has(x.id));
      if (twin) used.add(twin.id);
      return { item, twin };
    });
    for (const pair of pairs) {
      if (pair.twin) continue;
      pair.twin = before.find((x) => plain(x.name) === plain(pair.item.name) && !used.has(x.id));
      if (pair.twin) used.add(pair.twin.id);
    }
    const wasNew: { item: T; id: string }[] = [];
    for (const { item, twin } of pairs) {
      // The same thing exactly is there already; or under another name, when its id says it is the same.
      const alike = (name: string) => ({ ...turn(item), id: "", name });
      if (twin && same(alike(twin.id === item.id && way === "both" ? twin.name : turn(item).name), { ...twin, id: "" })) { map.set(item.id, twin.id); continue; }
      if (twin && way === "replace") { map.set(item.id, twin.id); here[here.indexOf(twin)] = { ...turn(item), id: twin.id }; continue; }
      const id = freshId(item.id, ids);
      ids.add(id); map.set(item.id, id); wasNew.push({ item, id });
    }
    for (const { item, id } of wasNew) {
      const turned = turn(item);
      let name = turned.name;
      if (names.has(plain(name)) && marks) {
        name = mark(id.replace(/-m([0-9a-f]{6})$/, "-$1"), item.name, names, random);
        renamed.push({ from: item.name, to: name });
      }
      names.add(plain(name));
      here.push({ ...turned, id, name });
    }
  }

  // Lights: the same one is the one with the same id, or else the one with the same address.
  const at = (a: Fixture, b: Fixture) => (a.universe ?? 1) === (b.universe ?? 1) && a.address === b.address && a.address > 0;
  /** Each light of the file with the one here that it is: all by id first, so that a light that moved is not taken for another. */
  const twins = (coming: Fixture[]) => {
    const pairs = new Map<Fixture, Fixture>(), used = new Set<string>();
    const pair = (f: Fixture, twin?: Fixture) => { if (twin) { pairs.set(f, twin); used.add(twin.id); } };
    for (const f of coming) pair(f, current.fixtures.find((x) => x.id === f.id && !used.has(x.id) && (way === "replace" || at(x, f) || !f.address)));
    for (const f of coming) if (!pairs.has(f)) pair(f, current.fixtures.find((x) => at(x, f) && !used.has(x.id)));
    return pairs;
  };
  const known = twins(from.knownLights ?? []);
  for (const [f, twin] of known) maps.fixture.set(f.id, twin.id);
  const missing = (from.knownLights ?? []).filter((f) => !known.has(f) && !current.fixtures.some((x) => x.id === f.id)).map((f) => f.name);
  const pairs = twins(from.fixtures ?? []);

  // Device types. One id can stand for two different types in two shows: then a light that is only here keeps its own.
  const replaced = new Set(way === "replace" ? [...pairs.values()].map((x) => x.id) : []);
  for (const profile of from.profiles ?? []) {
    const at = show.profiles.findIndex((p) => p.id === profile.id);
    if (at < 0) show.profiles.push(profile);
    else if (same(show.profiles[at], profile)) continue;
    else if (current.fixtures.every((f) => f.profile !== profile.id || replaced.has(f.id))) show.profiles[at] = profile;
    else {
      const id = freshId(profile.id, new Set(show.profiles.map((p) => p.id)));
      maps.profile.set(profile.id, id);
      show.profiles.push({ ...profile, id });
    }
  }
  const channels = (f: Fixture, list: Profile[]) => [...list, ...generic].find((p) => p.id === f.profile)?.channels ?? [];
  const size = (f: Fixture, list: Profile[]) => channels(f, list).length || 1;
  /** Whether what is meant for one does the same on the other. */
  const alike = (a: Fixture, b: Fixture) => same(channels(a, show.profiles).map((c) => [c.name, c.role]), channels(b, show.profiles).map((c) => [c.name, c.role]));

  const names = new Set(show.fixtures.map((f) => plain(f.name))), ids = new Set(show.fixtures.map((f) => f.id));
  // Those that are here already first: they may make room for the new ones.
  for (const f of [...(from.fixtures ?? [])].sort((a, b) => Number(!pairs.has(a)) - Number(!pairs.has(b)))) {
    const light = { ...f, profile: to(maps.profile, f.profile) };
    let twin = pairs.get(f);
    // Two lights that are one on the wire stay one; another kind of light at that address is another light.
    if (twin && way === "both" && !alike(twin, light)) twin = undefined;
    if (twin) {
      maps.fixture.set(f.id, twin.id);
      if (way === "replace") show.fixtures[show.fixtures.findIndex((x) => x.id === twin.id)] = { ...light, id: twin.id };
      continue;
    }
    const id = freshId(f.id, ids);
    ids.add(id); maps.fixture.set(f.id, id);
    let name = f.name;
    if (names.has(plain(name))) {
      name = mark(id.replace(/-m([0-9a-f]{6})$/, "-$1"), f.name, names, random);
      renamed.push({ from: f.name, to: name });
    }
    names.add(plain(name));
    // Never two lights on the same channels: the one here keeps them.
    const last = light.address + size(light, show.profiles) - 1;
    const busy = light.address > 0 && current.fixtures.some((x) => {
      const now = show.fixtures.find((y) => y.id === x.id) ?? x;
      return now.address > 0 && (now.universe ?? 1) === (light.universe ?? 1) && now.address <= last && light.address <= now.address + size(now, show.profiles) - 1;
    });
    if (busy) unpatched.push(name);
    show.fixtures.push({ ...light, id, name, address: busy ? 0 : light.address });
  }

  bring(show.groups, from.groups ?? [], maps.group, (g) => ({ ...g, fixtures: g.fixtures.map((id) => to(maps.fixture, id)) }));
  bring(show.presets, from.presets ?? [], maps.preset, (p) => ({ ...p, look: look(p.look) }));
  show.effects ??= [];
  bring(show.effects, from.effects ?? [], maps.effect, (e) => ({ ...e, target: target(e.target) }));
  bring(show.scenes, from.scenes ?? [], maps.scene, (s) => ({ ...s, look: look(s.look), presets: s.presets.map((id) => to(maps.preset, id)),
    ...(s.effects ? { effects: s.effects.map((id) => to(maps.effect, id)) } : {}) }));
  // A cue list may well have one name twice. A cue named after its scene goes on being so.
  const sceneName = (id: string, list: Scene[]) => list.find((s) => s.id === id)?.name;
  bring(show.cues, from.cues ?? [], maps.cue, (c) => {
    const scene = to(maps.scene, c.scene), was = sceneName(c.scene, from.scenes ?? []);
    return { ...c, scene, name: was && c.name === was ? (sceneName(scene, show.scenes) ?? c.name) : c.name };
  }, false);
  bring(show.macros, from.macros ?? [], maps.macro, (m) => ({ ...m, steps: m.steps.map((s) => ({ ...s, action: action(s.action) })) }));

  // What is drawn. A drawing is one thing with a shape in either view or in both, held together by its id (views.ts): which one it is here is
  // decided once for both its shapes. The same one, by id, or by its label; labels may repeat (three guitars).
  type Drawing = { id: string; shapes: [above?: StageObject, front?: StageObject] };
  const drawings = (...lists: StageObject[][]) => {
    const all = new Map<string, Drawing>();
    lists.forEach((list, view) => list.forEach((o) => {
      if (!all.has(o.id)) all.set(o.id, { id: o.id, shapes: [] });
      all.get(o.id)!.shapes[view] = o;
    }));
    return [...all.values()];
  };
  const labelOf = (d: Drawing) => plain((d.shapes[0] ?? d.shapes[1])!.label.trim());
  /** Nothing here would change: each shape that both have is the same, and there is one, or else the label is. */
  const fits = (x: Drawing, d: Drawing) => {
    const both = [0, 1].filter((v) => x.shapes[v] && d.shapes[v]);
    return both.length ? both.every((v) => same({ ...x.shapes[v], id: "" }, { ...d.shapes[v], id: "" })) : !!labelOf(d) && labelOf(x) === labelOf(d);
  };
  const drawnHere = drawings(show.stage, show.front ?? []), drawn = new Set<string>(), taken = new Set(drawnHere.map((d) => d.id));
  for (const d of drawings(from.stage ?? [], from.front ?? [])) {
    const free = drawnHere.filter((x) => !drawn.has(x.id));
    const twin = free.find((x) => fits(x, d) && (x.shapes[0] || !d.shapes[0]) && (x.shapes[1] || !d.shapes[1])) ?? free.find((x) => x.id === d.id) ?? free.find((x) => labelOf(d) && labelOf(x) === labelOf(d));
    const mine = twin && (way === "replace" || fits(twin, d));
    const id = mine ? twin.id : freshId(d.id, taken);
    drawn.add(id), taken.add(id);
    d.shapes.forEach((o, view) => {
      if (!o) return;
      const list = view ? (show.front ??= []) : show.stage;
      const spot = list.findIndex((x) => x.id === id);
      if (spot < 0) list.push({ ...o, id });
      else list[spot] = { ...o, id };
    });
  }

  // One note starts one thing: with two, whichever came last would win on stage.
  const notesHere = [...show.midi.mappings];
  /** One without a channel listens on them all. */
  const heard = (a: MidiMapping, b: MidiMapping) => a.note === b.note && (a.kind ?? "note") === (b.kind ?? "note") && (a.channel == null || b.channel == null || a.channel === b.channel);
  for (const mapping of from.midi ?? []) {
    const m = { ...mapping, action: action(mapping.action) };
    const clash = notesHere.filter((x) => heard(x, m));
    if (clash.some((x) => same(x, m))) continue;
    if (clash.length && way === "both") { if (!notesKept.includes(m.note)) notesKept.push(m.note); continue; }
    show.midi.mappings = show.midi.mappings.filter((x) => !clash.includes(x));
    show.midi.mappings.push(m);
  }
  for (const rule of from.rules ?? []) {
    const r = { ...rule, action: action(rule.action) };
    const { action: _, ...when } = r;
    const spot = show.proPresenter.rules.findIndex((x) => { const { action: __, ...w } = x; return same(w, when); });
    if (spot < 0) show.proPresenter.rules.push(r);
    else if (way === "replace") show.proPresenter.rules[spot] = r;
  }
  return { show, renamed, unpatched, notesKept, missing };
}
