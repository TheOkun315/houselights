// Checks src/lib/playlistCues.ts (part of `npm run check`): what is guessed for a playlist, and what becomes of the cues.
import assert from "node:assert/strict";
import { fromPlaylist, offers } from "../src/lib/playlistCues.ts";
import { pastRows } from "../src/lib/pastCues.ts";
import { find } from "../src/lib/find.ts";
import { plain, readPlace } from "../src/lib/place.ts";

const scene = (id: string, name: string) => ({ id, name });
const show = {
  scenes: [scene("walk", "WALK IN"), scene("worship", "WORSHIP"), scene("quiet", "Worship, reflective"), scene("sermon", "SERMON"), scene("oracion", "Oración"), scene("video", "VIDEO")],
  cues: [
    { id: "c1", name: "Welcome", scene: "walk", fade: 2, follow: null, note: "after the countdown" },
    { id: "c2", name: "Old", scene: "video", fade: null, follow: null },
    { id: "c3", name: "Gone", scene: "deleted", fade: null, follow: null },
  ],
  proPresenter: { rules: [
    { kind: "header", how: "starts", text: "message", action: { do: "fireScene", scene: "sermon", fade: null } },
    { kind: "item", how: "contains", text: "bumper", action: { do: "goToCue", cue: "c2" } },
    { kind: "item", how: "is", text: "Welcome", action: { do: "fireScene", scene: "video", fade: null } },
  ] },
} as any;
const rows = (names: string[]) => names.map((n) => ({ name: n.replace(/^# /, ""), header: n.startsWith("# ") }));
const got = offers(show, rows(["welcome!", "# Message: Hope", "Series Bumper", "ORACION", "Worship set 1", "Worship - Reflective (slow)", "Amazing Grace", "Gone", "  ", "Reflective", "Message: Hope"]));
assert.deepEqual(got.map((o) => [o.name, o.scene, o.from, o.use]), [
  ["welcome!", "walk", "cue", true],
  ["Message: Hope", "sermon", "rule", true],
  ["Series Bumper", "video", "rule", true],
  ["ORACION", "oracion", "name", true],
  ["Worship set 1", "worship", "name", true],
  ["Worship - Reflective (slow)", "quiet", "name", true],
  ["Amazing Grace", "", "", false],
  ["Gone", "", "", false],
  ["Reflective", "quiet", "name", true],
  ["Message: Hope", "", "", false],
]);

let n = 0;
const newId = () => `new${++n}`;
const twice = offers(show, rows(["Welcome", "Amazing Grace", "WELCOME", "Worship"]));
const replaced = fromPlaylist(show, twice, { replace: true, follow: false }, newId).cues;
assert.deepEqual(replaced.map((c) => [c.id, c.name, c.scene, c.note]), [["c1", "Welcome", "walk", "after the countdown"], ["new1", "WELCOME", "walk", undefined], ["new2", "Worship", "worship", undefined]]);
const added = fromPlaylist(show, twice, { replace: false, follow: false }, newId).cues;
assert.deepEqual(added.map((c) => c.id), ["c1", "c2", "c3", "new3", "new4", "new5"], "adding never changes what is there");
assert.equal(new Set(added.map((c) => c.id)).size, added.length);
assert.equal(show.cues[0].name, "Welcome");

// With following: one rule for each name and kind; the one there for that name gives way, the others stay.
assert.equal(fromPlaylist(show, twice, { replace: true, follow: false }, newId).rules.length, 3);
n = 0;
const service = offers(show, rows(["# Welcome", "Welcome", "WELCOME", "# Worship"]));
const { cues, rules } = fromPlaylist(show, service, { replace: true, follow: true }, newId);
assert.deepEqual(cues.map((c) => c.id), ["c1", "new1", "new2", "new3"]);
assert.deepEqual(rules.map((r) => [r.kind, r.how, r.text, (r.action as any).cue ?? (r.action as any).scene]), [
  ["header", "starts", "message", "sermon"],
  ["item", "contains", "bumper", "c2"],
  ["item", "is", "Welcome", "new1"],
  ["header", "is", "Welcome", "c1"],
  ["header", "is", "Worship", "new3"],
]);
assert.equal(show.proPresenter.rules[2].action.do, "fireScene", "the show itself is not touched");

// From a past service: a wrong press put right, the same scene again and a scene that is gone are left unticked.
const start = (at: number, scene: string, name = scene) => ({ at, scene, name });
const past = pastRows(show, [start(0, "walk", "Welcome"), start(60, "sermon"), start(63, "worship"), start(90, "worship"), start(400, "gone"), start(900, "walk", "Walk out"), start(902, "walk", "Walk out")]);
assert.deepEqual(past.map((r) => [r.scene, r.use]), [["walk", true], ["sermon", false], ["worship", true], ["worship", false], ["", false], ["walk", true], ["walk", false]]);
assert.deepEqual(fromPlaylist(show, past, { replace: true, follow: false }, newId).cues.map((c) => [c.name, c.scene]), [["Welcome", "walk"], ["worship", "worship"], ["Walk out", "walk"]]);
assert.deepEqual(["33.448, -112.074", "33.44838° N, 112.07404° W", "-33.9 151.2", "33.4, 212", "33", "", "33°26'54\"N 112°04'26\"W", "Phoenix", "33.45 N, 112.07 N", "33.45 N, -112.07 E", "33.45 S 151.2 E", "33.45, -112.07 (church)"].map(readPlace),
  [[33.448, -112.074], [33.44838, -112.07404], [-33.9, 151.2], null, null, null, null, null, null, null, [-33.45, 151.2], null]);
assert.deepEqual(["São Paulo", "St. John's", "Đà Lạt", "  Winston-Salem, NC ", "서울", "Coeur d’Alene"].map(plain), ["sao paulo", "st johns", "da lat", "winston salem nc", "서울", "coeur dalene"]);
const names = (text: string) => find({ ...show, macros: [{ id: "m", name: "Big WORSHIP end" }] } as any, text).map((f) => f.key);
assert.deepEqual(names("wor"), ["scene worship", "scene quiet", "macro m"]);
assert.deepEqual([names("oracion"), names("reflective wor"), names(" 2"), names("ship"), names("zzz"), names("...")], [["scene oracion"], ["scene quiet"], ["cue c2"], ["scene worship", "scene quiet", "macro m"], [], []]);
console.log("Cues from a playlist and from a past service: OK");
