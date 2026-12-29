// The stage from above and from the front (src/lib/views.ts). Run by `npm run check`.
import assert from "node:assert/strict";
import { between, putBack, seenFrom, UNSAID } from "../src/lib/views.ts";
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
console.log("views: fine");
