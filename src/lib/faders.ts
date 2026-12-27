// Faders on Live that are linked move together, as on a console: each keeps its share of the others.
export type Levels = Record<string, number>;

/** Where every linked fader goes when `moved` goes to `to` (0 to 1). `levels` is where they were when it was taken hold of,
 * `before` how they stood when they were last not all down, so that they come up again as they were. */
export function together(moved: string, to: number, levels: Levels, before: Levels): Levels {
  const from = levels[moved];
  const down = Object.values(levels).every((level) => level === 0);
  const level = (id: string) => {
    if (id === moved) return to;
    if (from > 0) return (levels[id] * to) / from;
    if (down) return before[moved] > 0 && id in before ? (before[id] * to) / before[moved] : to;
    // This one comes from all the way down: the others wait until it has reached them.
    return Math.max(levels[id], to);
  };
  return Object.fromEntries(Object.keys(levels).map((id) => [id, Math.min(1, level(id))]));
}
