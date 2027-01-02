// Quick changes one after another (src/lib/latest.ts). Run by `npm run check`.
import assert from "node:assert/strict";
import { Latest } from "../src/lib/latest.ts";

const soon = (ms: number) => new Promise((done) => setTimeout(done, ms));
let kept: number[] = [], said: number[] = [], mine: number[] | undefined, sent = 0, works = true;
const latest = new Latest<number[]>(
  async (value) => {
    sent++;
    // The first is the slowest: it must not land on top of a later one.
    await soon(sent === 1 ? 40 : 5);
    if (works) kept = value;
    return works;
  },
  (value) => (mine = value),
);
const shown = () => mine ?? said;
const add = (n: number) => latest.set([...shown(), n]);
const hear = () => latest.heard((said = [...kept]));

// Seven clicks before LightUsher says anything: all of them stay, and not each is sent.
for (let n = 1; n <= 6; n++) void add(n);
assert.deepEqual(shown(), [1, 2, 3, 4, 5, 6], "shown at once");
hear();
assert.deepEqual(shown(), [1, 2, 3, 4, 5, 6], "an older word changes nothing");
await add(7);
assert.deepEqual([kept, sent], [[1, 2, 3, 4, 5, 6, 7], 1]);
hear();
assert.deepEqual([mine, shown()], [undefined, [1, 2, 3, 4, 5, 6, 7]], "what LightUsher says counts again");

// Another while one is on its way.
const first = add(8);
await soon(1);
await add(9);
await first;
assert.deepEqual([kept.slice(-2), sent], [[8, 9], 3]);
hear();

// One that could not be kept is not shown as if it were.
works = false;
await add(10);
assert.deepEqual([mine, shown().at(-1)], [undefined, 9]);
works = true;

// Changed somewhere else meanwhile: not at once, but in the end what LightUsher says.
await add(11);
kept = [1];
hear();
assert.equal(shown().at(-1), 11);
const now = Date.now;
Date.now = () => now() + 4000;
hear();
assert.deepEqual(shown(), [1]);
console.log("Quick changes: OK");
