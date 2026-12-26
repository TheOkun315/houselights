// What a scene looks like on stage, worked out from its values alone, for the colour strip on its button. The engine's
// own reckoning (color.rs) is what drives the lights; this is the same idea, made small for a picture.
import type { Look, Role, Scene, Show } from "./api";
import { channelsOf } from "./app.svelte";

const TINTS: Partial<Record<Role, [number, number, number]>> = {
  red: [255, 0, 0],
  green: [0, 255, 0],
  blue: [0, 0, 255],
  white: [255, 244, 229],
  warmWhite: [255, 197, 120],
  coldWhite: [215, 232, 255],
  amber: [255, 126, 0],
  lime: [180, 255, 60],
  uv: [100, 0, 255],
};
const FILTERS: Partial<Record<Role, number>> = { cyan: 0, magenta: 1, yellow: 2 };
const LAMP: [number, number, number] = [255, 214, 160];

/** The presets in order, then the scene's own values on top: later ones win. The same as the engine's `stack`. */
export function lookOf(show: Show, scene: Scene): Look {
  const look: Look = {};
  const parts = scene.presets.map((id) => show.presets.find((p) => p.id === id)?.look).filter((l): l is Look => !!l);
  for (const part of [...parts, scene.look])
    for (const [fixture, values] of Object.entries(part)) look[fixture] = { ...look[fixture], ...values };
  return look;
}

/** The colour and brightness (0 to 1) one light gets from these values, or null when they leave it dark or say nothing. */
export function lightOf(profileId: string, values: Record<string, number>) {
  const channels = channelsOf(profileId);
  let dimmer: number | null = null;
  const sum = [0, 0, 0];
  const filter = [255, 255, 255];
  let emitters = false, filters = false;
  for (const c of channels) {
    const v = values[c.name];
    if (v === undefined || c.fineOf) continue;
    if (c.role === "dimmer") dimmer = Math.max(dimmer ?? 0, v / 255);
    else if (c.role === "switch") dimmer = Math.max(dimmer ?? 0, v > 127 ? 1 : 0);
    else if (c.role in FILTERS) (filters = true), (filter[FILTERS[c.role]!] -= v);
    else if (TINTS[c.role]) {
      emitters = true;
      TINTS[c.role]!.forEach((t, i) => (sum[i] += (t * v) / 255));
    }
  }
  const hasColour = channels.some((c) => TINTS[c.role] || c.role in FILTERS);
  let rgb: number[], level: number;
  if (emitters) {
    const peak = Math.max(...sum);
    if (peak < 0.5) return null;
    rgb = sum.map((v) => (v * 255) / peak);
    level = (peak / 255) * (dimmer ?? 1);
  } else if (filters) {
    (rgb = filter), (level = dimmer ?? 1);
  } else if (dimmer !== null) {
    // A plain lamp, or a colour light whose colour this scene leaves alone.
    (rgb = hasColour ? [235, 235, 235] : LAMP), (level = dimmer);
  } else return null;
  if (level < 0.04) return null;
  const hex = "#" + rgb.map((v) => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, "0")).join("");
  return { color: hex, level: Math.min(1, level) };
}

/** The lights out of order that this scene would light: it looks different from what it was made to be. */
export function brokenIn(show: Show, scene: Scene): string[] {
  if (!show.fixtures.some((f) => f.outOfOrder)) return [];
  const look = lookOf(show, scene);
  return show.fixtures.filter((f) => f.outOfOrder && look[f.id] && lightOf(f.profile, look[f.id])).map((f) => f.name);
}

/** The colours a scene puts on stage, most used first, each with its share of the light (the shares add up to 1). */
export function colorsOf(show: Show, scene: Scene, most = 6) {
  const byColor = new Map<string, { color: string; weight: number }>();
  for (const [fixtureId, values] of Object.entries(lookOf(show, scene))) {
    const fixture = show.fixtures.find((f) => f.id === fixtureId);
    const light = fixture && lightOf(fixture.profile, values);
    if (!light) continue;
    // Near colours count as one, so twenty slightly different blues make one blue.
    const key = light.color.slice(1).match(/../g)!.map((h) => (parseInt(h, 16) >> 5).toString(8)).join("");
    const entry = byColor.get(key) ?? { color: light.color, weight: 0 };
    entry.weight += light.level;
    byColor.set(key, entry);
  }
  const all = [...byColor.values()].sort((a, b) => b.weight - a.weight).slice(0, most);
  const total = all.reduce((t, c) => t + c.weight, 0);
  return all.map((c) => ({ color: c.color, share: c.weight / total }));
}
