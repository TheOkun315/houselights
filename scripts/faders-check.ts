// Linked faders (src/lib/faders.ts). Run by `npm run check`.
import assert from "node:assert/strict";
import { together } from "../src/lib/faders.ts";

const near = (got: Record<string, number>, want: Record<string, number>) => {
  assert.deepEqual(Object.keys(got).sort(), Object.keys(want).sort());
  for (const id in want) assert.ok(Math.abs(got[id] - want[id]) < 1e-9, `${id}: ${got[id]}, not ${want[id]}`);
};
const at = { stage: 0.8, house: 0.4 };
near(together("stage", 0.4, at, {}), { stage: 0.4, house: 0.2 });
near(together("house", 0.8, at, {}), { stage: 1, house: 0.8 });
near(together("stage", 0, at, {}), { stage: 0, house: 0 });
// Up again from all the way down: as they were; or together, when that is not known.
near(together("house", 0.2, { stage: 0, house: 0 }, at), { stage: 0.4, house: 0.2 });
near(together("house", 0.2, { stage: 0, house: 0 }, {}), { stage: 0.2, house: 0.2 });
near(together("house", 0.2, { stage: 0, house: 0, choir: 0 }, at), { stage: 0.4, house: 0.2, choir: 0.2 });
near(together("house", 0.2, { stage: 0, house: 0 }, { stage: 0.5, house: 0 }), { stage: 0.2, house: 0.2 });
// One that comes from below picks the others up on the way, and never pulls them down.
near(together("house", 0.3, { stage: 0.6, house: 0 }, at), { stage: 0.6, house: 0.3 });
near(together("house", 0.9, { stage: 0.6, house: 0 }, at), { stage: 0.9, house: 0.9 });
near(together("house", 0.5, { house: 0.3 }, {}), { house: 0.5 });
console.log("Linked faders: OK");
