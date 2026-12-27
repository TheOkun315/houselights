// Cues that leave a group in the dark that somebody counts on, such as Speaker. Only looks at the show; nothing here changes the lights.
import type { Live, Show } from "./api";

/** Below this nobody would say that the speaker is lit: a tenth of full. */
const LIT = 0.1;

/** For each cue the names of the groups that should always be lit and are not. One light of a group that is on is enough.
 * `looks`: each cue's look without its effects, as `walkCues(true)` gives them: a pulse at its lowest is no darkness. */
export function darkCues(show: Show, looks: Live["fixtures"][]): string[][] {
  const kept = show.groups.filter((g) => g.keepLit).map((g) => ({ name: g.name, lights: g.fixtures.filter((id) => show.fixtures.some((f) => f.id === id)) })).filter((g) => g.lights.length);
  return show.cues.map((_, i) => (looks[i] ? kept.filter((g) => g.lights.every((id) => (looks[i][id]?.brightness ?? 0) < LIT)).map((g) => g.name) : []));
}
