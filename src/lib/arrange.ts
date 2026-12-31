// Arranging the stage so that it comes out even: everything goes by its middle, and the grid spreads from the middle of the plan. Pure sums,
// tried by scripts/arrange-check.ts.
export type Point = { x: number; y: number };
export type Box = Point & { width: number; height: number };

/** One step of the grid, of the plan's width or height. The middle of the plan is on a step. */
export const STEP = 0.01;
const LEAST = 0.02;
const clean = (v: number) => Math.round(v * 1e5) / 1e5;
const within = (v: number, least: number, most: number) => Math.max(least, Math.min(most, v));
export const toStep = (v: number) => clean(Math.round(v / STEP) * STEP);
export const middle = (b: Box): Point => ({ x: clean(b.x + b.width / 2), y: clean(b.y + b.height / 2) });

/** As wide as it is, its middle on `at`, as far as the plan goes. */
export const placed = (b: Box, at: Point): Box => ({ ...b, x: clean(within(at.x - b.width / 2, 0, 1 - b.width)), y: clean(within(at.y - b.height / 2, 0, 1 - b.height)) });

/** Moved, and its middle put on the grid. */
export const shifted = (b: Box, by: Point): Box => placed(b, { x: toStep(b.x + b.width / 2 + by.x), y: toStep(b.y + b.height / 2 + by.y) });

/** The far edge of one side pulled by `by`. The near edge goes as far the other way, so that the middle stays; with `alone` only this one moves. */
function stretch(at: number, size: number, by: number, alone: boolean): [number, number] {
  if (!by) return [at, size];
  if (alone) return [at, clean(within(toStep(at + size + by) - at, LEAST, 1 - at))];
  const mid = at + size / 2, half = within(toStep(size / 2 + by), LEAST / 2, Math.min(mid, 1 - mid));
  return [clean(mid - half), clean(half * 2)];
}
export function resized(b: Box, by: Point, alone = false): Box {
  const [x, width] = stretch(b.x, b.width, by.x, alone), [y, height] = stretch(b.y, b.height, by.y, alone);
  return { ...b, x, y, width, height };
}
/** Typed sizes: the middle stays here too. */
export function sized(b: Box, size: { width?: number; height?: number }): Box {
  const next = { ...b, width: within(size.width ?? b.width, LEAST, 1), height: within(size.height ?? b.height, LEAST, 1) };
  return placed(next, middle(b));
}

/** How far several places move together when they are pulled by `by`: they keep their distances, stop at the plan's edge, and the middle between
 *  the outermost comes to stand on the grid. */
export function together(of: Point[], by: Point): Point {
  const one = (all: number[], by: number) => {
    const least = Math.min(...all), most = Math.max(...all), mid = (least + most) / 2;
    if (Math.abs(by) < STEP / 2) return 0;
    return clean(within(toStep(mid + within(by, -least, 1 - most)) - mid, -least, 1 - most));
  };
  return of.length ? { x: one(of.map((p) => p.x), by.x), y: one(of.map((p) => p.y), by.y) } : by;
}
/** The middle between the outermost. */
export const between = (of: Point[]): Point => {
  const mid = (all: number[]) => clean((Math.min(...all) + Math.max(...all)) / 2);
  return { x: mid(of.map((p) => p.x)), y: mid(of.map((p) => p.y)) };
};

/** On the other side of the middle, just as far from it. */
export const mirrored = <T extends Point & { width?: number }>(p: T): T => ({ ...p, x: clean(1 - p.x - (p.width ?? 0)) });

/** Lines to show while something is moved to `at`: the middle of the plan, or what it is in line with. */
export function lines(at: Point, others: Point[]): { x?: number; y?: number } {
  const hit = (v: number, of: number[]) => [0.5, ...of].find((o) => Math.abs(o - v) < STEP / 4);
  return { x: hit(at.x, others.map((o) => o.x)), y: hit(at.y, others.map((o) => o.y)) };
}
