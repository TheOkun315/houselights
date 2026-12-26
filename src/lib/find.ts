// Live: a scene, cue or macro by a part of its name, for shows with more buttons than fit on the screen.
import type { Action, Show } from "./api";

export type Found = { key: string; kind: "scene" | "cue" | "macro"; name: string; /** A cue's number and its scene. */ more: string; scene?: string; action: Action };

const MOST = 8;
const plain = (text: string) => text.normalize("NFKD").replace(/\p{M}/gu, "").toLowerCase().replace(/[^\p{L}\p{N}]+/gu, " ").trim();

/** The best first: what begins with the words, then what has a word that does, then the rest, each as they are on Live. A number is a
 *  cue's place in the list. */
export function find(show: Pick<Show, "scenes" | "cues" | "macros">, text: string): Found[] {
  const typed = plain(text), words = typed.split(" ").filter(Boolean);
  if (!words.length) return [];
  const all: Found[] = [
    ...show.scenes.map((s): Found => ({ key: `scene ${s.id}`, kind: "scene", name: s.name, more: "", scene: s.id, action: { do: "fireScene", scene: s.id, fade: null } })),
    ...show.cues.map((c, i): Found => {
      const scene = show.scenes.find((s) => s.id === c.scene)?.name ?? "";
      return { key: `cue ${c.id}`, kind: "cue", name: c.name || scene, more: `${i + 1}${scene && scene !== c.name ? ` · ${scene}` : ""}`, scene: c.scene, action: { do: "goToCue", cue: c.id } };
    }),
    ...show.macros.map((m): Found => ({ key: `macro ${m.id}`, kind: "macro", name: m.name, more: "", action: { do: "runMacro", macro: m.id } })),
  ];
  const rank = (f: Found) => {
    if (f.kind === "cue" && f.more.split(" ")[0] === typed) return 0;
    const name = plain(f.name);
    if (name.startsWith(typed)) return 1;
    if (words.every((w) => ` ${name}`.includes(` ${w}`))) return 2;
    return words.every((w) => name.includes(w)) ? 3 : 4;
  };
  return all.map((f) => ({ f, rank: rank(f) })).filter((x) => x.rank < 4).sort((a, b) => a.rank - b.rank).slice(0, MOST).map((x) => x.f);
}
