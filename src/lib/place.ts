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

/** A name as it is compared: small letters, no accents, a space for everything between words. The city list (scripts/towns.ts) is
 *  written with it, so what is typed is found however it is spelled. */
const LETTERS: Record<string, string> = { đ: "d", ł: "l", ø: "o", ß: "ss", æ: "ae", œ: "oe", ı: "i" };
export const plain = (text: string) =>
  text.normalize("NFD").replace(/\p{M}/gu, "").normalize("NFC").toLowerCase().replace(/[đłøßæœı]/g, (letter) => LETTERS[letter]).replace(/['’ʻʼ`]/g, "").replace(/[^\p{L}\p{N}]+/gu, " ").trim();
