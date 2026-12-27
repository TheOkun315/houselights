// Cues that leave a group in the dark that somebody counts on, such as Speaker. Only looks at the show; nothing here changes the lights.
import type { Effect, Live, Show } from "./api";

/** Below this nobody would say that the speaker is lit: a tenth of full. */
const LIT = 0.1;
/** These make a light brighter and darker, so one moment of it says nothing. */
const MOVING = ["chase", "pulse", "flicker", "strobe"];

const reaches = (show: Show, effect: Effect, lights: string[]) => {
  const target = effect.target;
  if (target === "all") return true;
  if (target === "house") return show.fixtures.some((f) => f.house && lights.includes(f.id));
  if ("fixture" in target) return lights.includes(target.fixture);
  return !!show.groups.find((g) => g.id === target.group)?.fixtures.some((id) => lights.includes(id));
};

/** For each cue the names of the groups that should always be lit and are not. One light of a group that is on is enough.
 * `looks`: each cue's look, as `walkCues` gives them. */
export function darkCues(show: Show, looks: Live["fixtures"][]): string[][] {
  const kept = show.groups.filter((g) => g.keepLit).map((g) => ({ name: g.name, lights: g.fixtures.filter((id) => show.fixtures.some((f) => f.id === id)) })).filter((g) => g.lights.length);
  return show.cues.map((cue, i) => {
    const look = looks[i];
    if (!look) return [];
    const ids = show.scenes.find((s) => s.id === cue.scene)?.effects ?? [];
    const moving = (show.effects ?? []).filter((e) => ids.includes(e.id) && MOVING.includes(e.kind));
    return kept
      .filter((g) => g.lights.every((id) => (look[id]?.brightness ?? 0) < LIT) && !moving.some((e) => reaches(show, e, g.lights)))
      .map((g) => g.name);
  });
}
