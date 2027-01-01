// Parts of LightUsher that a Mac can do without. Off only hides them: nothing is deleted, and what runs goes on running. Kept for this Mac,
// not in the show, because what a volunteer wants to see has nothing to do with the lights.
//
// Never hidden, whatever is off: Blackout, Panic, Master, house lights, Safe look, Look before, what is running with its stop, what comes next by
// the clock with its Skip, and the buttons chosen for the service view. When a show uses something that is off, LightUsher says so (FeatureOffer),
// and a line stays where the tool would stand (HiddenHere).
import type { Show, Status } from "./api";

const KEY = "houselights.features";
/** What was left hidden, by the show's file: not asked about again. Two shows may have the same name. */
const LEFT = "houselights.features.left";
const UNSAVED = "";
export type Feature = "presets" | "macros" | "songs" | "times" | "building";
/** The ones a show can use; the building's lights are in no show. */
export const IN_SHOWS = ["presets", "macros", "songs", "times"] as const satisfies readonly Feature[];
export type InShow = (typeof IN_SHOWS)[number];

type Parts = { presets?: unknown[]; effects?: unknown[]; macros?: { song?: boolean }[]; clock?: Show["clock"] };

/** How many of these a show has. */
export function uses(show: Parts, which: InShow): number {
  if (which === "presets") return show.presets?.length ?? 0;
  if (which === "songs") return show.macros?.filter((m) => m.song).length ?? 0;
  if (which === "macros") return (show.effects?.length ?? 0) + (show.macros?.filter((m) => !m.song).length ?? 0);
  return show.clock?.times.length ?? 0;
}

class Features {
  #kept = $state<Partial<Record<Feature, boolean>>>(JSON.parse(localStorage.getItem(KEY) ?? "{}"));
  #left = $state<Record<string, Feature[]>>(JSON.parse(localStorage.getItem(LEFT) ?? "{}"));

  on(which: Feature): boolean {
    return this.#kept[which] ?? false;
  }
  /** Whether anybody has said yes or no to it yet. */
  chosen(which: Feature): boolean {
    return which in this.#kept;
  }
  set(which: Feature, on: boolean) {
    this.#kept = { ...this.#kept, [which]: on };
    localStorage.setItem(KEY, JSON.stringify(this.#kept));
  }
  /** What this show uses and this Mac hides. */
  hidden(show: Parts): InShow[] {
    return IN_SHOWS.filter((which) => !this.on(which) && uses(show, which) > 0);
  }
  /** The same, without what somebody has already left hidden in this show. */
  unsaid(show: Show, file: string | null): InShow[] {
    return this.hidden(show).filter((which) => !this.#left[file ?? UNSAVED]?.includes(which));
  }
  leave(show: Show, file: string | null) {
    this.#keep({ ...this.#left, [file ?? UNSAVED]: this.hidden(show) });
  }
  /** The show is in another file now: saved for the first time, or under another name. */
  moved(from: string | null, to: string | null) {
    const left = this.#left[from ?? UNSAVED];
    if (from !== to && left) this.#keep({ ...this.#left, [to ?? UNSAVED]: left });
  }
  /** Another show without a file begins. */
  begin() {
    if (this.#left[UNSAVED]) this.#keep({ ...this.#left, [UNSAVED]: [] });
  }
  #keep(left: Record<string, Feature[]>) {
    this.#left = left;
    localStorage.setItem(LEFT, JSON.stringify(left));
  }
  /** The first start with switches. Before there were any everything showed, so whoever has used LightUsher keeps all of it; a new Mac begins with
   *  lights, scenes and cues. */
  start(status: Status, show: Show) {
    const before = show.fixtures.length > 0 || localStorage.length > 0;
    for (const which of IN_SHOWS) if (!this.chosen(which)) this.set(which, before);
    const building = status.building;
    if (!this.chosen("building") && (building?.lights.length || building?.away.length || (building && building.homeAssistant.status !== "notConfigured") || building?.hubs.some((h) => h.lights || h.wifi?.network))) this.set("building", true);
  }
}
export const features = new Features();

/** After an import: turns on what came in and was left ticked. What was unticked is hidden on purpose, so the bar does not ask about it again. */
export function bring(what: Parts, off: InShow[], show: Show, file: string | null) {
  const hidden = features.hidden(what);
  hidden.filter((which) => !off.includes(which)).forEach((which) => features.set(which, true));
  if (hidden.some((which) => off.includes(which))) features.leave(show, file);
}
