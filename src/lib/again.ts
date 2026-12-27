// Where drawings of lights on the plan go when they are drawn once more. Only the picture: a light is one light however often it is drawn.
export type Point = { x: number; y: number };

/** How often one light can be drawn, counting the light itself. `MAX_COPIES` in show.rs is one less. */
export const MOST_PLACES = 100;

const round = (v: number) => Math.round(v * 10000) / 10000;
const span = (of: number[]) => [Math.min(...of), Math.max(...of)];

/** How far `set` moves for the same arrangement once more: beside itself, on the plan, and where nothing is drawn yet if there is such a
 *  place. A row goes below itself, or above; one alone, or a column, goes to its right. `room`: what one drawing takes. */
export function beside(set: Point[], all: Point[], room: Point = { x: 0.04, y: 0.06 }): Point {
  const [left, right] = span(set.map((p) => p.x)), [top, bottom] = span(set.map((p) => p.y));
  /** The arrangement's own spacing goes on; without one, a usual step. */
  const step = (values: number[], usual: number, least: number) => {
    const sorted = [...values].sort((a, b) => a - b);
    const gaps = sorted.slice(1).map((v, i) => v - sorted[i]).filter((gap) => gap > 0.02);
    return Math.max(least, gaps.length ? Math.min(...gaps) : usual);
  };
  const across = right - left + step(set.map((p) => p.x), 0.08, room.x), down = bottom - top + step(set.map((p) => p.y), 0.1, room.y);
  // The plan is wider than it is high.
  const wide = set.length > 1 && (right - left) * 1.6 >= bottom - top;
  const [below, above, after, before] = [{ x: 0, y: down }, { x: 0, y: -down }, { x: across, y: 0 }, { x: -across, y: 0 }];
  const ways = [1, 2, 3].flatMap((times) => (wide ? [below, above, after, before] : [after, below, before, above]).map((by) => ({ x: round(by.x * times), y: round(by.y * times) })));
  const fits = ways.filter((by) => (!by.x || (left + by.x >= 0.02 && right + by.x <= 0.98)) && (!by.y || (top + by.y >= 0.02 && bottom + by.y <= 0.98)));
  const free = (by: Point) => !set.some((p) => all.some((q) => Math.abs(p.x + by.x - q.x) < room.x * 0.7 && Math.abs(p.y + by.y - q.y) < room.y * 0.7));
  // No room for it anywhere: a little to the side, so that it shows.
  const nudge = (low: number, high: number) => (high <= 0.97 ? 0.03 : low >= 0.03 ? -0.03 : 0);
  return fits.find(free) ?? fits[0] ?? { x: nudge(left, right), y: nudge(top, bottom) };
}

export const moved = (p: Point, by: Point): Point => ({ x: round(Math.min(1, Math.max(0, p.x + by.x))), y: round(Math.min(1, Math.max(0, p.y + by.y))) });
