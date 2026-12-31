// Arranging the stage evenly (src/lib/arrange.ts). Run by `npm run check`.
import assert from "node:assert/strict";
import { between, lines, middle, mirrored, resized, shifted, sized, together } from "../src/lib/arrange.ts";

const box = (x: number, y: number, width: number, height: number) => ({ x, y, width, height });
// Whatever its width, a box can stand exactly in the middle (an odd one used to stop half a step beside it).
for (const width of [0.05, 0.06, 0.25, 0.333]) assert.equal(middle(shifted(box(0.1, 0.1, width, 0.08), { x: 0.5 - 0.1 - width / 2 + 0.004, y: 0 })).x, 0.5);
assert.deepEqual(shifted(box(0.1, 0.1, 0.2, 0.2), { x: 9, y: -9 }), box(0.8, 0, 0.2, 0.2));
// Resizing is even on both sides, by whole steps, and stops at the nearer edge of the plan.
assert.deepEqual(resized(box(0.4, 0.4, 0.2, 0.2), { x: 0.021, y: -0.03 }), box(0.38, 0.43, 0.24, 0.14));
assert.deepEqual(resized(box(0.1, 0.4, 0.2, 0.2), { x: 0.5, y: 0 }), box(0, 0.4, 0.4, 0.2));
assert.deepEqual(resized(box(0.4, 0.4, 0.2, 0.2), { x: -1, y: -1 }), box(0.49, 0.49, 0.02, 0.02));
assert.deepEqual(resized(box(0.4, 0.4, 0.2, 0.2), { x: 0.05, y: 0 }, true), box(0.4, 0.4, 0.25, 0.2));
assert.deepEqual(sized(box(0.4, 0.4, 0.2, 0.2), { width: 0.1 }), box(0.45, 0.4, 0.1, 0.2));
assert.deepEqual(sized(box(0.8, 0.4, 0.2, 0.2), { width: 0.4 }), box(0.6, 0.4, 0.4, 0.2));
// Several keep their distances, their middle comes to the grid, and a small shake moves nothing.
const row = [{ x: 0.2, y: 0.1 }, { x: 0.45, y: 0.1 }];
const by = together(row, { x: 0.176, y: 0.001 });
assert.deepEqual(by, { x: 0.175, y: 0 });
assert.equal(between(row.map((p) => ({ x: p.x + by.x, y: p.y }))).x, 0.5);
assert.deepEqual(together(row, { x: 5, y: -5 }), { x: 0.55, y: -0.1 });
assert.deepEqual(mirrored(box(0.1, 0.3, 0.2, 0.1)), box(0.7, 0.3, 0.2, 0.1));
assert.equal(mirrored({ x: 0.35, y: 0 }).x, 0.65);
assert.deepEqual(lines({ x: 0.5, y: 0.301 }, [{ x: 0.1, y: 0.3 }]), { x: 0.5, y: 0.3 });
assert.deepEqual(lines({ x: 0.47, y: 0.2 }, []), { x: undefined, y: undefined });
console.log("arrange: fine");
