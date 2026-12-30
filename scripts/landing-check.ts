// Where lights land (src/lib/landing.ts). Run by `npm run check`.
import assert from "node:assert/strict";
import { HEIGHT, LEAST_SIZE, MOST_SIZE, nearest, pulled, sizeTo, wash } from "../src/lib/landing.ts";

const row = [{ x: 0.2, y: 0.1 }, { x: 0.4, y: 0.1 }, { x: 0.9, y: 0.1 }];
// Pulled together they keep their distances, and the first at the edge stops them all.
assert.deepEqual(pulled(row, { x: 0.05, y: 0.4 }), [{ x: 0.25, y: 0.5 }, { x: 0.45, y: 0.5 }, { x: 0.95, y: 0.5 }]);
assert.deepEqual(pulled(row, { x: 0.5, y: 2 }), [{ x: 0.3, y: 1 }, { x: 0.5, y: 1 }, { x: 1, y: 1 }]);
assert.deepEqual(pulled([], { x: 1, y: 1 }), []);
// As wide at the side as at the top, though the plan is wider than high; never too small to take hold of.
assert.equal(sizeTo({ x: 0.5, y: 0.5 }, { x: 0.6, y: 0.5 }), 0.1);
assert.equal(sizeTo({ x: 0.5, y: 0.5 }, { x: 0.5, y: 0.5 + 0.1 * HEIGHT }), 0.1);
assert.deepEqual([sizeTo({ x: 0, y: 0 }, { x: 0, y: 0 }), sizeTo({ x: 0, y: 0 }, { x: 1, y: 1 })], [LEAST_SIZE, MOST_SIZE]);
// A light drawn in two places shines from the nearer one.
assert.deepEqual(nearest(row, { x: 0.8, y: 0.9 }), row[2]);
// Pools add up to one surface: side by side an even wash without stripes, many on one place never solid, colours as light mixes them.
const W = 240, H = 160;
const pool = (x: number, color = [255, 255, 255], level = 1) => ({ x, y: 0.5, size: 0.09, color, level });
const dot = (pools: ReturnType<typeof pool>[], x = 0.5) => { const to = (H / 2 * W + Math.floor(x * W)) * 4; return [...wash(pools, W, H).slice(to, to + 4)]; };
for (const gap of [0.5, 0.75, 1, 1.33, 1.5]) {
  const row = Array.from({ length: 9 }, (_, i) => pool(0.5 + (i - 4) * gap * 0.09));
  const seen = Array.from({ length: 60 }, (_, i) => dot(row, 0.5 + (i / 59 - 0.5) * gap * 0.09 * 3)[3]);
  assert.ok(Math.max(...seen) - Math.min(...seen) <= 9, `stripes at ${gap}: ${Math.min(...seen)} to ${Math.max(...seen)}`);
}
const alone = dot([pool(0.5, [0, 0, 255])]);
assert.ok(alone[3] > 70 && alone[3] < 95 && dot([pool(0.5, [0, 0, 255], 0.5)])[3] < alone[3] * 0.7, "a tint, fainter when dimmed");
assert.ok(dot(Array(30).fill(pool(0.5)))[3] <= 154, "never more than 60%");
assert.deepEqual(dot([pool(0.5, [255, 0, 0]), pool(0.5, [0, 255, 0])]), [255, 255, 0, dot([pool(0.5, [255, 0, 0])])[3]]);
assert.equal(dot([pool(0.1)], 0.9)[3], 0);
console.log("landing: fine");
