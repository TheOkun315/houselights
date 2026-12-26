import type { Version } from "./api";
import { t, tn } from "./i18n.svelte";

/** What is different between two versions of a show, scenes by name since that is what people know them by. */
export function difference(changed: Version["changed"]): string {
  const names = changed.scenes.slice(0, 4).join(", ") + (changed.scenes.length > 4 ? ` +${changed.scenes.length - 4}` : "");
  return [
    changed.scenes.length && tn("versions.scenes", changed.scenes.length, { names }),
    ...(["lights", "presets", "effects", "cues", "macros"] as const).map((kind) => changed[kind] && tn(`versions.${kind}`, changed[kind])),
    changed.other && t("versions.other"),
  ].filter(Boolean).join(" · ");
}
