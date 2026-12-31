// The stage from above and from the front (src/lib/views.ts). Run by `npm run check`.
import assert from "node:assert/strict";
import { between, counterpart, lay, layAll, onlyThere, putBack, restack, seenFrom, share, UNSAID } from "../src/lib/views.ts";
import type { Show } from "../src/lib/api.ts";

const show = { name: "S", stage: [{ id: "p", label: "Platform", x: 0, y: 0, width: 1, height: 1 }], front: [{ id: "f", label: "Drums", x: 0, y: 0.5, width: 0.1, height: 0.1 }],
  fixtures: [{ id: "a", name: "A", x: 0.1, y: 0.2, high: 0.9, copies: [{ x: 0.3, y: 0.4, high: 0.5 }, { x: 0.5, y: 0.6 }] }, { id: "b", name: "B", x: 0.7, y: 0.8 }] } as unknown as Show;
const before = structuredClone(show);
const near = (a: number, b: number) => assert.ok(Math.abs(a - b) < 1e-3, `${a} is not ${b}`);

assert.equal(seenFrom(show, "above"), show);
const front = seenFrom(show, "front");
assert.deepEqual(show, before, "looking changes nothing");
near(front.fixtures[0].y, 0.1); near(front.fixtures[0].copies![0].y, 0.5); near(front.fixtures[1].y, 1 - UNSAID);
assert.equal(front.stage[0].label, "Drums");

{ // Looked at and put back as it was: nothing changed, and B's height is still for somebody to say.
  const same = structuredClone(show);
  putBack(same, structuredClone(front));
  assert.deepEqual(same, before);
}
{ // Moved in the front view: left to right in both, height in this one, and how far back it hangs stays.
  const s = structuredClone(show), f = structuredClone(front);
  Object.assign(f.fixtures[1], { x: 0.75, y: 1 });
  Object.assign(f.fixtures[0].copies![0], { y: 0.25 });
  f.fixtures[0].copies!.push({ x: 0.9, y: 0.3 });
  f.stage.push({ id: "g", label: "Cross", x: 0.5, y: 0.2, width: 0.1, height: 0.1 });
  putBack(s, f);
  assert.deepEqual([s.fixtures[1].x, s.fixtures[1].y, s.fixtures[1].high], [0.75, 0.8, 0], "on the floor");
  assert.deepEqual(s.fixtures[0].copies!.map((c) => [c.x, c.y, c.high]), [[0.3, 0.4, 0.75], [0.5, 0.6, undefined], [0.9, 0.2, 0.7]], "a new one is as far back as its light");
  assert.deepEqual([s.stage.length, s.front!.length], [1, 2]);
}
{ // The first drawing taken away in the front view: a copy takes its place, and what nobody said of it stays unsaid.
  const s = structuredClone(show), f = structuredClone(front), [, last] = f.fixtures[0].copies!;
  Object.assign(f.fixtures[0], { high: undefined }, last, { copies: [] });
  putBack(s, f);
  const a = s.fixtures[0];
  assert.deepEqual([a.x, a.y, a.high ?? null, a.copies!.length], [0.5, 0.6, null, 0]);
}
{ // On the way: at the ends each view, halfway in the middle, left to right never moving.
  const ys = (s: Show) => s.fixtures.flatMap((f) => [f, ...(f.copies ?? [])].map((p) => p.y));
  ys(between(show, "front", 0)).forEach((y, i) => near(y, ys(show)[i]));
  ys(between(show, "above", 1)).forEach((y, i) => near(y, ys(front)[i]));
  near(between(show, "front", 0.5).fixtures[0].y, 0.15);
  assert.equal(between(show, "front", 0.5).fixtures[0].x, 0.1);
}
{ // One drawing with two shapes: name, left to right and width shared, height and depth each view's own.
  const box = (id: string, label: string, x: number, y: number, width: number, height: number) => ({ id, label, x, y, width, height });
  const s = { ...structuredClone(show), stage: [box("p", "Platform", 0.2, 0.4, 0.6, 0.3), box("only", "Seating", 0, 0.8, 1, 0.2)], front: [box("p", "Platform", 0.2, 0.7, 0.6, 0.04), box("t", "", 0.1, 0.2, 0.5, 0.006)] } as Show;
  const half = between(s, "front", 0.5).stage;
  assert.deepEqual(half.map((o) => o.id), ["p", "t"]);
  near(half[0].y, 0.55); near(half[0].height, 0.17); near(half[1].y, 0.2);
  const moved = structuredClone(s);
  Object.assign(moved.front![0], { x: 0.1, width: 0.7, y: 0.75, label: "Stage" });
  moved.front!.push(box("new", "Cross", 0.5, 0.3, 0.05, 0.2));
  share(s, moved, "front");
  assert.deepEqual(moved.stage[0], box("p", "Stage", 0.1, 0.4, 0.7, 0.3));
  assert.deepEqual(moved.stage.map((o) => o.id), ["p", "only", "new"], "a new one is in both");
  const gone = structuredClone(moved);
  gone.stage = gone.stage.filter((o) => o.id !== "p");
  share(moved, gone, "above");
  assert.ok(gone.front!.some((o) => o.id === "p") && !gone.stage.some((o) => o.id === "p"), "taken away here, it stays there");
  assert.deepEqual(onlyThere(s, "above").map((o) => [o.id, o.height]), [["t", 0.006]], "a truss stays a line");
  assert.deepEqual(onlyThere(s, "front").map((o) => o.id), ["only"]);
  assert.ok(counterpart(box("x", "", 0, 0.3, 0.1, 0.4), "above").height <= 0.08);
}
{ // Which drawing lies over which: steps go past what it overlaps, and a big new one goes under the small ones on it.
  const box = (id: string, x: number, width: number, height = width) => ({ id, label: id, x, y: 0.4, width, height });
  const list = [box("guitar", 0.1, 0.1), box("far", 0.9, 0.05), box("keys", 0.3, 0.1), box("platform", 0, 0.6), box("singer", 0.4, 0.05)];
  const ids = (l: { id: string }[]) => l.map((o) => o.id).join(" ");
  const once = restack(list, "platform", false), twice = restack(once, "platform", false);
  assert.equal(ids(once), "guitar far platform keys singer");
  assert.equal(ids(twice), "platform guitar far keys singer");
  assert.equal(restack(twice, "platform", false), twice, "nothing lower to go under");
  assert.equal(ids(restack(twice, "platform", true)), "guitar platform far keys singer");
  assert.equal(ids(restack(list, "guitar", true)), "far keys platform guitar singer");
  assert.equal(restack(list, "far", true), list);
  assert.equal(restack(list, "nobody", true), list);
  const fresh = [box("guitar", 0.1, 0.1), box("far", 0.9, 0.05)];
  lay(fresh, box("platform", 0, 0.6)); lay(fresh, box("pulpit", 0.2, 0.03));
  assert.equal(ids(fresh), "platform guitar far pulpit");
  const some = [box("pulpit", 0.45, 0.06)];
  layAll(some, [box("person", 0.2, 0.05), box("stage", 0, 0.9)]);
  assert.equal(ids(some), "stage pulpit person", "what is brought over goes under what is smaller, whichever comes first");
}
{ // Where a light lands stays, whichever view things are moved in, and is not touched by looking.
  const s = structuredClone(show); s.fixtures[0].lands = { x: 0.4, y: 0.6, size: 0.1 };
  const f = structuredClone(seenFrom(s, "front")), was = structuredClone(s);
  Object.assign(f.fixtures[0], { x: 0.2, y: 0.5 });
  putBack(s, f); share(was, s, "front");
  assert.deepEqual([s.fixtures[0].lands, s.fixtures[0].high, s.fixtures[0].y], [{ x: 0.4, y: 0.6, size: 0.1 }, 0.5, 0.2]);
}
console.log("views: fine");
