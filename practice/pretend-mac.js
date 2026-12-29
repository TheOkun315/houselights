// A stand-in for the Mac, for the practice copy of the phone remote. It answers the page's /api/ requests in the shapes
// web.rs gives and keeps everything in memory: no real lights. scripts/practice-page.py puts it in front of the page's
// own script, with the made-up show from examples/sample-service.json in place of the SHOW marker.
(() => {
  const show = /*SHOW*/null;
  const offline = window.HOUSELIGHTS_OFFLINE === true;
  const real = window.fetch;

  // The page must open without asking for a PIN. The key is the practice copy's own (the build renames it), so the
  // PIN of a real remote is never read or written here.
  localStorage.setItem("houselights.practice.pin", "0000");

  document.addEventListener("DOMContentLoaded", () => {
    const spanish = document.documentElement.lang.startsWith("es");
    const first = spanish ? "Práctica: sin luces reales." : "Practice: no real lights.";
    const second = spanish ? " Esta página anota qué botones se pulsan, sin nombres." : " This page notes which buttons are pressed, without names.";
    const line = document.getElementById("practice");
    line.textContent = offline ? first : first + second;
    // On a real Mac this is started in LightUsher's own window.
    checkButton = document.createElement("button");
    checkButton.type = "button";
    checkButton.onclick = () => {
      if (check) check = null;
      else if (!blackout) [check, live] = [{ at: 0, broken: [] }, true];
      note("check-open");
      showCheckButton();
      // The page asks for the state when it comes back into view: now, rather than at its next turn.
      document.dispatchEvent(new Event("visibilitychange"));
    };
    line.append(" ", checkButton);
    showCheckButton();
  });

  // Noting presses: a kind of button and a count, nothing typed and nothing about the person. The number for this
  // visit is new each time the page loads and is kept only in memory.
  const visit = offline ? "" : Array.from(crypto.getRandomValues(new Uint8Array(4)), (b) => b.toString(16).padStart(2, "0")).join("");
  let count = 0;
  const lastSlid = {};
  function note(what) {
    if (offline) return;
    if (what === "master" || what === "house" || what === "fader") {
      if (Date.now() - (lastSlid[what] || 0) < 1000) return;
      lastSlid[what] = Date.now();
    }
    real.call(window, `noted?v=${visit}&n=${++count}&what=${what}`, { credentials: "omit", cache: "no-store", referrerPolicy: "no-referrer", keepalive: true }).catch(() => {});
  }

  // ---- The show as it stands ----
  const on = new Set();
  let master = 1, blackout = false, house = 0, houseBy = null, stage = 0, speaker = 0, byHand = false, tempo = 100;
  let cue = null, followAt = null;
  // "Look before": only once something has been done to the lights, as on the Mac.
  let live = false, before = null, beforeAt = 0;
  // The safe look, on until somebody starts something else; `safeHolds` as in rig.rs.
  let safeOn = false, safeHolds = false;
  const safeScene = show.scenes.find((s) => s.name === "Sermon");
  function endSafe() {
    if (safeHolds) byHand = false;
    safeOn = safeHolds = false;
  }
  // A made-up set time, a while from now, so that Skip can be tried. Nothing starts when it comes.
  let setTime = 0, skipped = false;
  const panels = [["PRACTICE0001", "Lobby", 8000], ["PRACTICE0002", "Sound booth", 15000]];
  let messages = []; // { number, panel, sent (ms), seenAfter (ms) }
  let newest = 0;

  // Check the lights: { at, broken }, over once `at` is past the last light.
  let check = null, checkButton = null;
  const checking = () => check !== null && check.at < show.lights.length;
  function showCheckButton() {
    if (!checkButton) return;
    const words = show.checkWords[document.documentElement.lang] || show.checkWords.en;
    checkButton.textContent = words[!check ? 0 : checking() ? 1 : 2];
    checkButton.disabled = !check && blackout;
  }

  // One made-up song, as "From a song…" makes them: it changes the scenes by itself for a minute.
  const song = { id: "practice-song", name: "Opening song", color: "#ff6fb1", strip: [] };
  const verse = [[0, "Worship, reflective"], [20000, "Worship"], [30000, "Worship, reflective"], [50000, "Worship"]];
  let songAt = null, played = 0;
  function playSong(now) {
    if (songAt === null) return;
    for (; played < verse.length && now - songAt >= verse[played][0]; played++) fire(show.scenes.find((s) => s.name === verse[played][1]).id);
    if (now - songAt >= 60000) songAt = null;
  }

  const scene = (id) => show.scenes.find((s) => s.id === id);
  const stand = () => JSON.stringify([[...on].sort(), house, houseBy, cue]);

  function release(id) {
    on.delete(id);
    if (houseBy === id) [house, houseBy] = [0, null];
  }
  function fire(id) {
    const wanted = scene(id);
    live = true;
    on.add(id);
    if (wanted.house != null) [house, houseBy] = [wanted.house, id];
    if (wanted.solo) [stage, speaker] = wanted.strip.length ? [1, 0.8] : [0, 0];
    if (wanted.solo) for (const other of show.scenes) if (other.solo && other.id !== id) release(other.id);
  }
  function goTo(at, follow) {
    const to = show.cues[at];
    cue = to.id;
    fire(to.scene);
    followAt = follow && to.follow != null && !byHand ? Date.now() + to.follow * 1000 : null;
  }
  // Somebody wants the lights. A list that is finished stays until it is closed.
  function endCheck() {
    if (checking()) check = null;
  }
  // A press by a person: remembers the look it replaces.
  function pressed(change) {
    const was = live ? stand() : null;
    endSafe();
    change();
    endCheck();
    if (was && was !== stand()) before = was;
  }

  // What is due by now: a cue that follows by itself, the set time, and messages grown old.
  function tick() {
    const now = Date.now();
    if (followAt !== null && now >= followAt) {
      followAt = null;
      const at = show.cues.findIndex((c) => c.id === cue);
      if (at >= 0 && show.cues[at + 1]) goTo(at + 1, true);
    }
    playSong(now);
    if (now >= setTime) [setTime, skipped] = [(Math.floor(now / 3600000) + 2) * 3600000, false];
    messages = messages.filter((m) => now - m.sent < m.seenAfter + 600000);
  }

  function cueList() {
    const at = show.cues.findIndex((c) => c.id === cue);
    const next = show.cues[at + 1];
    return {
      at: cue,
      now: at < 0 ? "" : show.cues[at].name,
      next: next ? { id: next.id, name: next.name, note: next.note } : null,
      back: at > 0,
      notes: show.cues.some((c) => c.note),
    };
  }

  function sentMessages() {
    const now = Date.now();
    return {
      panels: panels.map(([id, name]) => [id, name]),
      list: messages.map((m) => [m.number, m.panel, now - m.sent >= m.seenAfter ? "seen" : now - m.sent >= 1500 ? "shown" : "waiting", Math.floor(m.sent / 1000)]),
    };
  }

  // Struct Page in web.rs. Left out as the Mac leaves them out: example, proPresenter, and check while there is none.
  function page() {
    return {
      name: show.name,
      scenes: show.scenes.map(({ id, name, color, strip }) => ({ id, name, color, strip })),
      active: show.scenes.filter((s) => on.has(s.id)).map((s) => s.id),
      master,
      blackout,
      panic: false,
      lost: false,
      before: before !== null,
      safe: { name: safeScene.name, on: safeOn },
      house,
      faders: [{ id: "@stage", name: "", level: stage }, { id: "speaker", name: "Speaker", level: speaker }],
      tempo,
      songs: [song],
      playing: songAt === null ? [] : [song.id],
      clock: { at: setTime / 1000, what: show.scenes.find((s) => s.name === "Walk-in").name, skipped },
      byHand,
      cues: cueList(),
      messages: sentMessages(),
      ...(check && { check: checkNow() }),
    };
  }
  function checkNow() {
    const light = show.lights[check.at];
    return {
      light: light ? light.id : "",
      name: light ? light.name : "",
      about: light ? light.about : "",
      describe: true,
      ...(light && { plan: { at: light.at, lands: light.lands, drawn: show.drawn, others: show.lights.filter((l) => l !== light && l.lands).map((l) => l.lands.slice(0, 2)) } }),
      done: check.at,
      of: show.lights.length,
      broken: show.lights.filter((l) => check.broken.includes(l.id)).map((l) => l.name),
    };
  }

  const ok = (what, body = page()) => ({ status: 200, body, what });
  const no = (status, error) => ({ status, body: { error } });
  const unread = () => no(400, "Could not read the request");
  const notAllowed = () => no(403, "The web remote cannot do that");
  const level = (value) => typeof value === "number" && Number.isFinite(value);
  const clamp = (value) => Math.min(1, Math.max(0, value));

  // /api/do: the actions a phone may send (`allowed` in web.rs).
  function act(action) {
    if (!action || typeof action.do !== "string") return no(400, "Not an action");
    switch (action.do) {
      case "fireScene":
        if (!scene(action.scene)) return notAllowed();
        pressed(() => { followAt = null; fire(action.scene); });
        return ok("scene");
      case "releaseScene":
        if (!scene(action.scene)) return notAllowed();
        pressed(() => { followAt = null; release(action.scene); });
        return ok("scene-off");
      case "toggleScene": {
        if (!scene(action.scene)) return notAllowed();
        const was = on.has(action.scene);
        pressed(() => { followAt = null; if (was) release(action.scene); else fire(action.scene); });
        return ok(was ? "scene-off" : "scene");
      }
      case "setMaster":
        if (!level(action.level)) return notAllowed();
        master = clamp(action.level);
        return ok("master");
      case "setIntensity":
        if (action.target !== "house" || !level(action.level)) return notAllowed();
        house = clamp(action.level);
        live = true;
        return ok("house");
      case "moveFader":
        if (!["@stage", "speaker"].includes(action.fader) || !level(action.level)) return notAllowed();
        if (action.fader === "speaker") speaker = clamp(action.level);
        // The speaker's light is one of the stage's, and keeps its share.
        else [stage, speaker] = [clamp(action.level), stage ? clamp(speaker * (action.level / stage)) : clamp(action.level)];
        stage = Math.max(stage, speaker);
        live = true;
        return ok("fader");
      case "blackout":
        blackout = typeof action.on === "boolean" ? action.on : !blackout;
        if (blackout) live = true;
        endCheck();
        return ok("blackout");
      case "lookBefore":
        // A second press at once would only swap back.
        if (before !== null && Date.now() - beforeAt >= 800) {
          endCheck();
          endSafe();
          const now = stand();
          const [scenes, level_, by, at] = JSON.parse(before);
          on.clear();
          for (const id of scenes) on.add(id);
          [house, houseBy, cue, before, beforeAt, followAt] = [level_, by, at, now, Date.now(), null];
        }
        return ok("before");
      case "safeLook":
        pressed(() => {
          [followAt, songAt, blackout, master] = [null, null, false, 1];
          on.clear();
          houseBy = null;
          fire(safeScene.id);
          safeOn = true;
          if (!byHand) byHand = safeHolds = true;
        });
        return ok("safe");
      case "runMacro":
        if (action.macro !== song.id) return notAllowed();
        if (songAt !== null) {
          songAt = null;
          return ok("song-stop");
        }
        pressed(() => { [followAt, songAt, played] = [null, Date.now(), 0]; playSong(songAt); });
        return ok("song");
      case "tapTempo":
        tap();
        return ok("tempo");
      default:
        return notAllowed();
    }
  }

  let taps = [];
  function tap() {
    const now = Date.now();
    if (taps.length && now - taps[taps.length - 1] > 2000) taps = [];
    taps = [...taps, now].slice(-8);
    if (taps.length > 1) tempo = Math.min(300, Math.max(20, (60000 * (taps.length - 1)) / Math.max(1, now - taps[0])));
  }

  function message(wanted) {
    if (Array.isArray(wanted.takeBack) && wanted.takeBack.length) {
      messages = messages.filter((m) => !wanted.takeBack.includes(m.number));
      return ok("take-back", { sent: [] });
    }
    const to = [...new Set(Array.isArray(wanted.panels) ? wanted.panels : [])].sort();
    if (!to.length || !to.every((id) => panels.some(([p]) => p === id))) return no(503, "That panel is not answering now");
    const text = String(wanted.text || "").trim();
    if (!text) return no(400, "Write a message first");
    if ([...text].length > 120) return no(400, "A message can have at most 120 letters");
    // The words are not kept: the page keeps its own, as with the Mac.
    const sent = to.map((panel) => {
      newest = Math.max(Math.floor(Date.now() / 1000), newest + 1);
      messages = messages.filter((m) => m.panel !== panel);
      messages.push({ number: newest, panel, sent: Date.now(), seenAfter: panels.find(([p]) => p === panel)[2] });
      return newest;
    });
    return ok("message", { sent });
  }

  // An answer names the light the phone shows, so a second tap does not count for the next one.
  function checkStep({ say, light }) {
    if (!["works", "broken", "back"].includes(say)) return notAllowed();
    if (!checking() || show.lights[check.at].id !== light) return no(503, "The check has moved on; look again");
    if (say !== "back") {
      check.broken = check.broken.filter((id) => id !== light);
      if (say === "broken") check.broken.push(light);
    }
    check.at = say === "back" ? Math.max(0, check.at - 1) : check.at + 1;
    return ok("check");
  }
  function describe({ light, about }) {
    const at = show.lights.findIndex((l) => l.id === light);
    if (!check || at < 0 || (at > check.at && !check.broken.includes(light))) return notAllowed();
    show.lights[at].about = [...String(about ?? "").replace(/\s+/g, " ").trim()].slice(0, 80).join("");
    return ok("describe");
  }
  function lands({ light, x, y }) {
    const at = show.lights.findIndex((l) => l.id === light);
    if (!check || at < 0 || (at > check.at && !check.broken.includes(light))) return notAllowed();
    if (![x, y].every(Number.isFinite)) return unread();
    show.lights[at].lands = [...[x, y].map((v) => Math.min(1, Math.max(0, v))), (show.lights[at].lands || [0, 0, 0.07])[2]];
    return ok("describe");
  }

  function answer(method, path, body) {
    tick();
    if (method === "GET") return path === "/api/state" ? ok() : no(404, "Not found");
    if (!["/api/do", "/api/cue", "/api/hand", "/api/skip", "/api/message", "/api/check", "/api/describe", "/api/lands"].includes(path)) return no(404, "Not found");
    let wanted;
    try { wanted = JSON.parse(body); } catch { return path === "/api/do" ? no(400, "Not an action") : unread(); }
    if (path === "/api/do") return act(wanted);
    if (!wanted || typeof wanted !== "object") return unread();
    if (path === "/api/message") return message(wanted);
    if (path === "/api/cue") {
      if (typeof wanted.back !== "boolean") return unread();
      const list = cueList();
      if (list.at !== (wanted.at ?? null)) return no(503, "The cue list has moved on; look again");
      const at = show.cues.findIndex((c) => c.id === cue);
      if (wanted.back ? !list.back : !list.next) return no(503, "There is no cue that way");
      // Going back means something went wrong, so it does not run on by itself.
      pressed(() => goTo(wanted.back ? at - 1 : at + 1, !wanted.back));
      return ok(wanted.back ? "back" : "go");
    }
    if (path === "/api/hand") {
      if (typeof wanted.on !== "boolean") return unread();
      [byHand, safeHolds] = [wanted.on, false];
      if (byHand) followAt = null;
      return ok("hand");
    }
    if (path === "/api/skip") {
      if (typeof wanted.skip !== "boolean") return unread();
      if (wanted.at !== setTime / 1000) return no(503, "That time has passed");
      skipped = wanted.skip;
      return ok("skip");
    }
    return path === "/api/check" ? checkStep(wanted) : path === "/api/lands" ? lands(wanted) : describe(wanted);
  }

  window.fetch = function (input, options = {}) {
    if (typeof input !== "string" || !input.startsWith("/api/")) return real.apply(this, arguments);
    const { status, body, what } = answer(options.method || "GET", input.split("?")[0], options.body);
    if (what) note(what);
    showCheckButton();
    return Promise.resolve(new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } }));
  };
})();
