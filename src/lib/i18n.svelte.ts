// The window's words, in the language chosen in LightUsher › Settings…. See src/lib/i18n/pack.ts for the rules.
//
// en.json is the source of truth and is built in. The app sends the other packs (the built-in ones and any in the
// Languages folder), already checked, and says which one this Mac uses; this window checks them again.
//
// Never put a pack's text into HTML: Svelte's {text} escapes it, and that is the only way it is shown.
import { listen } from "@tauri-apps/api/event";
import { invoke } from "@tauri-apps/api/core";
import englishFile from "./i18n/en.json";
import { check, fill, matcher, split, type Values } from "./i18n/pack";

export type { Values } from "./i18n/pack";

/** A pack as the app sends it. */
export type Pack = { id: string; code: string; name: string; folder: boolean; strings: Record<string, string> };

const english: Record<string, string> = englishFile.strings;

const state = $state<{ code: string; chain: Record<string, string>[]; chosen: string; packs: Pack[] }>({ code: "en", chain: [], chosen: "en", packs: [] });

/** The chosen pack's language code, such as "es". */
export const language = () => state.code;

/** Every language there is, and the chosen one's id, for Settings. */
export const packs = () => state.packs;
export const chosenPack = () => state.chosen;

/** For dates and numbers: the chosen language, or the Mac's own format in English (as before there were packs). */
export const locale = () => (state.code === "en" ? undefined : state.code);

function lookup(key: string): string | undefined {
  for (const strings of state.chain) if (key in strings) return strings[key];
  return english[key];
}

/** The text for `key` in the chosen language, English when the pack has none, with `{name}` placeholders filled. */
export function t(key: string, values?: Values): string {
  const text = lookup(key);
  if (text === undefined) {
    if (import.meta.env.DEV) console.warn(`No text for ${key}`);
    return key;
  }
  return fill(text, values);
}

/** A text that depends on a number, from `key.one`, `key.other` and the language's other plural forms. `{count}` is
 * filled with the number. */
export function tn(key: string, count: number, values?: Values): string {
  const all = { count, ...values };
  let form: string;
  try {
    form = new Intl.PluralRules(state.code).select(count);
  } catch {
    form = count === 1 ? "one" : "other";
  }
  for (const strings of state.chain) {
    const text = strings[`${key}.${form}`] ?? strings[`${key}.other`];
    if (text !== undefined) return fill(text, all);
  }
  return t(`${key}.${count === 1 ? "one" : "other"}`, all);
}

/** A text split at its placeholders, to put a link, a key or bold text in a sentence: `{#each pieces(...) as p}`, then
 * `{p.text}` or the element for `p.slot`. Plain values in `values` are filled in first. */
export function pieces(key: string, values?: Values) {
  return split(t(key, values));
}

/** The engine's messages in English, as patterns: errors and notices are written in English by the engine and
 * translated here, so the engine, its logs and its tests stay English. */
const messages = Object.entries(english)
  .filter(([key]) => key.startsWith("msg."))
  .map(([key, template]) => ({ key, ...matcher(template), literal: template.replace(/\{[A-Za-z][A-Za-z0-9_]*\}/g, "").length }));

/** A message from the engine, in the chosen language when it is one LightUsher knows. Otherwise as it came. */
export function message(text: string): string {
  if (!text || state.code === "en") return text;
  const key = `${state.code}\u0000${text}`;
  let said = saidBefore.get(key);
  if (said === undefined) {
    said = explain(text, 0)?.text ?? text;
    if (saidBefore.size > 500) saidBefore.clear();
    saidBefore.set(key, said);
  }
  return said;
}

/** Messages already translated, by language and English: the activity list asks again on every refresh. */
const saidBefore = new Map<string, string>();

/** The reading of a message that recognises the most of its words: a message can hold another in a placeholder
 * ("Could not open {path}: {reason}"), and a short template can match more than it should, so every template that
 * matches is tried and the one whose literal words, with those of the messages inside it, cover the most wins. */
function explain(text: string, depth: number): { text: string; score: number } | null {
  if (depth > 2) return null;
  let best: { text: string; score: number } | null = null;
  for (const { key, pattern, names, literal } of messages) {
    const found = pattern.exec(text);
    if (!found) continue;
    const values: Values = {};
    let score = literal;
    names.forEach((name, i) => {
      const inner = explain(found[i + 1], depth + 1);
      values[name] = inner?.text ?? found[i + 1];
      score += inner?.score ?? 0;
    });
    if (best && score <= best.score) continue;
    // A message whose words change with a number: the language's own plural form.
    const plural = /^(.+)\.(zero|one|two|few|many|other)$/.exec(key);
    const said = plural && Number.isFinite(Number(values.count)) ? tn(plural[1], Number(values.count), values) : t(key, values);
    best = { text: said, score };
  }
  return best;
}

function use(packs: Pack[], chosen: string) {
  saidBefore.clear();
  [state.packs, state.chosen] = [packs, chosen];
  const pack = packs.find((p) => p.id === chosen);
  if (!pack || pack.code === "en" && !pack.folder) {
    state.code = "en";
    state.chain = [];
  } else {
    const own = check(pack, english).pack?.strings ?? {};
    // A pack from the Languages folder falls back on the built-in pack for its language, then on English.
    const builtIn = pack.folder ? packs.find((p) => !p.folder && p.code === pack.code) : undefined;
    state.code = pack.code;
    state.chain = [own, ...(builtIn ? [check(builtIn, english).pack?.strings ?? {}] : [])];
  }
  document.documentElement.lang = state.code;
}

/** Takes the packs and the choice from the app, and follows LightUsher › Settings… from then on. Stays in English if
 * the app cannot say. */
export async function loadLanguages() {
  try {
    const answer = await invoke<{ chosen: string; packs: Pack[] }>("languages");
    use(answer.packs, answer.chosen);
    await listen<{ chosen: string; packs: Pack[] }>("language", (e) => use(e.payload.packs, e.payload.chosen));
  } catch (e) {
    console.warn("Languages could not be loaded", e);
  }
}
