// Cues that leave the speaker in the dark (src/lib/darkCues.ts). Run by `npm run check`.
import assert from "node:assert/strict";
import { darkCues } from "../src/lib/darkCues.ts";

const fixtures = ["a", "b", "par"].map((id) => ({ id, name: id }));
const show = (more: object = {}) => ({
  fixtures, groups: [{ id: "g", name: "Speaker", fixtures: ["a", "b", "gone"], keepLit: true }, { id: "p", name: "PARs", fixtures: ["par"] }],
  scenes: [{ id: "s" }], cues: [{ id: "1", scene: "s" }, { id: "2", scene: "s" }, { id: "3", scene: "s" }], ...more,
}) as any;
const look = (a: number, b: number, par: number) => Object.fromEntries(Object.entries({ a, b, par }).map(([id, brightness]) => [id, { values: {}, color: "#ffffff", brightness }]));

// One of its lights is enough; a glimmer is not; other groups do not count.
assert.deepEqual(darkCues(show(), [look(0, 0.5, 0), look(0.05, 0, 1), look(1, 1, 0)]), [[], ["Speaker"], []]);
// Nothing is said about a look that is not there yet, a group without lights, or without a tick.
assert.deepEqual(darkCues(show(), []), [[], [], []]);
assert.deepEqual(darkCues(show({ groups: [{ id: "g", name: "Speaker", fixtures: ["gone"], keepLit: true }] }), [look(0, 0, 0)]), [[], [], []]);
assert.deepEqual(darkCues(show({ groups: [{ id: "g", name: "Speaker", fixtures: ["a"] }] }), [look(0, 0, 0)]), [[], [], []]);
console.log("Dark cues: OK");
