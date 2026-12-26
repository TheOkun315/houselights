// Cues from ProPresenter's playlist: the order of service is already there, so nobody types it again. A scene is guessed
// for each row, and a person looks it over before anything changes. No imports but types: scripts/playlist-cues-check.ts
// runs it as it is.
import type { Cue, ProPresenterRule, Show } from "./api";

/** One row of the playlist, in its order. */
export type PlaylistRow = { name: string; header: boolean };
/** A row as the window offers it: ticked or not, with the scene for it ("" for none yet). */
export type Offer = PlaylistRow & { use: boolean; scene: string; from: "cue" | "rule" | "name" | "" };

/** Letters and digits only, small, without accents: "Alabanza (2ª)" and "alabanza 2ª" are the same. */
const plain = (text: string) => text.normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim();

/** The scene whose name says the same as this row: exactly, else one whose words are all in it, the longest first, else
 * the only one that has all of its words. */
function byName(show: Show, name: string): string {
  const row = plain(name);
  if (!row) return "";
  const words = new Set(row.split(" "));
  const scenes = show.scenes.map((s) => ({ id: s.id, name: plain(s.name) })).filter((s) => s.name);
  const same = scenes.find((s) => s.name === row);
  if (same) return same.id;
  const inside = scenes.filter((s) => s.name.split(" ").every((w) => words.has(w))).sort((a, b) => b.name.length - a.name.length);
  if (inside[0]) return inside[0].id;
  const around = scenes.filter((s) => { const has = new Set(s.name.split(" ")); return [...words].every((w) => has.has(w)); });
  return around.length === 1 ? around[0]!.id : "";
}

function byRule(show: Show, row: PlaylistRow): string {
  const name = row.name.trim().toLowerCase();
  const fits = (rule: ProPresenterRule) => {
    const text = rule.text.trim().toLowerCase();
    return rule.kind === (row.header ? "header" : "item") && !!text
      && (rule.how === "is" ? name === text : rule.how === "starts" ? name.startsWith(text) : name.includes(text));
  };
  for (const { action } of show.proPresenter.rules.filter(fits)) {
    if (action.do === "fireScene") return action.scene;
    if (action.do === "goToCue") return show.cues.find((c) => c.id === action.cue)?.scene ?? "";
  }
  return "";
}

/** Every row with the scene it most likely wants. Ticked when a scene was found. */
export function offers(show: Show, rows: PlaylistRow[]): Offer[] {
  const known = (id: string) => (show.scenes.some((s) => s.id === id) ? id : "");
  return rows.filter((row) => row.name.trim()).map((row) => {
    const cue = known(show.cues.find((c) => plain(c.name) === plain(row.name))?.scene ?? "");
    const rule = cue ? "" : known(byRule(show, row));
    const name = cue || rule ? "" : byName(show, row.name);
    return { name: row.name.trim(), header: row.header, scene: cue || rule || name, from: cue ? "cue" : rule ? "rule" : name ? "name" : "", use: !!(cue || rule || name) };
  });
}

/** The cues for the ticked rows, and the ProPresenter rules with them. A cue of the same name is used again with its note,
 * fade, waiting time and id (a rule, a MIDI note or a macro may go to it), each only once. `newId` makes the others'.
 * With `follow`, ProPresenter reaching a row starts its cue: one rule for each name, in place of one for that same name.
 * Rules to cues that are gone go by themselves when the show is saved. */
export function fromPlaylist(show: Show, chosen: Offer[], how: { replace: boolean; follow: boolean }, newId: (name: string) => string): { cues: Cue[]; rules: ProPresenterRule[] } {
  const left = how.replace ? [...show.cues] : [];
  const rules = [...show.proPresenter.rules];
  const ruled = new Set<string>();
  const made = chosen.filter((o) => o.use && o.scene).map((o): Cue => {
    const named = (c: Cue) => plain(c.name) === plain(o.name);
    // Two cues of one name: the one with this scene first.
    const exact = left.findIndex((c) => named(c) && c.scene === o.scene);
    const at = exact >= 0 ? exact : left.findIndex(named);
    const cue = at >= 0 ? { ...left.splice(at, 1)[0]!, name: o.name, scene: o.scene } : { id: newId(o.name), name: o.name, scene: o.scene, fade: null, follow: null };
    const kind = o.header ? "header" : "item";
    const same = (text: string) => text.trim().toLowerCase() === o.name.toLowerCase();
    if (how.follow && !ruled.has(kind + o.name.toLowerCase())) {
      ruled.add(kind + o.name.toLowerCase());
      const rule: ProPresenterRule = { kind, how: "is", text: o.name, action: { do: "goToCue", cue: cue.id } };
      const there = rules.findIndex((r) => r.kind === kind && r.how === "is" && same(r.text));
      if (there >= 0) rules[there] = rule;
      else rules.push(rule);
    }
    return cue;
  });
  return { cues: how.replace ? made : [...show.cues, ...made], rules };
}
