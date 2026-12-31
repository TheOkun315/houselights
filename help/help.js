// The built-in help of LightUsher. The top half is pure functions (node loads them in scripts/test_help.py);
// the bottom half is the page. No libraries, no fetch: the text is in the page itself.
(function () {
  "use strict";

  const WEIGHT = { title: 12, words: 8, head: 4, text: 1.5 };
  const STOP = {
    en: new Set("a an the to it its my i is are how do does did of what can with and or me on in for when be".split(" ")),
    es: new Set("el la los las un una unos unas de del al que como se mi me y o en por para es son hay".split(" ")),
  };

  /** Lower case, no accents, only letters and digits, single spaces. */
  function norm(s) {
    return String(s).toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/['’]/g, "")
      .replace(/[^\p{L}\p{N}]+/gu, " ").trim();
  }
  const stem = (w) => (w.length > 3 && w.endsWith("s") ? w.slice(0, -1) : w);

  /** The words of a text, with "wi-fi" also as "wifi". */
  function tokens(s) {
    const out = norm(s).split(" ").filter(Boolean);
    for (const joined of String(s).match(/[\p{L}\p{N}]+(?:-[\p{L}\p{N}]+)+/gu) || []) out.push(norm(joined.replace(/-/g, "")));
    return out.map(stem);
  }

  /** Damerau distance (one swap counts as one), stopping above max. */
  function distance(a, b, max) {
    if (Math.abs(a.length - b.length) > max) return max + 1;
    let before = null;
    let prev = Array.from({ length: b.length + 1 }, (_, i) => i);
    for (let i = 1; i <= a.length; i++) {
      const row = [i];
      let best = i;
      for (let j = 1; j <= b.length; j++) {
        let d = Math.min(prev[j] + 1, row[j - 1] + 1, prev[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1));
        if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) d = Math.min(d, before[j - 2] + 1);
        row.push(d);
        if (d < best) best = d;
      }
      if (best > max) return max + 1;
      before = prev;
      prev = row;
    }
    return prev[b.length];
  }

  function buildIndex(data) {
    const vocabulary = new Map(); // word -> Map(topic number -> {w: best field weight, n: times in the text})
    const topics = data.topics.map((t, n) => {
      const fields = { title: t.title, words: t.words, head: t.heads.join(" . "), text: t.text.join(" . ") };
      const phrases = {};
      for (const [name, value] of Object.entries(fields)) {
        const parts = name === "words" ? value.split(",") : value.split(" . ");
        phrases[name] = parts.map((p) => " " + tokens(p).join(" ") + " ").join("|");
        for (const word of tokens(value)) {
          let at = vocabulary.get(word);
          if (!at) vocabulary.set(word, (at = new Map()));
          const hit = at.get(n) || { w: 0, n: 0 };
          hit.w = Math.max(hit.w, WEIGHT[name]);
          if (name === "text") hit.n++;
          at.set(n, hit);
        }
      }
      return { ...t, phrases };
    });
    const groups = (data.synonyms || []).map((g) => g.map((e) => tokens(e.replace(/-/g, "")).join(" ")));
    return { lang: data.lang || "en", topics, vocabulary, groups };
  }

  /** What the typed words ask for: each thing asked, with the other words for it. */
  function concepts(index, query) {
    const typed = norm(String(query).replace(/(\p{L})-(\p{L})/gu, "$1$2")).split(" ").filter(Boolean).map(stem);
    const used = new Array(typed.length).fill(false);
    const found = [];
    const entries = [];
    for (const g of index.groups) for (const e of g) entries.push([e.split(" "), g]);
    entries.sort((a, b) => b[0].length - a[0].length);
    const same = (word, entry) => word === entry || (entry.length >= 4 && word.length >= 4 && distance(word, entry, 1) <= 1 && !index.vocabulary.has(word));
    for (const [parts, group] of entries) {
      for (let i = 0; i + parts.length <= typed.length; i++) {
        if (parts.every((p, k) => !used[i + k] && same(typed[i + k], p))) {
          const text = typed.slice(i, i + parts.length).join(" ");
          for (let k = 0; k < parts.length; k++) used[i + k] = true;
          const alts = new Map([[text, 1], [parts.join(" "), 1]]);
          for (const g of index.groups) if (g.includes(parts.join(" "))) for (const other of g) if (!alts.has(other)) alts.set(other, 0.55);
          found.push({ at: i, alts });
        }
      }
    }
    typed.forEach((w, i) => {
      if (!used[i]) found.push({ at: i, alts: new Map([[w, 1]]), stop: (STOP[index.lang] || STOP.en).has(w) });
    });
    const asked = found.filter((c) => !c.stop);
    return (asked.length ? asked : found).sort((a, b) => a.at - b.at);
  }

  /** The words in the help that a typed word can mean, and how well. */
  function matches(index, word, fuzzy) {
    const out = new Map();
    let direct = false;
    for (const v of index.vocabulary.keys()) {
      let q = 0;
      if (v === word) q = 1;
      else if (word.length >= 3 && v.startsWith(word)) q = 0.75;
      else if (fuzzy && v.length >= 4 && word.startsWith(v) && word.length - v.length <= 3) q = 0.55;
      if (q) { out.set(v, q); direct = true; }
    }
    if (!direct && fuzzy && word.length >= 4) {
      const max = word.length >= 8 ? 2 : 1;
      for (const v of index.vocabulary.keys()) {
        let d = distance(word, v, max);
        for (let len = word.length - 1; len <= word.length + 1 && d > max; len++) {
          if (len >= 4 && len < v.length) d = distance(word, v.slice(0, len), max);
        }
        if (d <= max) out.set(v, 0.45 / d);
      }
    }
    return out;
  }

  /** Topics for what was typed, best first: [{id, group, title, score, snippet: [[text, marked]]}]. */
  function search(index, query) {
    const asked = concepts(index, query);
    if (!asked.length) return [];
    const scores = index.topics.map(() => ({ score: 0, met: 0, marked: new Set() }));
    for (const concept of asked) {
      const best = new Map(); // topic -> score for this thing asked
      const count = new Map();
      for (const [alt, weight] of concept.alts) {
        if (alt.includes(" ")) {
          index.topics.forEach((t, n) => {
            for (const field of Object.keys(WEIGHT)) {
              if (t.phrases[field].includes(" " + alt + " ")) {
                best.set(n, Math.max(best.get(n) || 0, weight * WEIGHT[field] * 1.2));
                for (const w of alt.split(" ")) scores[n].marked.add(w);
              }
            }
          });
          continue;
        }
        for (const [word, q] of matches(index, alt, weight === 1)) {
          for (const [n, hit] of index.vocabulary.get(word)) {
            best.set(n, Math.max(best.get(n) || 0, weight * q * hit.w));
            count.set(n, Math.max(count.get(n) || 0, Math.min(hit.n, 5) * weight * q * 0.5));
            scores[n].marked.add(word);
          }
        }
      }
      for (const [n, s] of best) {
        scores[n].score += s + (count.get(n) || 0);
        scores[n].met++;
      }
    }
    const whole = " " + tokens(query).join(" ") + " ";
    const need = Math.ceil(asked.length / 2);
    const out = [];
    scores.forEach((s, n) => {
      if (s.met < need) return;
      const t = index.topics[n];
      let score = s.score * (s.met / asked.length) ** 2;
      if (t.phrases.title.includes(whole)) score += 14;
      else if (t.phrases.words.includes(whole)) score += 9;
      else if (t.phrases.text.includes(whole)) score += 3;
      out.push({ id: t.id, group: t.group, title: t.title, score, n, snippet: snippet(t.text, s.marked) });
    });
    return out.sort((a, b) => b.score - a.score || a.n - b.n);
  }

  /** A line of the text around the found words, cut into [text, marked] pieces. */
  function snippet(paragraphs, marked) {
    const found = (w) => tokens(w).some((t) => marked.has(t));
    let best = paragraphs[0] || "";
    let most = 0;
    for (const p of paragraphs) {
      const hits = new Set((p.match(/[\p{L}\p{N}’'-]+/gu) || []).filter(found).map((w) => stem(norm(w)))).size;
      if (hits > most) { most = hits; best = p; }
    }
    const words = [...best.matchAll(/[\p{L}\p{N}’'-]+/gu)];
    const first = words.find((w) => found(w[0]));
    let from = first ? Math.max(0, first.index - 40) : 0;
    if (from) from = best.indexOf(" ", from) + 1;
    let to = Math.min(best.length, from + 120);
    if (to < best.length) to = best.lastIndexOf(" ", to);
    const line = (from ? "… " : "") + best.slice(from, to) + (to < best.length ? " …" : "");
    return line.split(/([\p{L}\p{N}’'-]+)/u).map((piece, i) => [piece, i % 2 === 1 && found(piece)]).filter((p) => p[0]);
  }

  const api = { norm, tokens, distance, buildIndex, concepts, search };
  if (typeof module !== "undefined" && module.exports) module.exports = api;
  if (typeof document === "undefined") return;

  // ---- The page ----
  const data = JSON.parse(document.getElementById("data").textContent);
  const ui = data.ui;
  const index = buildIndex(data);
  const box = document.getElementById("q");
  const side = document.getElementById("topics");
  const results = document.getElementById("results");
  const said = document.getElementById("said");
  const main = document.getElementById("main");
  const lang = document.getElementById("lang");
  const articles = new Map([...main.querySelectorAll("article")].map((a) => [a.dataset.topic, a]));
  const first = articles.keys().next().value;
  let active = 0;
  let timer = 0;

  document.documentElement.classList.add("js");

  const version = new URLSearchParams(location.search).get("v");
  if (version && /^[\w.+-]{1,24}$/.test(version)) document.getElementById("version").textContent = "LightUsher " + version;

  const wanted = () => {
    const [id, anchor] = decodeURIComponent(location.hash.slice(1)).split("/");
    return articles.has(id) ? { id, anchor } : { id: first };
  };

  function show(focus) {
    const { id, anchor } = wanted();
    for (const [key, a] of articles) a.hidden = key !== id;
    for (const link of side.querySelectorAll("a")) {
      if (link.hash === "#" + id) link.setAttribute("aria-current", "page");
      else link.removeAttribute("aria-current");
    }
    markResults();
    const article = articles.get(id);
    document.title = article.querySelector("h1").textContent + " · " + ui.title;
    lang.href = lang.dataset.page + location.search + location.hash;
    const target = anchor && document.getElementById(id + "." + anchor);
    const narrow = matchMedia("(max-width: 640px)").matches;
    main.scrollTop = 0;
    if (target) target.scrollIntoView();
    else if (narrow && (focus || location.hash)) main.scrollIntoView();
    else if (narrow) scrollTo(0, 0);
    if (focus) article.querySelector("h1").focus({ preventScroll: true });
    const here = side.querySelector('[aria-current="page"]');
    // Only the list scrolls, never the page.
    if (here) {
      const list = here.closest("nav");
      const top = here.offsetTop;
      if (top < list.scrollTop || top + here.offsetHeight > list.scrollTop + list.clientHeight) list.scrollTop = top - list.clientHeight / 3;
    }
  }

  function go(hash) {
    if (location.hash === hash) show(true);
    else location.hash = hash;
  }

  function markResults() {
    const id = wanted().id;
    [...results.querySelectorAll("a")].forEach((a, i) => {
      a.classList.toggle("active", i === active);
      a.setAttribute("aria-selected", String(i === active));
      if (a.hash === "#" + id) a.setAttribute("aria-current", "page");
      else a.removeAttribute("aria-current");
    });
    const current = results.querySelectorAll("a")[active];
    if (current) box.setAttribute("aria-activedescendant", current.id);
    else box.removeAttribute("aria-activedescendant");
  }

  function el(name, text, cls) {
    const e = document.createElement(name);
    if (text) e.textContent = text;
    if (cls) e.className = cls;
    return e;
  }

  function type() {
    const q = box.value.trim();
    side.hidden = !!q;
    results.hidden = !q;
    box.setAttribute("aria-expanded", String(!!q));
    results.textContent = "";
    document.querySelector("nav").scrollTop = 0;
    if (matchMedia("(max-width: 640px)").matches) scrollTo(0, 0);
    active = 0;
    clearTimeout(timer);
    if (!q) { said.textContent = ""; markResults(); return; }
    const found = search(index, q).slice(0, 12);
    for (const [i, r] of found.entries()) {
      const a = el("a");
      a.href = "#" + r.id;
      a.id = "r" + i;
      a.setAttribute("role", "option");
      a.append(el("span", r.title, "title"), el("span", r.group, "group"));
      const line = el("span", "", "line");
      for (const [text, marked] of r.snippet) line.append(marked ? el("mark", text) : text);
      a.append(line);
      results.append(a);
    }
    if (!found.length) {
      results.append(el("p", ui.none));
      const a = el("a", ui.trouble);
      a.href = "#trouble";
      a.id = "r0";
      a.setAttribute("role", "option");
      results.append(a);
    }
    markResults();
    results.scrollTop = 0;
    timer = setTimeout(() => {
      said.textContent = found.length ? (found.length === 1 ? ui.one : ui.many.replace("{n}", found.length)) : ui.none;
    }, 400);
  }

  box.addEventListener("input", type);
  box.addEventListener("keydown", (e) => {
    const links = results.querySelectorAll("a");
    if ((e.key === "ArrowDown" || e.key === "ArrowUp") && links.length) {
      e.preventDefault();
      active = (active + (e.key === "ArrowDown" ? 1 : links.length - 1)) % links.length;
      markResults();
      links[active].scrollIntoView({ block: "nearest" });
    } else if (e.key === "Enter" && links[active]) {
      e.preventDefault();
      go(links[active].hash);
    } else if (e.key === "Escape") {
      e.preventDefault();
      box.value = "";
      type();
    }
  });
  results.addEventListener("click", (e) => {
    const a = e.target.closest("a");
    if (!a) return;
    e.preventDefault();
    active = [...results.querySelectorAll("a")].indexOf(a);
    go(a.hash);
  });
  addEventListener("keydown", (e) => {
    if ((e.metaKey || e.ctrlKey) && !e.altKey && e.key.toLowerCase() === "f") {
      e.preventDefault();
      box.focus();
      box.select();
    }
  });
  addEventListener("hashchange", () => {
    // Opened from elsewhere (the ? of a screen, a link in a text): the search is over.
    if (box.value && ![...results.querySelectorAll("a")].some((a) => a.hash === location.hash)) { box.value = ""; type(); }
    show(true);
  });
  show(false);
  box.focus({ preventScroll: true });
  if (box.value) type();
})();
