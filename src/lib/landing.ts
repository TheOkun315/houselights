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

/** One pool: its middle and reach as parts of the plan, its colour (0 to 255 each) and how bright it is, 0 to 1. */
export type Pool = { x: number; y: number; size: number; color: number[]; level: number };

/** No number of lights on one place comes to more than this much of their colour (Sam, 29 Dec: a tint, not a solid colour). */
const MOST = 0.6;
/** One light's middle is a little over half of that: 1 - e^-0.8. */
const DENSITY = 0.8;
/** Light spills past the ring that is drawn for its size, fading like a bell. With this reach, spots side by side come to one even wash
 * instead of a row of beads with stripes between them. */
const SPILL = 1.5;
/** The bell, cos², by the square of the distance: two of them half a width apart add up to exactly one. */
const BELL = Float32Array.from({ length: 257 }, (_, i) => (1 + Math.cos(Math.PI * Math.sqrt(i / 256))) / 2);

/** All pools as one surface, `w` by `h` dots of red, green, blue and see-through. The light is added up first and only then turned into a
 * tint; drawn one over the other, each overlap shows as a stripe. */
export function wash(pools: Pool[], w: number, h: number, into = new Uint8ClampedArray(w * h * 4)): Uint8ClampedArray {
  const [red, green, blue] = Array.from({ length: 3 }, () => new Float32Array(w * h));
  for (const { x, y, size, color: [r, g, b], level } of pools) {
    if (!(level > 0.01)) continue;
    const [cx, cy, rx, ry] = [x * w - 0.5, y * h - 0.5, Math.max(1, size * SPILL * w), Math.max(1, size * SPILL * HEIGHT * h)];
    const [left, right] = [Math.max(0, Math.ceil(cx - rx)), Math.min(w - 1, Math.floor(cx + rx))];
    for (let row = Math.max(0, Math.ceil(cy - ry)); row <= Math.min(h - 1, Math.floor(cy + ry)); row++) {
      const down = ((row - cy) / ry) ** 2;
      for (let column = left; column <= right; column++) {
        const far = down + ((column - cx) / rx) ** 2;
        if (far >= 1) continue;
        const light = BELL[(far * 256) | 0] * level, at = row * w + column;
        red[at] += light * r; green[at] += light * g; blue[at] += light * b;
      }
    }
  }
  for (let at = 0, to = 0; at < red.length; at++, to += 4) {
    const top = Math.max(red[at], green[at], blue[at]);
    if (!top) { into[to + 3] = 0; continue; }
    // Colours mix as light does: red and green make a yellow as strong as either.
    const scale = 255 / top;
    into[to] = red[at] * scale; into[to + 1] = green[at] * scale; into[to + 2] = blue[at] * scale;
    // A grain too fine to see, always the same one: else such faint colours come out in steps.
    const grain = (((at % w) * 7 + ((at / w) | 0) * 13) % 16) / 16 - 0.5;
    into[to + 3] = 255 * MOST * (1 - Math.exp((-DENSITY * top) / 255)) + grain;
  }
  return into;
}
