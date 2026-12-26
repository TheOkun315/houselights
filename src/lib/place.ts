/** Degrees north and east, from what a map gives to copy: "33.448, -112.074" or "33.448° N, 112.074° W". Null for anything else,
 *  also for minutes and seconds, rather than a place that is nearly right. */
export function readPlace(text: string): [number, number] | null {
  const found = /^\s*([+-]?\d+(?:\.\d+)?)\s*°?\s*([NS]?)\s*[,;\s]\s*([+-]?\d+(?:\.\d+)?)\s*°?\s*([EW]?)\s*$/i.exec(text);
  if (!found) return null;
  const [, north, ns, east, ew] = found;
  // A letter says which side, so a sign beside it is one too many.
  if ((ns && /^[+-]/.test(north)) || (ew && /^[+-]/.test(east)) || !ns !== !ew) return null;
  const at: [number, number] = [/s/i.test(ns) ? -north : +north, /w/i.test(ew) ? -east : +east];
  return Math.abs(at[0]) <= 90 && Math.abs(at[1]) <= 180 ? at : null;
}
