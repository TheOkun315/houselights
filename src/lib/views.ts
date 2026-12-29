// The stage from above and from the front (Sam, 29 Dec 2026): two flat views of one stage. Left to right is the same in both. From above,
// down is towards the seats; from the front, up is height. The front view is made by putting height where depth is, so that everything
// that draws and arranges the plan works in both without knowing which it is. Tried by scripts/views-check.ts.
import type { Fixture, Show } from "./api";

export type View = "above" | "front";
type Place = { x: number; y: number; high?: number | null };
/** In the front view: where it is from above, carried along so that it can be put back. */
type Seen = Place & { depth?: number };

/** Where a light without a height is drawn: along the top, where most of them hang. */
export const UNSAID = 0.92;
const top = (p: Place) => 1 - (p.high ?? UNSAID);
const seen = <T extends Place>(p: T): T & Seen => ({ ...p, y: top(p), depth: p.y });

/** The show as it looks from there. */
export function seenFrom(show: Show, view: View): Show {
  if (view === "above") return show;
  return { ...show, stage: show.front ?? [], fixtures: show.fixtures.map((f) => ({ ...seen(f), ...(f.copies ? { copies: f.copies.map(seen) } : {}) })) };
}

/** On the way from one view to the other (Sam's idea, 29 Dec): each light between its two places, `k` from 0 (above) to 1 (front). What is
 * drawn is already that of `view`. Only for looking at. */
export function between(show: Show, view: View, k: number): Show {
  const seen = seenFrom(show, view);
  const slide = <T extends Place>(p: T): T => ({ ...p, y: p.y + (top(p) - p.y) * k });
  return { ...seen, fixtures: show.fixtures.map((f) => ({ ...slide(f), ...(f.copies ? { copies: f.copies.map(slide) } : {}) })) };
}

/** Puts what was changed in the front view (made with `seenFrom` from `show`) back into the show: heights, and its drawings. */
export function putBack(show: Show, changed: Show) {
  const before = new Map(show.fixtures.map((f) => [f.id, f]));
  const back = (p: Seen, own: number): Place => {
    const { depth, ...rest } = p;
    const y = depth ?? own;
    // One that was only looked at stays unsaid.
    const same = rest.high == null && depth !== undefined && Math.abs(p.y - (1 - UNSAID)) < 1e-6;
    return { ...rest, y, ...(same ? {} : { high: Math.round((1 - p.y) * 1000) / 1000 }) };
  };
  const { stage, fixtures, ...others } = changed;
  Object.assign(show, others, {
    stage: show.stage,
    front: stage,
    fixtures: fixtures.map((f): Fixture => {
      const own = before.get(f.id)?.y ?? (f as Seen).depth ?? f.y;
      const copies = f.copies?.map((c) => back(c as Seen, own));
      return { ...(back(f as Seen, own) as Fixture), ...(copies ? { copies } : {}) };
    }),
  });
}
