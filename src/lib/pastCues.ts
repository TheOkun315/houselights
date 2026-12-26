// Cues from a past service: every scene that was started that day, in order, and which of them were likely meant. No imports
// but types: scripts/playlist-cues-check.ts runs it as it is.
import type { Show } from "./api";
import type { Offer } from "./playlistCues";

/** A scene that was started: `at` in seconds since 1970, `name` the cue's or the scene's. */
export type Start = { at: number; scene: string; name: string };
export type Past = Offer & { at: number };

/** On stage for less than this before the next one: more likely a wrong press than part of the service. */
const BRIEF = 8;

/** Unticked: a wrong press put right at once, the same scene pressed again, and a scene this show does not have. */
export function pastRows(show: Show, starts: Start[]): Past[] {
  let before = "";
  return starts.map((start, i) => {
    const scene = show.scenes.find((s) => s.id === start.scene)?.id ?? "";
    const next = starts[i + 1];
    const brief = !!next && next.scene !== start.scene && next.at - start.at < BRIEF;
    const use = !!scene && !brief && scene !== before;
    if (use) before = scene;
    return { at: start.at, name: start.name, header: false, scene, from: "", use };
  });
}
