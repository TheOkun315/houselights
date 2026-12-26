// Language packs: what one looks like and the rules a pack's text must keep. Plain TypeScript with no imports, so that
// scripts/i18n-check.ts can run it under Node as well. The same rules are in src-tauri/src/i18n.rs, which loads the
// packs for the menus and hands them to this window.

/** A language pack file, such as en.json. */
export type PackFile = {
  /** BCP 47 language code, such as "es" or "pt-BR". */
  code: string;
  /** The language's name in that language, such as "Español". Shown in HouseLights › Language. */
  name: string;
  strings: Record<string, string>;
};

/** Plural forms a key can have, as `key.one`, `key.other` and so on. English has `one` and `other`: a key is plural
 * when English has both. */
export const PLURAL_FORMS = ["zero", "one", "two", "few", "many", "other"] as const;

export const MAX_NAME = 40;
/** A translation may be this many times as long as the English, plus `LENGTH_SLACK` characters. */
export const LENGTH_FACTOR = 3;
export const LENGTH_SLACK = 30;

const PLACEHOLDER = /\{([A-Za-z][A-Za-z0-9_]*)\}/g;
const CODE = /^[a-z]{2,3}(-[A-Za-z0-9]{2,8})*$/;
// Control characters other than a line break, which would garble a menu or a button.
// eslint-disable-next-line no-control-regex
const CONTROL = /[\u0000-\u0009\u000b-\u001f\u007f]/;
/** Characters that show nothing (as in i18n.rs). */
const INVISIBLE = /[\s\u00AD\u061C\u180E\u200B-\u200F\u202A-\u202E\u2060-\u206F\uFEFF]/g;
/** Direction overrides and isolates, which can reorder what is shown. */
const REORDERS = /[\u202A-\u202E\u2066-\u2069]/;
/** The choices of one question, which must not read the same (as DISTINCT in i18n.rs). */
export const DISTINCT = [
  ["dialog.save", "dialog.dontSave", "dialog.cancel"],
  ["dialog.leaveUnsaved", "dialog.cancel"],
  ["quit.keepRunning", "quit.blackOutAndQuit", "quit.quitLightsStayOn"],
  ["quit.quit", "dialog.cancel"],
];

/** The names of a text's placeholders, sorted, each once. */
export function placeholders(text: string): string[] {
  return [...new Set([...text.matchAll(PLACEHOLDER)].map((m) => m[1]))].sort();
}

/** A brace that is not part of a `{name}` placeholder. */
export function strayBrace(text: string): boolean {
  return /[{}]/.test(text.replace(PLACEHOLDER, ""));
}

/** The English key a pack's key is checked against: a plural form other than English's falls back to `.other`. */
export function englishKeyFor(key: string, english: Record<string, string>): string | undefined {
  if (key in english) return key;
  const dot = key.lastIndexOf(".");
  const form = key.slice(dot + 1);
  if (dot > 0 && (PLURAL_FORMS as readonly string[]).includes(form)) {
    const base = key.slice(0, dot);
    if (`${base}.one` in english && `${base}.other` in english) return `${base}.other`;
  }
  return undefined;
}

/** Why one entry of a pack cannot be used, or null when it can. */
export function problemWith(key: string, text: unknown, english: Record<string, string>): string | null {
  const source = englishKeyFor(key, english);
  if (source === undefined) return "not a key English has";
  if (typeof text !== "string") return "not text";
  if (text.trim() === "") return "empty";
  if (CONTROL.test(text)) return "has a control character";
  if (text.replace(INVISIBLE, "") === "") return "has nothing visible";
  if (REORDERS.test(text)) return "has a direction override";
  if (strayBrace(text)) return "has a { or } that is not a {placeholder}";
  const want = placeholders(english[source]);
  const have = placeholders(text);
  if (want.join(",") !== have.join(",")) return `placeholders ${have.map((p) => `{${p}}`).join(" ") || "none"}, English has ${want.map((p) => `{${p}}`).join(" ") || "none"}`;
  if (text.length > english[source].length * LENGTH_FACTOR + LENGTH_SLACK) return "much longer than the English";
  return null;
}

export type Checked = {
  /** Null when the pack as a whole cannot be used. */
  pack: PackFile | null;
  /** Each entry left out, and why. */
  skipped: { key: string; why: string }[];
  /** Why the whole pack was refused. */
  refused?: string;
};

/** Checks a pack against English, keeping only the entries that pass. */
export function check(raw: unknown, english: Record<string, string>): Checked {
  const refuse = (why: string): Checked => ({ pack: null, skipped: [], refused: why });
  if (!raw || typeof raw !== "object") return refuse("not a JSON object");
  const { code, name, strings } = raw as Record<string, unknown>;
  if (typeof code !== "string" || !CODE.test(code)) return refuse('"code" must be a language code such as "es" or "pt-BR"');
  if (typeof name !== "string" || !name.trim() || name.length > MAX_NAME || CONTROL.test(name)) return refuse(`"name" must be the language's own name, at most ${MAX_NAME} characters`);
  if (!strings || typeof strings !== "object" || Array.isArray(strings)) return refuse('"strings" must be an object of key: text');
  const kept: Record<string, string> = {};
  const skipped: Checked["skipped"] = [];
  for (const [key, text] of Object.entries(strings as Record<string, unknown>)) {
    const why = problemWith(key, text, english);
    if (why) skipped.push({ key, why });
    else kept[key] = text as string;
  }
  for (const group of DISTINCT) {
    const words = group.map((k) => (kept[k] ?? english[k] ?? "").trim().toLowerCase());
    if (new Set(words).size < words.length)
      for (const k of group) if (k in kept) { delete kept[k]; skipped.push({ key: k, why: "the same words as another choice in the same question" }); }
  }
  return { pack: { code, name: name.trim(), strings: kept }, skipped };
}

export type Values = Record<string, string | number>;

/** Puts values in a text's placeholders. A placeholder with no value is left as it is. */
export function fill(text: string, values: Values = {}): string {
  return text.replace(PLACEHOLDER, (whole, name: string) => (name in values ? String(values[name]) : whole));
}

/** A text split at its placeholders, for a sentence with a link or a key in it: `{ text }` parts and `{ slot }` parts. */
export function split(text: string): ({ text: string; slot?: undefined } | { slot: string; text?: undefined })[] {
  const parts: ({ text: string; slot?: undefined } | { slot: string; text?: undefined })[] = [];
  let at = 0;
  for (const m of text.matchAll(PLACEHOLDER)) {
    if (m.index > at) parts.push({ text: text.slice(at, m.index) });
    parts.push({ slot: m[1] });
    at = m.index + m[0].length;
  }
  if (at < text.length) parts.push({ text: text.slice(at) });
  return parts;
}

/** A pattern that matches what an English message template becomes once its placeholders are filled. */
export function matcher(template: string): { pattern: RegExp; names: string[] } {
  const names: string[] = [];
  let source = "";
  let at = 0;
  for (const m of template.matchAll(PLACEHOLDER)) {
    source += escape(template.slice(at, m.index));
    source += "([\\s\\S]+?)";
    names.push(m[1]);
    at = m.index + m[0].length;
  }
  source += escape(template.slice(at));
  return { pattern: new RegExp(`^${source}$`), names };
}

const escape = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
