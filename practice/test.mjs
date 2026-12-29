// node practice/test.mjs: builds both practice pages and tries the stand-in Mac, without a browser.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import vm from "node:vm";

const root = new URL("..", import.meta.url).pathname;
const folder = mkdtempSync(join(tmpdir(), "practice-"));
const built = (name, ...more) => {
  execFileSync("python3", [join(root, "scripts/practice-page.py"), "--out", join(folder, name), ...more], { stdio: "pipe" });
  return readFileSync(join(folder, name), "utf8");
};
const online = built("online.html"), offline = built("offline.html", "--offline");

// The names struct Page serialises, read from web.rs, and which of them may be left out.
const struct = readFileSync(join(root, "src-tauri/engine/src/web.rs"), "utf8").match(/struct Page \{\n([\s\S]*?)\n\}/)[1];
const fields = [];
let optional = false;
for (const line of struct.split("\n").map((l) => l.trim())) {
  if (line.startsWith("#[serde(skip_serializing_if")) optional = true;
  const field = line.match(/^([a-z_]+):/);
  if (field) {
    fields.push([field[1].replace(/_([a-z])/g, (_, c) => c.toUpperCase()), optional]);
    optional = false;
  }
}
const LEFT_OUT = ["example", "proPresenter", "check"]; // check comes when it is started, below

// The stand-in in a made-up browser, with a clock the test turns.
function start(page, isOffline) {
  const sent = [], stored = new Map([["houselights.pin", "1234"]]), button = {}, line = { append: (_, b) => assert.equal(b, button) };
  let now = Date.UTC(2027, 0, 4, 9, 30), loaded;
  class Clock extends Date { static now() { return now; } }
  const window = { HOUSELIGHTS_OFFLINE: isOffline || undefined, fetch: async (...request) => { sent.push(request); return new Response(""); } };
  const context = vm.createContext({
    window, Date: Clock, Response, crypto, Uint8Array, Event,
    localStorage: { getItem: (k) => stored.get(k) ?? null, setItem: (k, v) => stored.set(k, v) },
    document: { documentElement: { lang: "es" }, addEventListener: (_, run) => (loaded = run), getElementById: () => line, createElement: () => button, dispatchEvent: () => {} },
  });
  vm.runInContext(page.match(/<script id="pretend">\n([\s\S]*?)<\/script>/)[1], context);
  loaded();
  const ask = async (path, body) => {
    const response = await window.fetch(path, body === undefined ? {} : { method: "POST", body: typeof body === "string" ? body : JSON.stringify(body) });
    return { status: response.status, ...(await response.json()) };
  };
  return { ask, sent, stored, line, button, pass: (ms) => (now += ms), state: () => ask("/api/state"), act: (action) => ask("/api/do", action) };
}

const mac = start(online, false);
let state = await mac.state();

// Every field of struct Page, so that a new one is noticed.
assert.ok(fields.length > 15, "struct Page was not read");
for (const [name, may] of fields) {
  if (LEFT_OUT.includes(name)) assert.ok(may, `${name} can no longer be left out`);
  else assert.ok(name in state, `the answer has no ${name}: see struct Page in web.rs`);
}
for (const name of Object.keys(state)) assert.ok(name === "status" || fields.some(([f]) => f === name), `${name} is not in struct Page`);
assert.equal(mac.stored.get("houselights.pin"), "1234", "a real PIN is left alone");
assert.equal(mac.stored.get("houselights.practice.pin"), "0000");
assert.match(mac.line.textContent, /^Práctica: sin luces reales\. Esta/);
assert.equal(mac.sent.length, 0, "looking is not noted");

// Scenes: one alone, but for Celebration.
const id = (name) => state.scenes.find((s) => s.name === name).id;
const press = (name) => mac.act({ do: "fireScene", scene: id(name), fade: null });
const active = async () => (await mac.state()).active.map((a) => state.scenes.find((s) => s.id === a).name).sort();
assert.equal(state.before, false);
await press("Worship");
assert.equal((await mac.state()).before, false, "nothing to go back to after the first press");
await press("Celebration");
await press("Sermon");
assert.deepEqual(await active(), ["Celebration", "Sermon"]);
await mac.act({ do: "releaseScene", scene: id("Celebration"), fade: null });
assert.deepEqual(await active(), ["Sermon"]);
await mac.act({ do: "lookBefore" });
assert.deepEqual(await active(), ["Celebration", "Sermon"]);

// The safe look: alone, out of Blackout, and nothing starts by itself until somebody goes on.
await press("Celebration");
await mac.act({ do: "blackout", on: true });
await mac.act({ do: "setMaster", level: 0, fade: 0 });
mac.pass(1000);
await mac.act({ do: "safeLook" });
let held = await mac.state();
assert.deepEqual([await active(), held.blackout, held.master, held.safe, held.byHand], [["Sermon"], false, 1, { name: "Sermon", on: true }, true]);
await mac.act({ do: "lookBefore" });
held = await mac.state();
assert.deepEqual([await active(), held.safe.on, held.byHand], [["Celebration", "Sermon"], false, false]);

// GO walks the whole cue list and Back goes one up.
const names = [];
for (let cues = (await mac.state()).cues; cues.next; cues = (await mac.state()).cues) {
  names.push(cues.next.name);
  assert.equal((await mac.ask("/api/cue", { at: cues.at, back: false })).status, 200);
}
const sample = JSON.parse(readFileSync(join(root, "examples/sample-service.json"), "utf8"));
assert.deepEqual(names, sample.cues.map((c) => c.name));
state = await mac.state();
assert.equal(state.cues.next, null);
assert.equal((await mac.ask("/api/cue", { at: state.cues.at, back: false })).status, 503);
assert.equal((await mac.ask("/api/cue", { at: null, back: false })).status, 503, "a list that moved on");
await mac.ask("/api/cue", { at: state.cues.at, back: true });
assert.equal((await mac.state()).cues.now, sample.cues.at(-2).name);
// The cue that follows by itself does, unless Only by hand is on.
for (const [byHand, then] of [[false, "Announcements"], [true, "Kids go to class"]]) {
  await mac.ask("/api/hand", { on: byHand });
  while ((await mac.state()).cues.next?.name !== "Kids go to class") {
    const { cues } = await mac.state();
    await mac.ask("/api/cue", { at: cues.at, back: true });
  }
  await mac.ask("/api/cue", { at: (await mac.state()).cues.at, back: false });
  mac.pass(9000);
  assert.equal((await mac.state()).cues.now, then);
}

// Blackout and master leave the scenes as they are.
const was = await active();
await mac.act({ do: "blackout", on: true });
await mac.act({ do: "setMaster", level: 0.4, fade: 0 });
state = await mac.state();
assert.deepEqual([state.blackout, state.master, await active()], [true, 0.4, was]);
await mac.act({ do: "blackout", on: false });
await mac.act({ do: "setMaster", level: 7, fade: 0 });
state = await mac.state();
assert.deepEqual([state.blackout, state.master], [false, 1]);
assert.equal((await mac.act({ do: "panic" })).status, 403);
assert.equal((await mac.act({ do: "setMaster" })).status, 403);
assert.equal((await mac.act("{")).status, 400);
await mac.act({ do: "setIntensity", target: "house", level: 0.5, fade: 0 });
assert.equal((await mac.state()).house, 0.5);
await mac.act({ do: "moveFader", fader: "@stage", level: 0.8 });
await mac.act({ do: "moveFader", fader: "speaker", level: 0.4 });
await mac.act({ do: "moveFader", fader: "@stage", level: 0.4 });
assert.deepEqual((await mac.state()).faders.map((f) => f.level), [0.4, 0.2]);
assert.equal((await mac.act({ do: "moveFader", fader: "gone", level: 1 })).status, 403);
assert.equal((await mac.ask("/api/skip", { at: state.clock.at, skip: true })).clock.skipped, true);

// Messages: sent, seen, taken back.
const secret = "Sam's child is crying in room 9";
const { sent } = await mac.ask("/api/message", { panels: state.messages.panels.map(([p]) => p), text: secret });
assert.equal(sent.length, 2);
mac.pass(9000);
assert.deepEqual((await mac.state()).messages.list.map((m) => m[2]), ["seen", "shown"]);
await mac.ask("/api/message", { takeBack: sent });
assert.deepEqual((await mac.state()).messages.list, []);
assert.equal((await mac.ask("/api/message", { panels: ["nobody"], text: "Hi" })).status, 503);

// Check the lights: every light once, in the shape of struct CheckNow; a scene ends it, and a finished list stays until closed.
const answerCheck = (say, light) => mac.ask("/api/check", { say, light });
assert.equal(mac.button.textContent, "Revisar las luces");
assert.equal((await answerCheck("works", "x")).status, 503);
mac.button.onclick();
let { check } = await mac.state();
const rust = readFileSync(join(root, "src-tauri/engine/src/web.rs"), "utf8").match(/struct CheckNow \{\n([\s\S]*?)\n\}/)[1];
assert.deepEqual(Object.keys(check).sort(), [...rust.matchAll(/^ {4}([a-z]+):/gm)].map((m) => m[1]).sort());
assert.equal(mac.button.textContent, "Detener");
assert.equal(check.of, sample.fixtures.length);
const firstLight = check.light;
assert.equal((await answerCheck("broken", firstLight)).status, 200);
assert.equal((await answerCheck("broken", firstLight)).status, 503, "a second tap does not count for the next light");
assert.equal((await mac.ask("/api/describe", { light: firstLight, about: "  Over the\npiano " })).status, 200);
({ check } = await mac.state());
assert.equal((await mac.ask("/api/describe", { light: "nobody", about: "x" })).status, 403);
assert.equal((await mac.ask("/api/lands", { light: firstLight, x: 0.25, y: 2 })).status, 200);
assert.equal((await mac.ask("/api/lands", { light: "nobody", x: 0, y: 0 })).status, 403);
assert.deepEqual((await mac.state()).check.plan.others, [[0.25, 1]]);
await answerCheck("back", check.light);
({ check } = await mac.state());
assert.deepEqual([check.light, check.about, check.done, check.broken.length], [firstLight, "Over the piano", 0, 1]);
const seen = new Set();
for (; check.light; { check } = await mac.state()) {
  seen.add(check.light);
  await answerCheck(seen.size === 3 ? "broken" : "works", check.light);
}
assert.deepEqual([seen.size, check.done, check.broken.length], [check.of, check.of, 1]);
assert.equal(mac.button.textContent, "Cerrar");
await press("Worship");
assert.ok((await mac.state()).check, "the finished list stays");
mac.button.onclick();
assert.equal((await mac.state()).check, undefined);
mac.button.onclick();
await press("Sermon");
assert.equal((await mac.state()).check, undefined, "a scene ends it");
assert.equal(mac.button.textContent, "Revisar las luces");
await mac.act({ do: "blackout", on: true });
assert.equal(mac.button.disabled, true);
await mac.act({ do: "blackout", on: false });

// The song changes the scenes by itself, ends by itself, and stops at a second press.
const sing = async () => mac.act({ do: "runMacro", macro: (await mac.state()).songs[0].id });
await sing();
assert.equal((await mac.state()).playing.length, 1);
assert.ok((await active()).includes("Worship, reflective") && !(await active()).includes("Worship"));
mac.pass(21000);
assert.ok((await active()).includes("Worship") && !(await active()).includes("Worship, reflective"));
mac.pass(40000);
assert.equal((await mac.state()).playing.length, 0);
await sing();
await sing();
assert.equal((await mac.state()).playing.length, 0);
assert.equal((await mac.act({ do: "runMacro", macro: "macro-start" })).status, 403);

// Sliders: one note a second at most.
const notes = () => mac.sent.filter(([url]) => url.includes("what=master")).length;
mac.pass(2000);
const masters = notes();
for (let i = 0; i < 20; i++, mac.pass(100)) await mac.act({ do: "setMaster", level: i / 20, fade: 0 });
assert.equal(notes(), masters + 2);

// Noted addresses: a fixed shape, so nothing typed or named can be in one.
for (const [url, options] of mac.sent) {
  assert.match(url, /^noted\?v=[0-9a-f]{8}&n=\d+&what=(scene|scene-off|go|back|master|house|fader|blackout|before|safe|hand|skip|message|take-back|tempo|check|check-open|describe|song|song-stop)$/);
  assert.equal(options.credentials, "omit");
}
assert.equal(new Set(mac.sent.map(([url]) => url.slice(0, 16))).size, 1, "one number for one visit");
assert.deepEqual(mac.sent.map(([url]) => Number(url.match(/&n=(\d+)/)[1])), mac.sent.map((_, i) => i + 1));

// Offline sends nothing.
const app = start(offline, true);
await app.act({ do: "fireScene", scene: state.scenes[0].id, fade: null });
await app.act({ do: "setMaster", level: 0.5, fade: 0 });
await app.ask("/api/message", { panels: ["PRACTICE0001"], text: "Hi" });
assert.equal(app.sent.length, 0);
assert.equal(app.line.textContent, "Práctica: sin luces reales.");
assert.match(offline, /window\.HOUSELIGHTS_OFFLINE = true/);
assert.doesNotMatch(online, /window\.HOUSELIGHTS_OFFLINE = true/);
for (const page of [online, offline]) assert.doesNotMatch(page, /icon\.png|app\.webmanifest|\/\*SHOW\*\/|\/\*PRETEND\*\//);

rmSync(folder, { recursive: true });
console.log(`The practice remote passes: ${mac.sent.length} presses noted online, none offline.`);
