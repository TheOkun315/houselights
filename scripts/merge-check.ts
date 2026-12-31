// Tries src/lib/merge.ts, run by `npm run check` (Node runs this TypeScript as it is).
import assert from "node:assert/strict";
import { hasContent, merge, repeatable, type Incoming } from "../src/lib/merge.ts";
import type { Show } from "../src/lib/api.ts";

let n = 0;
const random = () => (0xabc000 + ++n).toString(16) + "ffff";
const profile = (id: string, channels: number) => ({ id, name: id, channels: Array.from({ length: channels }, (_, i) => ({ name: `c${i}`, role: "other" })) });
const light = (id: string, name: string, address: number, type = "par") => ({ id, name, description: "", profile: type, address, x: 0.5, y: 0.5, followsMaster: true, house: false, shape: "round", upright: false });
const preset = (id: string, name: string, on: Record<string, number>) => ({ id, name, color: "#fff", look: Object.fromEntries(Object.entries(on).map(([f, v]) => [f, { c0: v }])) });
const scene = (id: string, name: string, presets: string[] = [], look = {}) => ({ id, name, color: "#fff", fade: 1, fadeOut: null, solo: true, presets, effects: [], look });
const show = (parts: object) => ({ format: 1, name: "Here", profiles: [profile("par", 4), profile("bar", 8)], fixtures: [], groups: [], presets: [], effects: [], scenes: [], cues: [],
  macros: [], stage: [], osc: {}, midi: { enabled: true, mappings: [], offSources: [] }, proPresenter: { enabled: true, host: "", port: 0, rules: [] }, ...parts }) as unknown as Show;
const fire = (id: string) => ({ do: "fireScene", scene: id, fade: null });
const names = (list: { name: string }[]) => list.map((x) => x.name);

const here = show({
  fixtures: [light("l1", "P1", 1), light("l2", "P2", 11)],
  groups: [{ id: "g", name: "Front", fixtures: ["l1"] }],
  presets: [preset("lk-preset-aaaa1111", "Blue/White", { l1: 10 }), preset("mine", "Only here", { l2: 1 })],
  scenes: [scene("worship", "Worship", ["lk-preset-aaaa1111"]), scene("own", "Own")],
  cues: [{ id: "c1", name: "Worship", scene: "worship", fade: null, follow: null }],
  midi: { enabled: true, offSources: [], mappings: [{ note: 3, channel: null, action: fire("worship") }] },
});
// Another project: other ids, the same light at address 1, one overlapping P2, a type of its own at address 40.
const file = {
  profiles: [profile("par", 4), profile("bar", 8)],
  fixtures: [light("x1", "P1", 1), light("x2", "Bar", 9, "bar"), light("x3", "P2", 40)],
  groups: [{ id: "g9", name: "front", fixtures: ["x1", "x3"] }],
  presets: [preset("lk-preset-4563beef", "Blue/White", { x1: 99 }), preset("lk-preset-6789beef", "Blue/White", { x3: 5 })],
  scenes: [scene("s9", "Worship", ["lk-preset-4563beef"], { x3: { c0: 7 } })],
  cues: [{ id: "c9", name: "Worship", scene: "s9", fade: null, follow: null }],
  macros: [{ id: "m", name: "Go", color: "", repeat: false, steps: [{ wait: 0, action: fire("s9") }] }],
  midi: [{ note: 3, channel: null, action: fire("s9") }, { note: 4, channel: null, action: fire("s9") }],
} as unknown as Incoming;
const before = structuredClone(here);

{ // Keep everything from both.
  const { show: s, renamed, unpatched, notesKept } = merge(here, file, "both", random);
  assert.deepEqual(here, before, "the show given is left alone");
  assert.deepEqual(names(s.presets), ["Blue/White", "Only here", "Blue/White 4563", "Blue/White 6789"]);
  assert.deepEqual(s.presets[0], here.presets[0]);
  assert.equal(s.scenes[0].name, "Worship");
  const added = s.scenes.find((x) => x.id === "s9")!;
  assert.match(added.name, /^Worship [0-9A-F]{4}$/);
  assert.deepEqual(names(s.fixtures), ["P1", "P2", "Bar", s.fixtures[3].name], "one P1: it is the same light");
  assert.match(s.fixtures[3].name, /^P2 [0-9A-F]{4}$/);
  assert.deepEqual(unpatched, ["Bar"]);
  assert.equal(s.fixtures[2].address, 0, "never two lights on one channel");
  assert.deepEqual(s.presets[2].look, { l1: { c0: 99 } }, "its presets drive the light that is here");
  assert.deepEqual([notesKept, s.midi.mappings.map((m) => m.note)], [[3], [3, 4]]);
  assert.deepEqual(s.midi.mappings[0].action, fire("worship"));
  assert.equal(s.cues.length, 2);
  assert.equal(s.cues[1].name, added.name, "a cue named after its scene still is");
  assert.equal(renamed.length, 5);
  // The same file again: nothing is doubled.
  const again = merge(s, file, "replace", random).show;
  assert.equal(again.fixtures.length, 4);
}
{ // Merge and replace.
  const { show: s } = merge(here, file, "replace", random);
  assert.deepEqual(names(s.presets), ["Blue/White", "Only here", "Blue/White 6789"], "what is only here stays");
  assert.equal(s.presets[0].id, "lk-preset-aaaa1111", "and what is in both keeps its id");
  assert.deepEqual(s.presets[0].look, { l1: { c0: 99 } });
  assert.deepEqual(names(s.scenes), ["Worship", "Own"]);
  assert.deepEqual([s.scenes[0].id, s.scenes[0].presets], ["worship", ["lk-preset-aaaa1111"]]);
  assert.deepEqual(s.groups, [{ id: "g", name: "front", fixtures: ["l1", s.fixtures[3].id] }]);
  assert.deepEqual(s.midi.mappings.map((m) => (m.action as { scene: string }).scene), ["worship", "worship"]);
  assert.equal(s.macros[0].steps[0].action.do === "fireScene" && s.macros[0].steps[0].action.scene, "worship");
  assert.equal(s.cues.length, 1);
}
{ // The very same show brought in again changes nothing, either way.
  const whole = { profiles: here.profiles, fixtures: here.fixtures, groups: here.groups, presets: here.presets, scenes: here.scenes, cues: here.cues, midi: here.midi.mappings } as Incoming;
  for (const way of ["replace", "both"] as const) assert.deepEqual(merge(here, whole, way, random).show, { ...before, effects: [] });
}
{ // Only the scenes, without the lights: they find the lights here by address.
  const { show: s } = merge(here, { knownLights: file.fixtures, presets: file.presets, scenes: file.scenes }, "both", random);
  assert.equal(s.fixtures.length, 2);
  assert.deepEqual(s.presets[2].look, { l1: { c0: 99 } });
}
{ // Into an empty show it all comes as it is.
  const { show: s, renamed } = merge(show({ profiles: [] }), file, "replace", random);
  assert.deepEqual([s.fixtures.length, s.scenes[0].id, s.fixtures.every((f) => f.address > 0)], [3, "s9", true]);
  assert.deepEqual(renamed, [{ from: "Blue/White", to: "Blue/White 6789" }], "two of one name can be told apart");
}
{ // A light that moved makes room for a new one, whichever comes first in the file.
  const { show: s, unpatched } = merge(here, { fixtures: [light("new", "New", 1), light("l1", "P1", 101)] as never }, "replace", random);
  assert.deepEqual([unpatched, s.fixtures.map((f) => [f.name, f.address])], [[], [["P1", 101], ["P2", 11], ["New", 1]]]);
}
{ // A device type of the same id but another kind: the light that is only here keeps its own (review 86).
  const other = { profiles: [profile("par", 9)], fixtures: [light("z", "Z", 200)] } as never;
  const { show: s } = merge(here, other, "replace", random);
  assert.equal(s.profiles.find((p) => p.id === s.fixtures.find((f) => f.id === "l1")!.profile)!.channels.length, 4);
  assert.equal(s.profiles.find((p) => p.id === s.fixtures.find((f) => f.id === "z")!.profile)!.channels.length, 9);
}
{ // As many channels at the same address, but other ones: not the same light, so its looks never drive the one here.
  const strange = { ...profile("strange", 4), channels: profile("strange", 4).channels.map((c) => ({ ...c, name: `x${c.name}` })) };
  const { show: s, unpatched } = merge(here, { profiles: [strange], fixtures: [light("q", "Q", 1, "strange")], presets: [preset("qp", "Q look", { q: 4 })] } as never, "both", random);
  assert.deepEqual([unpatched, Object.keys(s.presets.find((p) => p.id === "qp")!.look)], [["Q"], ["q"]]);
}
{ // Drawings only here stay; a note on every channel is taken on each one of them.
  const box = (id: string, label: string, x: number) => ({ id, label, x, y: 0, width: 0.1, height: 0.1 });
  const mine = { ...here, stage: [box("a", "Piano", 0.1), box("b", "Drums", 0.2)] } as Show;
  const file2 = { stage: [box("a9", "drums", 0.7), box("c9", "Pulpit", 0.5)], midi: [{ note: 3, channel: 1, action: fire("own") }] } as never;
  const replace = merge(mine, file2, "replace", random).show, both = merge(mine, file2, "both", random);
  assert.deepEqual(replace.stage.map((o) => [o.id, o.label, o.x]), [["a", "Piano", 0.1], ["b", "drums", 0.7], ["c9", "Pulpit", 0.5]]);
  assert.equal(replace.midi.mappings.length, 1);
  assert.deepEqual([both.show.stage.length, both.show.midi.mappings.length, both.notesKept], [4, 1, [3]]);
}
{ // A drawing has one id for its shapes in both views, also after a merge.
  const box = (id: string, label: string, x: number) => ({ id, label, x, y: 0.4, width: 0.2, height: 0.1 });
  const ids = (s: Show) => [s.stage, s.front ?? []].map((l) => l.map((o) => `${o.id} ${o.label} ${o.x}`));
  const file = (p: string, x: number) => ({ stage: [box("p", p, x)], front: [box("p", p, x)] }) as never;
  const onlyAbove = { ...here, stage: [box("p", "Pulpit", 0.1)] } as Show;
  const kept = merge(onlyAbove, file("Piano", 0.7), "both", random).show, id = kept.stage[1].id;
  assert.notEqual(id, "p");
  assert.deepEqual(ids(kept), [["p Pulpit 0.1", `${id} Piano 0.7`], [`${id} Piano 0.7`]], "its front shape does not go to another drawing");
  const two = { ...onlyAbove, front: [box("p", "Pulpit", 0.1)] } as Show, other = merge(two, file("Piano", 0.7), "both", random).show;
  assert.equal(other.stage[1].id, other.front![1].id);
  assert.deepEqual(ids(merge(two, file("Piano", 0.7), "replace", random).show), [["p Piano 0.7"], ["p Piano 0.7"]]);
  assert.deepEqual(ids(merge(two, file("Pulpit", 0.1), "both", random).show), [["p Pulpit 0.1"], ["p Pulpit 0.1"]], "twice the same changes nothing");
  assert.deepEqual(ids(merge(onlyAbove, file("Pulpit", 0.1), "both", random).show), [["p Pulpit 0.1"], ["p Pulpit 0.1"]], "the shape it had not yet is added");
  const byName = { stage: [box("z", "pulpit", 0.6)], front: [box("z", "pulpit", 0.6)] } as never;
  assert.deepEqual(ids(merge(two, byName, "replace", random).show), [["p pulpit 0.6"], ["p pulpit 0.6"]]);
}
{ // Lights that are neither wanted nor here are named.
  assert.deepEqual(merge(here, { knownLights: [light("l1", "P1", 1), light("far", "Far", 300)] as never }, "both", random).missing, ["Far"]);
  assert.deepEqual([hasContent(show({})), hasContent(show({ macros: [{}] }))], [false, true]);
  const signs = repeatable(random);
  assert.equal(signs()(), signs()());
}
console.log("merge: fine");
