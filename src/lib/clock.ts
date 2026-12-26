// Set times, in words.
import { app } from "./app.svelte";
import type { Action } from "./api";
import { locale, t } from "./i18n.svelte";

/** What an action starts, by its name where it has one: "WALK IN". */
export function named(action: Action): string {
  const by = (list: { id: string; name: string }[], id: string) => list.find((x) => x.id === id)?.name;
  const name =
    "scene" in action ? by(app.show.scenes, action.scene) : "cue" in action ? by(app.show.cues, action.cue) : "macro" in action ? by(app.show.macros, action.macro) : undefined;
  if (!name) return t(`action.${action.do}`);
  return action.do === "releaseScene" || action.do === "toggleScene" ? `${t(`action.${action.do}`)}: ${name}` : name;
}

/** "Fri 9:30 AM", in the window's language. */
export const moment = (at: number) => new Date(at * 1000).toLocaleString(locale(), { weekday: "short", hour: "numeric", minute: "2-digit" });

/** The days of the week, 1 (Monday) to 7, in the order this language's calendars have them. */
export function weekdays(): { day: number; short: string; long: string }[] {
  let first = 1;
  try {
    const here = new Intl.Locale(locale() ?? navigator.language) as Intl.Locale & { getWeekInfo?: () => { firstDay: number }; weekInfo?: { firstDay: number } };
    first = (here.getWeekInfo?.() ?? here.weekInfo)?.firstDay ?? 1;
  } catch { /* Monday first will do. */ }
  return Array.from({ length: 7 }, (_, i) => {
    const day = ((first - 1 + i) % 7) + 1;
    const date = new Date(2024, 0, day); // 1 January 2024 was a Monday
    return { day, short: date.toLocaleDateString(locale(), { weekday: "short" }), long: date.toLocaleDateString(locale(), { weekday: "long" }) };
  });
}
