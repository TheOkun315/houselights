// Makes the list of towns that "The building is at" searches (src-tauri/engine/assets/towns.zip), so that it works without internet.
// From GeoNames (https://www.geonames.org, CC BY 4.0). Get cities1000.zip (unpacked) and admin1CodesASCII.txt from
// https://download.geonames.org/export/dump/ into a folder, then: node scripts/towns.ts <folder>
//
// Lines of fields between tabs, largest town first:
//   C  US     words that mean the country, in every language of the app
//   R  US.CO  Colorado  words that mean it
//   US.CO  Parker  3952  -10476  other names, with | between them (in the place of the first: how the name is compared)
import { execFileSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { plain } from "../src/lib/place.ts";

const from = process.argv[2];
if (!from) throw new Error("Which folder are cities1000.txt and admin1CodesASCII.txt in?");
const read = (name: string) => readFileSync(join(from, name), "utf8").split("\n").filter(Boolean).map((line) => line.split("\t"));
const words = (...names: string[]) => [...new Set(names.flatMap((name) => plain(name).split(" ")))].filter(Boolean).join(" ");

/** Canada's are numbers there. The United States and Australia have letters or none. */
const CANADA: Record<string, string> = { "01": "AB", "02": "BC", "03": "MB", "04": "NB", "05": "NL", "07": "NS", "08": "ON", "09": "PE", "10": "QC", "11": "SK", "12": "YT", "13": "NT", "14": "NU" };
const AUSTRALIA: Record<string, string> = { "01": "ACT", "02": "NSW", "03": "NT", "04": "QLD", "05": "SA", "06": "TAS", "07": "VIC", "08": "WA" };
const COUNTRY: Record<string, string> = { US: "usa america", GB: "uk britain", AE: "uae", KR: "korea", CD: "congo", CZ: "czech republic" };
const languages = readdirSync(new URL("../src/lib/i18n/", import.meta.url)).filter((f) => f.endsWith(".json")).map((f) => f.slice(0, -5));

// Gone or given up, or one part of a field.
const GONE = new Set(["PPLH", "PPLQ", "PPLW", "PPLCH", "PPLF"]);
const towns = read("cities1000.txt").filter((t) => !GONE.has(t[7])).sort((a, b) => +b[14] - +a[14] || +a[0] - +b[0]);
const used = new Set(towns.map((t) => `${t[8]}.${t[10]}`));
const lines: string[] = [];
for (const country of [...new Set(towns.map((t) => t[8]))].sort())
  lines.push(["C", country, words(country, COUNTRY[country] ?? "", ...languages.map((l) => new Intl.DisplayNames(l, { type: "region" }).of(country) ?? ""))].join("\t"));
for (const [code, name, ascii] of read("admin1CodesASCII.txt")) {
  if (!used.has(code)) continue;
  const [country, state] = code.split(".");
  const letters = country === "CA" ? CANADA[state] : country === "AU" ? AUSTRALIA[state] : /^[A-Z]+$/.test(state) ? state : "";
  lines.push(["R", code, name, words(letters ?? "", name, ascii)].join("\t"));
}

/** Of a large city also what it is called elsewhere, in the letters the app's languages use, without airport codes. */
const LARGE = 100_000;
const SHORT: [RegExp, string][] = [[/^st /, "saint "], [/^saint /, "st "], [/^ft /, "fort "], [/^fort /, "ft "], [/^mt /, "mount "], [/^mount /, "mt "]];
const near = new Map<string, [number, number][]>();
let count = 0;
for (const t of towns) {
  const [name, code, north, east] = [t[1], `${t[8]}.${t[10]}`, Math.round(+t[4] * 100), Math.round(+t[5] * 100)];
  // The same town twice, once as the seat of something.
  const same = near.get(`${code} ${name}`) ?? [];
  if (same.some(([n, e]) => Math.abs(n - north) < 10 && Math.abs(e - east) < 10)) continue;
  near.set(`${code} ${name}`, [...same, [north, east]]);
  const main = plain(name);
  const others = new Set([plain(t[2])]);
  for (const [short, long] of SHORT) if (short.test(main)) others.add(main.replace(short, long));
  if (+t[14] >= LARGE)
    for (const other of t[3].split(",")) if (/^[\p{Script=Latin}\p{Script=Han}\p{Script=Hangul}\s'’.-]+$/u.test(other) && !/^[A-Z]{1,4}$/.test(other) && (other.length > 2 || /\P{Script=Latin}/u.test(other))) others.add(plain(other));
  others.delete(main);
  // What begins with another one is found by that one already, as far as it is typed.
  const kept = [...others].filter((o) => o && !main.startsWith(o));
  lines.push([code, name, north, east, [main, ...kept].join("|")].join("\t"));
  count += 1;
}

const folder = mkdtempSync(join(tmpdir(), "towns-"));
const out = resolve(new URL("../src-tauri/engine/assets/towns.zip", import.meta.url).pathname);
writeFileSync(join(folder, "towns.txt"), lines.join("\n") + "\n");
utimesSync(join(folder, "towns.txt"), 1_798_761_600, 1_798_761_600);
rmSync(out, { force: true });
execFileSync("/usr/bin/zip", ["-9", "-X", "-q", out, "towns.txt"], { cwd: folder });
rmSync(folder, { recursive: true });
console.log(`${count} towns, ${(readFileSync(out).length / 1e6).toFixed(1)} MB packed, ${(lines.join("\n").length / 1e6).toFixed(1)} MB unpacked`);
