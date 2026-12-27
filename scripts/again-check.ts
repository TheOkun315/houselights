// Drawing lights again on the plan (src/lib/again.ts). Run by `npm run check`.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { beside, MOST_PLACES, moved } from "../src/lib/again.ts";

const row = (y: number, n = 10, x = 0.05, gap = 0.09) => Array.from({ length: n }, (_, i) => ({ x: x + i * gap, y }));
const column = (x: number, n = 9) => Array.from({ length: n }, (_, i) => ({ x, y: 0.05 + i * 0.11 }));
const on = (set: { x: number; y: number }[], by: { x: number; y: number }) => assert.ok(set.every((p) => p.x + by.x >= 0 && p.x + by.x <= 1 && p.y + by.y >= 0 && p.y + by.y <= 1));

// A row goes below itself, at the bottom above, and past what is drawn there.
assert.deepEqual(beside(row(0.3), row(0.3)), { x: 0, y: 0.1 });
assert.deepEqual(beside(row(0.95), row(0.95)), { x: 0, y: -0.1 });
assert.deepEqual(beside(row(0.3), [...row(0.3), ...row(0.4)]), { x: 0, y: -0.1 });
assert.deepEqual(beside(row(0.3), [...row(0.3), ...row(0.4), ...row(0.2)]), { x: 0, y: 0.2 });
// Two rows keep their own spacing.
assert.deepEqual(beside([...row(0.2), ...row(0.35)], [...row(0.2), ...row(0.35)]), { x: 0, y: 0.3 });
// A column, and one alone, to the right; at the right edge not back over the one before.
assert.deepEqual(beside(column(0.3), column(0.3)), { x: 0.08, y: 0 });
assert.deepEqual(beside([{ x: 0.5, y: 0.5 }], [{ x: 0.5, y: 0.5 }]), { x: 0.08, y: 0 });
assert.deepEqual(beside([{ x: 0.95, y: 0.5 }], row(0.5, 2, 0.87, 0.08)), { x: 0, y: 0.1 });
// Big drawings do not lie on each other; and with no room at all it still shows, on the plan.
assert.equal(beside(row(0.3, 3), row(0.3, 3), { x: 0.1, y: 0.25 }).y, 0.25);
const full = Array.from({ length: 100 }, (_, i) => ({ x: (i % 10) / 9, y: Math.floor(i / 10) / 9 }));
assert.deepEqual(beside(full, full), { x: 0, y: 0 });
const most = full.map((p) => ({ x: p.x * 0.96, y: p.y * 0.96 }));
assert.deepEqual(beside(most, most), { x: 0.03, y: 0.03 });
for (const set of [row(0.3), row(0.95), column(0.9), most]) on(set, beside(set, set));
assert.deepEqual(moved({ x: 0.99, y: 0.1 }, { x: 0.03, y: 0.2 }), { x: 1, y: 0.3 });
assert.ok(readFileSync("src-tauri/engine/src/show.rs", "utf8").includes(`MAX_COPIES: usize = ${MOST_PLACES - 1};`), "MAX_COPIES in show.rs");
console.log("Drawing again: OK");
