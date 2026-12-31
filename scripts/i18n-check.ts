// Checks the language packs in src/lib/i18n, run by `npm run check` (Node runs this TypeScript as it is).
//
// Fails when the code uses a key that en.json lacks, when English breaks a rule (a stray brace, half a plural), when
// the phone page's own English differs from en.json or it chooses another language than the Mac would, or when a
// built-in pack has an entry the app would leave out.
// Reports how complete each pack is, and keys English has that nothing seems to use.
//
//   node scripts/i18n-check.ts            check, and report each pack
//   node scripts/i18n-check.ts --missing es   also list the keys the Spanish pack has not translated
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { check, englishKeyFor, placeholders, strayBrace, PLURAL_FORMS, type PackFile } from "../src/lib/i18n/pack.ts";

const root = join(import.meta.dirname, "..");
const packs = join(root, "src/lib/i18n");
const english: PackFile = JSON.parse(readFileSync(join(packs, "en.json"), "utf8"));
const keys = english.strings;
const errors: string[] = [];
const notes: string[] = [];

function files(folder: string, test: (name: string) => boolean): string[] {
  return readdirSync(folder).flatMap((name) => {
    const path = join(folder, name);
    return statSync(path).isDirectory() ? files(path, test) : test(name) ? [path] : [];
  });
}

// English itself.
for (const [key, text] of Object.entries(keys)) {
  if (!/^[a-z][A-Za-z0-9]*(\.[A-Za-z0-9]+)+$/.test(key)) errors.push(`en.json: "${key}" is not a key like area.name`);
  if (typeof text !== "string" || !text.trim()) errors.push(`en.json: ${key} is empty`);
  else if (strayBrace(text)) errors.push(`en.json: ${key} has a { or } that is not a {placeholder}`);
  // English's plurals are .one and .other, always both (an .other alone is a word, such as roles.other).
  const plural = /^(.+)\.(zero|one|two|few|many)$/.exec(key);
  if (plural && plural[2] !== "one") errors.push(`en.json: ${key}: English has only .one and .other`);
  if (plural && !(`${plural[1]}.other` in keys)) errors.push(`en.json: ${key} has no ${plural[1]}.other`);
}

// Keys used in the code. Static keys must exist; a key built in code (`roles.${role}`) must match at least one.
const used = new Set<string>();
const built: RegExp[] = [];
function use(key: string, where: string, plural: boolean) {
  if (key.includes("${")) {
    const pattern = new RegExp(`^${key.split(/\$\{[^}]*\}/).map((s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("[A-Za-z0-9]+")}${plural ? "\\.[a-z]+" : ""}$`);
    built.push(pattern);
    if (!Object.keys(keys).some((k) => pattern.test(k))) errors.push(`${where}: no key in en.json matches ${key}`);
    return;
  }
  if (plural) {
    for (const form of ["one", "other"]) if (!(`${key}.${form}` in keys)) errors.push(`${where}: en.json lacks ${key}.${form}`);
    for (const form of PLURAL_FORMS) used.add(`${key}.${form}`);
  } else {
    if (!(key in keys)) errors.push(`${where}: en.json lacks ${key}`);
    used.add(key);
  }
}
const window = [...files(join(root, "src"), (n) => /\.(svelte|ts)$/.test(n))].filter((f) => !f.includes("/i18n/"));
for (const file of window) {
  const text = readFileSync(file, "utf8");
  // A text with a {placeholder} that is given nothing shows it as it is ("Open {section}", 0.93.0 to 0.96.0).
  for (const [, key] of text.matchAll(/\bt\("([^"]+)"\)/g))
    if (/\{\w+\}/.test(String(keys[key] ?? ""))) errors.push(`${relative(root, file)}: ${key} has a {placeholder}, and is given nothing for it`);
  // A key chosen in code (`tn(any ? "a.x" : "a.y", n)`) is not checked, but it counts as used.
  for (const m of text.matchAll(/"([a-z][A-Za-z0-9]*(?:\.[A-Za-z0-9]+)+)"/g)) {
    if (m[1] in keys) used.add(m[1]);
    if (`${m[1]}.one` in keys) for (const form of PLURAL_FORMS) used.add(`${m[1]}.${form}`);
  }
  for (const m of text.matchAll(/\b(t|tn|pieces)\(\s*(["'`])((?:(?!\2).)+)\2/g)) {
    const line = text.slice(0, m.index).split("\n").length;
    use(m[3], `${relative(root, file)}:${line}`, m[1] === "tn");
  }
}
const native = files(join(root, "src-tauri/src"), (n) => n.endsWith(".rs"));
for (const file of native) {
  const text = readFileSync(file, "utf8").split("#[cfg(test)]")[0];
  for (const m of text.matchAll(/"((?:menu|quit|dialog|window)\.[A-Za-z0-9.]+)"/g)) {
    use(m[1], `${relative(root, file)}:${text.slice(0, m.index).split("\n").length}`, false);
  }
}

// The app's and the engine's own messages (msg.*) are looked up by their English text, so each must be written in Rust as it is
// in en.json: one that differs would show in English only (0.85.0 had one).
const rust = [...native, ...files(join(root, "src-tauri/engine/src"), (n) => n.endsWith(".rs"))]
  .map((file) => readFileSync(file, "utf8").replace(/\\\n\s*/g, "").replaceAll('\\"', '"')).join("\n");
// Put together from pieces in Rust, so not to be found whole.
const pieced = new Set(["msg.midiControl", "msg.newPinTold.one", "msg.newPinTold.other", "msg.ppPanic", "msg.byHand"]);
for (const [key, text] of Object.entries(keys)) {
  if (!key.startsWith("msg.") || used.has(key) || pieced.has(key)) continue;
  const piece = text.split(/\{[^}]*\}/).sort((a, b) => b.length - a.length)[0];
  if (!rust.includes(piece)) errors.push(`en.json: ${key}: no message in Rust says "${piece}"`);
}

// The phone page carries its own English, for when it is served without packs: it must match en.json.
const phonePage = readFileSync(join(root, "src-tauri/engine/src/web_remote.html"), "utf8");
for (const m of phonePage.matchAll(/data-t(?:-label)?="(phone\.[A-Za-z0-9]+)"/g)) use(m[1], "web_remote.html", false);
for (const m of phonePage.matchAll(/\bT\("(phone\.[A-Za-z0-9]+)", "((?:[^"\\]|\\.)*)"/g)) {
  use(m[1], "web_remote.html", false);
  if (keys[m[1]] !== undefined && keys[m[1]] !== JSON.parse(`"${m[2]}"`)) errors.push(`web_remote.html: the English of ${m[1]} differs from en.json`);
}
for (const m of phonePage.matchAll(/<(\w+)[^>]*data-t="(phone\.[A-Za-z0-9]+)"[^>]*>([^<]*)</g)) {
  if (keys[m[2]] !== undefined && keys[m[2]] !== m[3]) errors.push(`web_remote.html: the English of ${m[2]} differs from en.json`);
}

// The phone page chooses its language by the Mac's rule: its own `closest`, tried with the table in i18n.rs's test.
{
  const test = /fn a_mac_gets_the_closest_language\(\) \{([\s\S]*?)\n    \}/.exec(readFileSync(join(root, "src-tauri/src/i18n.rs"), "utf8"))?.[1] ?? "";
  const codes = [...(/let codes = \[([^\]]*)\]/.exec(test)?.[1] ?? "").matchAll(/"([^"]+)"/g)].map((m) => m[1]);
  const rows = [...test.matchAll(/\("([^"]*)", (?:Some\("([^"]+)"\)|None)\)/g)];
  const source = /function closest\(wanted, codes\) \{[\s\S]*?\n  \}/.exec(phonePage)?.[0];
  if (!source || codes.length < 10 || rows.length < 10) errors.push("web_remote.html: its rule for choosing a language could not be tried (see scripts/i18n-check.ts)");
  else {
    const closest = new Function(`${source}; return closest;`)() as (wanted: string, codes: string[]) => string | undefined;
    for (const [, wanted, expected] of rows) {
      const got = closest(wanted, codes);
      if (got !== expected) errors.push(`web_remote.html: a phone in "${wanted}" gets ${got ?? "no pack"}, a Mac gets ${expected ?? "no pack"}`);
    }
  }
}

// Engine messages (msg.*) are found by their English, not by key, so they all count as used.
const unused = Object.keys(keys).filter((k) => !k.startsWith("msg.") && !used.has(k) && !built.some((p) => p.test(k)));
if (unused.length) notes.push(`${unused.length} English keys look unused (they may be built in code): ${unused.slice(0, 20).join(", ")}${unused.length > 20 ? ", …" : ""}`);

// Each pack: what the app would leave out, and how complete it is.
const englishKeys = Object.keys(keys);
const listMissing = process.argv.includes("--missing") ? process.argv[process.argv.indexOf("--missing") + 1] : undefined;
const report: string[] = [];
for (const name of readdirSync(packs).filter((n) => n.endsWith(".json") && n !== "en.json").sort()) {
  const raw = JSON.parse(readFileSync(join(packs, name), "utf8"));
  const checked = check(raw, keys);
  if (!checked.pack) {
    errors.push(`${name}: ${checked.refused}`);
    continue;
  }
  for (const { key, why } of checked.skipped) errors.push(`${name}: ${key} is left out: ${why}`);
  const strings = checked.pack.strings;
  // A plural key counts once English's forms are covered by the pack's own forms.
  const translated = englishKeys.filter((k) => k in strings || (englishKeyFor(k, keys) === k && /\.(one|other)$/.test(k) && Object.keys(strings).some((s) => s.replace(/\.[a-z]+$/, "") === k.replace(/\.[a-z]+$/, ""))));
  const missing = englishKeys.filter((k) => !translated.includes(k));
  const same = Object.entries(strings).filter(([k, v]) => keys[k] === v && placeholders(v).length < v.length).length;
  report.push(`${checked.pack.name} (${checked.pack.code}): ${translated.length} of ${englishKeys.length} keys, ${Math.floor((translated.length / englishKeys.length) * 100)}% complete${same ? `, ${same} the same as English` : ""}`);
  if (listMissing === checked.pack.code) report.push(...missing.map((k) => `  missing ${k}: ${keys[k]}`));
}

console.log(`Language packs: English has ${englishKeys.length} keys; ${used.size ? window.length + native.length : 0} files checked.`);
for (const line of report) console.log(`  ${line}`);
for (const note of notes) console.log(`  Note: ${note}`);
if (errors.length) {
  for (const error of errors) console.error(`  Error: ${error}`);
  console.error(`Language packs: ${errors.length} problem${errors.length === 1 ? "" : "s"}.`);
  process.exit(1);
}
