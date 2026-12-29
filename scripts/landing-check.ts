// Where lights land (src/lib/landing.ts). Run by `npm run check`.
import assert from "node:assert/strict";
import { HEIGHT, LEAST_SIZE, MOST_SIZE, nearest, pulled, sizeTo } from "../src/lib/landing.ts";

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
console.log("landing: fine");
