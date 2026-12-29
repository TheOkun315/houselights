// Where lights land on the stage plan. Pure sums, shared by the drawing and the dragging; tried by
// scripts/landing-check.ts.
export const USUAL_SIZE = 0.07;
export const LEAST_SIZE = 0.02;
export const MOST_SIZE = 0.5;
/** A pool is as wide as `size` says, of the plan's width; how high, of the plan's height. Plans are wider than high, and the strip on
 * Live much wider still: this way a pool covers the same part of the plan everywhere. */
export const HEIGHT = 1.6;

type Point = { x: number; y: number };
const within = (v: number, least = 0, most = 1) => Math.min(most, Math.max(least, v));
const round = (v: number) => Math.round(v * 200) / 200;

/** Several lights pulled out together keep their distances, as far as the plan goes. */
export function pulled(from: Point[], by: Point): Point[] {
  const most = (v: number, of: number[]) => Math.min(1 - Math.max(...of), Math.max(-Math.min(...of), v));
  if (!from.length) return [];
  const b = { x: most(by.x, from.map((p) => p.x)), y: most(by.y, from.map((p) => p.y)) };
  return from.map((p) => ({ x: round(within(p.x + b.x)), y: round(within(p.y + b.y)) }));
}

/** The size when its edge is pulled to `to`: `middle` and `to` as parts of the plan. */
export const sizeTo = (middle: Point, to: Point) => Math.round(within(Math.hypot(to.x - middle.x, (to.y - middle.y) / HEIGHT), LEAST_SIZE, MOST_SIZE) * 200) / 200;

/** Which of the places a light is drawn at is nearest to where it lands. */
export const nearest = (places: Point[], to: Point): Point =>
  places.reduce((best, p) => (Math.hypot(p.x - to.x, p.y - to.y) < Math.hypot(best.x - to.x, best.y - to.y) ? p : best));
