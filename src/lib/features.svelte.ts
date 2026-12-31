// Parts of LightUsher that a Mac can do without. Off only hides them: nothing is deleted, and what runs goes on running. Kept for this Mac,
// not in the show, because what a volunteer wants to see has nothing to do with the lights.
import type { Status } from "./api";

const KEY = "houselights.features";
export type Feature = "building";

class Features {
  #kept = $state<Partial<Record<Feature, boolean>>>(JSON.parse(localStorage.getItem(KEY) ?? "{}"));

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
  /** Before there were switches everything showed: a Mac that has used something keeps it. */
  start(status: Status) {
    const building = status.building;
    if (!this.chosen("building") && (building?.lights.length || building?.away.length || (building && building.homeAssistant.status !== "notConfigured") || building?.hubs.some((h) => h.lights || h.wifi?.network))) this.set("building", true);
  }
}
export const features = new Features();
