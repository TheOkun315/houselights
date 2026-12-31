// The stage from above and from the front (Sam, 29 Dec 2026): two flat views of one stage. Left to right is the same in both. From above,
// down is towards the seats; from the front, up is height. The front view is made by putting height where depth is, so that everything
// that draws and arranges the plan works in both without knowing which it is. Tried by scripts/views-check.ts.
import type { Fixture, Show, StageObject } from "./api";

export type View = "above" | "front";
type Place = { x: number; y: number; high?: number | null };
/** In the front view: where it is from above, carried along so that it can be put back. */
type Seen = Place & { depth?: number };

/** How long the way from one view to the other takes; none for whoever asked the Mac for less motion. */
export const wayTime = () => (matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 550);
/** A drawing that only this view has comes up in that time. A transition, not a style: that would start again when the order changes. */
export const appearing = () => ({ duration: wayTime() });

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
  // A drawing that both views have changes its shape on the way; one that only this view has is simply there.
  const [above, front] = [show.stage, show.front ?? []].map((list) => new Map(list.map((o) => [o.id, o])));
  const stage = seen.stage.map((o) => {
    const [a, b] = [above.get(o.id), front.get(o.id)];
    if (!a || !b) return o;
    const mix = (key: "x" | "y" | "width" | "height") => a[key] + (b[key] - a[key]) * k;
    return { ...o, x: mix("x"), y: mix("y"), width: mix("width"), height: mix("height") };
  });
  return { ...seen, stage, fixtures: show.fixtures.map((f) => ({ ...slide(f), ...(f.copies ? { copies: f.copies.map(slide) } : {}) })) };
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

/** A drawing is one thing with a shape in each view: the two have the same id. Its name, its place from left to right and its width are the
 * same in both; how high it is belongs to one view and how deep to the other. This makes the shape for `to` out of the one for the other
 * view, for the person to put right. */
export function counterpart(o: StageObject, to: View): StageObject {
  // A line lying across (a truss) stays one; what stands (a cross, a person) has little depth.
  const line = o.height < 0.02;
  if (to === "above") return { ...o, y: line ? o.y : o.width > 0.5 ? 0.42 : 0.5, height: line ? o.height : o.width > 0.5 ? 0.3 : Math.min(o.height, 0.08) };
  return { ...o, y: line ? o.y : o.width > 0.5 ? 0.66 : 0.54, height: line ? o.height : o.width > 0.5 ? 0.04 : 0.12 };
}

/** After a change to `show` made in `view`: a drawing that is new gets its other shape as well, and what both views share is the same again.
 * One taken away here stays in the other view. */
export function share(before: Show, show: Show, view: View) {
  const lists = (s: Show) => (view === "above" ? [s.stage, s.front ?? []] : [s.front ?? [], s.stage]);
  const was = new Map(lists(before)[0].map((o) => [o.id, o]));
  const [here, there] = lists(show);
  const others = there.map((o) => {
    const mine = here.find((x) => x.id === o.id);
    return mine ? { ...o, label: mine.label, x: mine.x, width: mine.width } : o;
  });
  const known = new Set(there.map((o) => o.id));
  for (const o of here) if (!was.has(o.id) && !known.has(o.id)) lay(others, counterpart(o, view === "above" ? "front" : "above"));
  if (view === "above") { if (others.length) show.front = others; } else show.stage = others;
}

/** Those that only the other view has, in the shape for this one. */
export function onlyThere(show: Show, view: View): StageObject[] {
  const [here, there] = view === "above" ? [show.stage, show.front ?? []] : [show.front ?? [], show.stage];
  return there.filter((o) => !here.some((x) => x.id === o.id)).map((o) => counterpart(o, view));
}

const area = (o: StageObject) => o.width * o.height;
const overlap = (a: StageObject, b: StageObject) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;

/** Puts a new drawing into a view's list, whose order is the order of drawing: on top, but under what is smaller and lies on it. */
export function lay(list: StageObject[], o: StageObject) {
  const at = list.findIndex((x) => overlap(x, o) && area(x) < area(o));
  list.splice(at < 0 ? list.length : at, 0, o);
}

/** Several at once: the biggest first, so that the smaller ones end up on it. */
export const layAll = (list: StageObject[], all: StageObject[]) => [...all].sort((a, b) => area(b) - area(a)).forEach((o) => lay(list, o));

/** The list with a drawing one step further up or down: past the next one that it overlaps, as steps past the others show nothing. The
 * same list when there is none. */
export function restack(list: StageObject[], id: string, up: boolean): StageObject[] {
  const from = list.findIndex((o) => o.id === id), o = list[from];
  if (!o) return list;
  const to = up ? list.findIndex((x, i) => i > from && overlap(x, o)) : list.findLastIndex((x, i) => i < from && overlap(x, o));
  if (to < 0) return list;
  const rest = list.filter((x) => x !== o);
  // Upwards the ones above have moved down by one, so `to` is just past it already.
  rest.splice(to, 0, o);
  return rest;
}
