<script lang="ts">
  import { features } from "../features.svelte";
  import { tick, untrack } from "svelte";
  import type * as api from "../api";
  import type { Fixture, StageObject } from "../api";
  import DraftInput from "../DraftInput.svelte";
  import PresetEditor from "../PresetEditor.svelte";
  import Landing from "../Landing.svelte";
  import LandingPicture from "../LandingPicture.svelte";
  import { LEAST_SIZE, MOST_SIZE, USUAL_SIZE } from "../landing";
  import ViewSwitch from "../ViewSwitch.svelte";
  import LightsPicture, { looksOf, spaceOf, type Place } from "../LightsPicture.svelte";
  import { app, newId, numberOf, percent, putFader, typing } from "../app.svelte";
  import Inspector from "../Inspector.svelte";
  import { t, tn } from "../i18n.svelte";
  import { beside, moved, MOST_PLACES } from "../again";
  import { appearing, lay, layAll, onlyThere, restack, seenFrom } from "../views";
  import { between, lines, middle, mirrored, placed, resized, shifted, sized, together } from "../arrange";
  import { fade } from "svelte/transition";

  type Point = { x: number; y: number };
  type Drag =
    /** `whole`: the lights that were picked with all their copies before this box. */
    | { kind: "box"; from: Point; to: Point; keep: string[]; whole: Set<string> }
    /** `only`: what a press on one among several picks when it is let go without moving. */
    | { kind: "lights"; spots: Set<string>; from: Point; by: Point; only?: string[] }
    /** `alone`: with Option only the side that is pulled moves. */
    | { kind: "object" | "resize"; id: string; from: Point; by: Point; alone?: boolean };

  const show = $derived(app.seen);
  const looks = $derived(new Map(show.fixtures.map((f) => [f.id, looksOf(f)])));
  const sizes = $derived(new Map([...looks].map(([id, look]) => [id, spaceOf(look)])));
  /** One place where a light is drawn: 0 is the light itself, then its copies from 1. */
  const spotOf = (id: string, at: number) => `${at} ${id}`;
  const spotsOf = (f: Fixture) => [f, ...(f.copies ?? [])].map((_, at) => spotOf(f.id, at));
  /** Which places of the selected lights were picked. A selected light without one here is picked with all its places. */
  let spots = $state<string[]>([]);
  /** The places that are marked: while arranging just those picked, which move together. Otherwise lights are picked, not places. */
  const chosen = $derived.by(() => {
    const picked = new Set(arranging ? spots : []);
    return new Set(show.fixtures.filter((f) => app.selected.includes(f.id)).flatMap((f) => {
      const all = spotsOf(f), some = all.filter((spot) => picked.has(spot));
      if (some.length) return some;
      // Its copy was taken away: the last one there is now, never all of them.
      return arranging && spots.some((spot) => spot.endsWith(` ${f.id}`)) ? all.slice(-1) : all;
    }));
  });
  /** Picks these places, and with them their lights. */
  function pick(some: Iterable<string>) {
    spots = [...new Set(some)];
    app.selected = [...new Set(spots.map((spot) => spot.slice(spot.indexOf(" ") + 1)))];
  }
  /** Picks whole lights, each with all its places. */
  function pickLights(ids: string[]) {
    spots = [];
    app.selected = ids;
  }

  /** The lights as they are drawn, following a drag. Those selected on top. */
  const places = $derived.by(() => {
    const all = show.fixtures.flatMap((f): Place[] => {
      const look = { id: f.id, ...looks.get(f.id)! };
      return spotsOf(f).map((spot, i) => ({ ...placeAt(f, i), selected: chosen.has(spot), ...look }));
    });
    return [...all.filter((p) => !p.selected), ...all.filter((p) => p.selected)];
  });
  /** The light under the pointer: only its title says how bright it is. */
  let hovered = $state("");
  const level = (id: string) => percent(hovered === id ? (app.lights[id]?.brightness ?? 0) : 0);
  let arranging = $state(false);
  /** Saying where lights land, over the plan. */
  let landing = $state(false);
  let landed = $state<string[]>([]);
  let over = $state<Landing>();
  const spotsPicked = $derived(show.fixtures.filter((f) => f.lands && landed.includes(f.id)));
  /** How wide the picked spots are, in percent of the plan, following the slider. */
  let sizing = $state<number>();
  const spotSize = $derived(Math.round((sizing ?? (spotsPicked[0]?.lands?.size ?? USUAL_SIZE) * 200) * 10) / 10);
  let drag = $state<Drag>();
  const editingPreset = $derived(app.editingPreset !== null);
  let boxHeight = $state(0);
  let toolsHeight = $state(0);
  /** The selected lights' controls are under the plan: not while arranging, which needs all of it. They come and go only when
   *  the mouse is up, so that the plan never moves under a press or a box being drawn. */
  let adjusting = $state(false);
  $effect.pre(() => {
    if (!drag || arranging || landing || editingPreset) adjusting = !editingPreset && !arranging && !landing && show.fixtures.some((f) => app.selected.includes(f.id));
  });
  const docked = $derived(editingPreset || adjusting);
  /** The plan's height before the controls or preset edit mode took the bottom of the screen. */
  let fullHeight = $state(560);
  $effect(() => {
    if (!docked && boxHeight > 200) fullHeight = boxHeight;
  });
  /** Shows each light's description under its name. Remembered on this Mac. */
  let described = $state(localStorage.getItem("stage.descriptions") === "on");
  $effect(() => localStorage.setItem("stage.descriptions", described ? "on" : "off"));
  let picked = $state<string>();
  let groupName = $state<string>();
  let groupFader = $state(false);
  // A name that was begun belongs to the lights it was begun for.
  $effect(() => {
    if (app.selected.length < 2) groupName = undefined;
  });
  let plan: HTMLElement;

  const object = $derived(show.stage.find((o) => o.id === picked));
  /** Drawn in the other view only. */
  const elsewhere = $derived(arranging ? $state.snapshot(onlyThere(app.show, app.view)) : []);
  const within = (v: number, max = 1) => Math.min(max, Math.max(0, v));

  function point(e: PointerEvent): Point {
    const box = plan.getBoundingClientRect();
    return { x: (e.clientX - box.left) / box.width, y: (e.clientY - box.top) / box.height };
  }

  function begin(e: PointerEvent, next: Drag) {
    if (e.button !== 0) return;
    e.stopPropagation();
    settle();
    plan.setPointerCapture(e.pointerId);
    drag = next;
  }

  /** Arrow keys move what is selected by one step of the grid, with Shift by five. Presses in a row are one move, and one
   *  step for Undo. */
  let nudging: ReturnType<typeof setTimeout> | undefined;
  const ARROWS: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
  function nudge(e: KeyboardEvent) {
    if (e.metaKey && !e.altKey && !e.ctrlKey && !e.shiftKey && e.key.toLowerCase() === "d" && marked.length && !e.repeat && !typing() && !document.querySelector("dialog[open]")) {
      e.preventDefault();
      return void drawAgain();
    }
    const arrow = ARROWS[e.key];
    if (!arrow || !arranging || app.locked || e.metaKey || e.altKey || e.ctrlKey || typing() || document.querySelector("dialog[open]")) return;
    if (drag && !nudging) return;
    if (!drag && object) drag = { kind: "object", id: object.id, from: { x: 0, y: 0 }, by: { x: 0, y: 0 } };
    else if (!drag && app.selected.length) drag = { kind: "lights", spots: chosen, from: { x: 0, y: 0 }, by: { x: 0, y: 0 } };
    if (!drag || drag.kind === "box") return;
    e.preventDefault();
    const by = e.shiftKey ? 0.05 : 0.01;
    drag.by = inside(drag, { x: drag.by.x + arrow[0] * by, y: drag.by.y + arrow[1] * by });
    clearTimeout(nudging);
    nudging = setTimeout(settle, 500);
  }
  /** Keeps what the arrow keys moved. */
  function settle() {
    if (!nudging) return;
    clearTimeout(nudging);
    nudging = undefined;
    void drop();
  }
  $effect(() => settle);
  // The controls come up over the lower part of the plan: a light clicked there moves back into view.
  $effect(() => {
    if (!docked) return;
    const id = untrack(() => (app.selected.length === 1 ? app.selected[0] : undefined));
    if (id) void tick().then(() => plan?.querySelector(`[data-light="${CSS.escape(id)}"]`)?.scrollIntoView({ block: "nearest" }));
  });

  /** Where a light itself is drawn, with all that is known of that place in either view. */
  const ownPlace = (f: Fixture) => { const { x, y, high, depth } = f as Fixture & { depth?: number }; return { x, y, high, ...(depth === undefined ? {} : { depth }) }; };

  /** Where everything is in this view, also while it still slides there: drawing again goes by this. */
  const there = $derived(app.show && seenFrom(app.show, app.view));
  /** The picked drawings while arranging, each with its light. */
  const marked = $derived(arranging ? there.fixtures.flatMap((f) => [f, ...(f.copies ?? [])].flatMap((_, at) => (chosen.has(spotOf(f.id, at)) ? [{ id: f.id, ...(at ? f.copies![at - 1] : ownPlace(f)) }] : []))) : []);
  const placesOf = (f: Fixture) => 1 + (f.copies?.length ?? 0);
  const markedOf = $derived(show.fixtures.filter((f) => marked.some((p) => p.id === f.id)).map((f) => ({ places: placesOf(f), marked: marked.filter((p) => p.id === f.id).length })));

  /** Drawing again or taking away is on its way: a second quick press would do it to what was picked before (review 82). */
  let redrawing = false;
  async function redraw(change: (show: api.Show) => void, then: () => string[]) {
    redrawing = true;
    try {
      if (await app.editSeen(change)) pick(then());
    } finally {
      redrawing = false;
    }
  }

  /** The picked drawings once more, in the same arrangement. The new ones are picked, ready to be moved together. */
  function drawAgain(mirror = false) {
    settle();
    if (drag || redrawing || !marked.length || markedOf.some((f) => f.places + f.marked > MOST_PLACES)) return;
    const set = marked;
    const space = [...new Set(set.map((p) => p.id))].map((id) => sizes.get(id)!);
    const room = { x: Math.max(...space.map((s) => s.w)) / plan.clientWidth + 0.01, y: Math.max(...space.map((s) => s.h)) / plan.clientHeight + 0.05 };
    const by = beside(set, there.fixtures.flatMap((f) => [f, ...(f.copies ?? [])]), room);
    let made: string[] = [];
    void redraw((s) => {
      made = [];
      for (const p of set) {
        const f = s.fixtures.find((f) => f.id === p.id);
        if (!f) continue;
        // What the other view knows of it goes along: the new one hangs as far back, or as high.
        const { id: _, ...place } = p;
        f.copies = [...(f.copies ?? []), { ...place, ...(mirror ? { x: mirrored(p).x } : moved(p, by)) }];
        made.push(spotOf(f.id, f.copies.length));
      }
    }, () => made);
  }

  /** Takes the picked drawings away. Of a light with all of them picked one stays: it is still a light. */
  function removeDrawings() {
    settle();
    if (drag || redrawing) return;
    const gone = new Set(chosen);
    let left: string[] = [];
    void redraw((s) => {
      left = [];
      for (const f of s.fixtures) {
        const all = [ownPlace(f), ...(f.copies ?? [])];
        const stay = all.filter((_, at) => !gone.has(spotOf(f.id, at)));
        if (stay.length === all.length) continue;
        const [own, ...copies] = stay.length ? stay : all.slice(0, 1);
        Object.assign(f, { high: undefined }, own, { copies });
        left.push(spotOf(f.id, copies.length));
      }
    }, () => left);
  }

  let pressed = { spot: "", at: 0 };
  /** What a press picks while arranging: a copy only itself, so that 3 of a light's 25 move with 2 of another's; the light itself (the one
   *  with the description) brings all its copies, and pressed again it is on its own. */
  function touched(f: Fixture, at: number) {
    const all = spotsOf(f);
    return at || (chosen.size === all.length && all.every((spot) => chosen.has(spot))) ? [spotOf(f.id, at)] : all;
  }
  /** `at`: which of the light's places on the plan. A copy pressed twice quickly picks the whole light too. */
  function pressLight(e: PointerEvent, f: Fixture, at: number) {
    if (e.button !== 0) return e.stopPropagation();
    const add = e.shiftKey || e.metaKey;
    const spot = spotOf(f.id, at);
    // The plan takes the pointer for a drag, so the browser's own double-click never gets here.
    const twice = arranging && at > 0 && !add && pressed.spot === spot && e.timeStamp - pressed.at < 400;
    pressed = { spot, at: e.timeStamp };
    const only = touched(f, at);
    if (twice) pick(spotsOf(f));
    else if (add) more(f, at);
    else if (!arranging || !chosen.has(spot)) pick(only);
    picked = undefined;
    if (arranging && chosen.has(spot)) begin(e, { kind: "lights", spots: chosen, from: point(e), by: { x: 0, y: 0 }, only: add || twice ? undefined : only });
    else e.stopPropagation();
  }

  /** One more, or one less: a place while arranging, else a light. Let go of, also the light itself is only one place. */
  function more(f: Fixture, at: number) {
    const spot = spotOf(f.id, at);
    if (arranging) pick(chosen.has(spot) ? [...chosen].filter((s) => s !== spot) : [...chosen, ...(at ? [spot] : spotsOf(f))]);
    else pickLights(app.selected.includes(f.id) ? app.selected.filter((s) => s !== f.id) : [...app.selected, f.id]);
  }

  /** Chosen with Return or Space; with Shift or ⌘, one more. */
  function keySelect(e: MouseEvent, f: Fixture, at: number) {
    settle();
    picked = undefined;
    if (e.shiftKey || e.metaKey) more(f, at);
    else pick(touched(f, at));
  }

  function pressPlan(e: PointerEvent) {
    const keep = e.shiftKey || e.metaKey ? [...(arranging ? chosen : app.selected)] : [];
    const whole = new Set(show.fixtures.filter((f) => f.copies?.length && spotsOf(f).every((spot) => chosen.has(spot))).map((f) => f.id));
    if (!keep.length) pickLights([]);
    picked = undefined;
    begin(e, { kind: "box", from: point(e), to: point(e), keep, whole });
  }

  function pressObject(e: PointerEvent, id: string, kind: "object" | "resize") {
    if (!arranging) return;
    picked = id;
    app.selected = [];
    begin(e, { kind, id, from: point(e), by: { x: 0, y: 0 } });
  }

  function move(e: PointerEvent) {
    if (!drag) return;
    const to = point(e);
    if (drag.kind === "box") {
      drag.to = to;
      const [left, right] = [drag.from.x, to.x].sort((a, b) => a - b);
      const [top, bottom] = [drag.from.y, to.y].sort((a, b) => a - b);
      const within = (p: Point) => p.x >= left && p.x <= right && p.y >= top && p.y <= bottom;
      const places = (f: Fixture) => [f, ...(f.copies ?? [])];
      const { keep, whole } = drag;
      // The light itself in the box brings its copies too; in a box drawn again, only what is in it.
      const caught = (f: Fixture) => (within(f) && !whole.has(f.id) ? spotsOf(f) : places(f).flatMap((p, at) => (within(p) ? [spotOf(f.id, at)] : [])));
      if (arranging) pick([...keep, ...show.fixtures.flatMap(caught)]);
      else pickLights([...new Set([...keep, ...show.fixtures.filter((f) => places(f).some(within)).map((f) => f.id)])]);
    } else {
      if (drag.kind === "resize") drag.alone = e.altKey;
      drag.by = inside(drag, { x: to.x - drag.from.x, y: to.y - drag.from.y });
    }
  }

  const placesIn = (spots: Set<string>) => show.fixtures.flatMap((f) => [f, ...(f.copies ?? [])].filter((_, at) => spots.has(spotOf(f.id, at))));
  /** Lights keep their distances and stop together at the plan's edge. */
  const inside = (d: Drag, by: Point): Point => (d.kind === "lights" ? together(placesIn(d.spots), by) : by);

  /** What the thing being moved is in line with: the middle of the plan before anything else. */
  const inLine = $derived.by(() => {
    if (!arranging || !drag || drag.kind === "box" || !(drag.by.x || drag.by.y)) return {};
    const d = drag, boxes = show.stage.filter((o) => !("id" in d) || o.id !== d.id).map(middle);
    if (d.kind === "lights") {
      const of = placesIn(d.spots).map((p) => ({ x: p.x + d.by.x, y: p.y + d.by.y }));
      return of.length ? lines(between(of), [...boxes, ...show.fixtures.flatMap((f) => [f, ...(f.copies ?? [])].filter((_, at) => !d.spots.has(spotOf(f.id, at))))]) : {};
    }
    const o = show.stage.find((o) => o.id === d.id);
    return o ? lines(middle(objectAt(o)), boxes) : {};
  });

  /** Puts what is picked in the middle, left to right or up and down. */
  function centre(down: boolean) {
    settle();
    if (drag) return;
    if (object) return editObject(object.id, (o) => { const at = middle(o); return placed(o, down ? { x: at.x, y: 0.5 } : { x: 0.5, y: at.y }); });
    const spots = new Set(chosen), of = placesIn(spots);
    if (!of.length) return;
    const mid = between(of), by = down ? { x: 0, y: 0.5 - mid.y } : { x: 0.5 - mid.x, y: 0 };
    drag = { kind: "lights", spots, from: { x: 0, y: 0 }, by };
    void drop();
  }
  async function mirrorObject(o: StageObject) {
    const id = newId(o.label);
    if (await app.editSeen((s) => { const own = s.stage.find((x) => x.id === o.id); if (own) lay(s.stage, { ...mirrored(own), id }); })) picked = id;
  }

  async function drop() {
    const done = drag;
    const still = done?.kind === "lights" && Math.abs(done.by.x) < 0.005 && Math.abs(done.by.y) < 0.005;
    if (still) {
      if (done.only) pick(done.only);
    } else if (done && done.kind !== "box" && (done.by.x || done.by.y)) {
      await app.editSeen((s) => {
        for (const f of done.kind === "lights" ? s.fixtures : []) {
          const [own, ...copies] = [f, ...(f.copies ?? [])].map((_, at) => placeAt(f, at, done));
          Object.assign(f, own, f.copies ? { copies: copies.map((c, i) => ({ ...f.copies![i], ...c })) } : {});
        }
        for (const o of s.stage) if (done.kind !== "lights" && o.id === done.id) Object.assign(o, objectAt(o, done));
      });
    }
    // Not one begun meanwhile.
    if (drag === done) drag = undefined;
  }

  /** Where a light is drawn (`at`: which of its places), following the drag when that place is being moved. */
  function placeAt(f: Fixture, at: number, d = drag): Point {
    const { x, y } = at ? (f.copies?.[at - 1] ?? f) : f;
    if (d?.kind !== "lights" || !d.spots.has(spotOf(f.id, at))) return { x, y };
    const clean = (v: number) => Math.round(within(v) * 1e5) / 1e5;
    return { x: clean(x + d.by.x), y: clean(y + d.by.y) };
  }

  function objectAt(o: StageObject, d = drag) {
    const box = { x: o.x, y: o.y, width: o.width, height: o.height };
    if (!d || !("id" in d) || d.id !== o.id) return box;
    return d.kind === "resize" ? resized(box, d.by, d.alone) : shifted(box, d.by);
  }

  async function addObject(label: string, width: number, height: number) {
    const id = newId(label);
    await app.editSeen((s) => lay(s.stage, { id, label, x: 0.5 - width / 2, y: 0.5 - height / 2, width, height }));
    picked = id;
  }

  /** Over or under the next drawing that it overlaps, in this view. */
  const order = (id: string, up: boolean) => app.editSeen((s) => (s.stage = restack(s.stage, id, up)));

  async function saveGroup() {
    const name = groupName?.trim();
    if (!name) return;
    const id = newId(name);
    const made = await app.editSeen((s) => {
      s.groups.push({ id, name, fixtures: [...app.selected] });
      if (groupFader) putFader(s, id, true);
    });
    if (made) [groupName, groupFader] = [undefined, false];
  }

  const sameLights = (ids: string[]) => ids.length > 0 && ids.length === app.selected.length && ids.every((id) => app.selected.includes(id));
  function editObject(id: string, change: (o: StageObject) => Partial<StageObject>) {
    app.editSeen((s) => {
      const o = s.stage.find((x) => x.id === id);
      if (o) Object.assign(o, change(o));
    });
  }
</script>

<svelte:window onkeydown={nudge} />

<!-- Never in the top row: it comes and goes with the selection, and a row that wraps would push the plan away from under the pointer. -->
{#snippet grouping()}
      {#if groupName !== undefined}
        <form class="row" onsubmit={(e) => { e.preventDefault(); saveGroup(); }}>
          <!-- svelte-ignore a11y_autofocus -->
          <input autofocus placeholder={t("stage.groupName")} bind:value={groupName} onkeydown={(e) => e.key === "Escape" && (groupName = undefined)} />
          <label class="row small" title={t("live.faderHint")}><input type="checkbox" bind:checked={groupFader} /> {t("stage.groupFader")}</label>
          <button class="primary" disabled={!groupName.trim()}>{t("stage.save")}</button>
        </form>
      {:else if app.selected.length > 1 && !show.groups.some((g) => sameLights(g.fixtures))}
        <button class="quiet" onclick={() => ([groupName, groupFader] = ["", false])}>{t("stage.groupThese", { count: app.selected.length })}</button>
      {:else if app.selected.length === 1 && !show.groups.some((g) => sameLights(g.fixtures))}
        <!-- The speaker's light may be a single one. -->
        <button class="quiet" title={t("live.faderHint")} onclick={() => ([groupName, groupFader] = [show.fixtures.find((f) => f.id === app.selected[0])?.name ?? "", true])}>+ {t("stage.groupFader")}</button>
      {/if}
{/snippet}

<!-- Where the picked drawing is and how big, in numbers. In the column beside the plan: there it moves nothing. -->
{#snippet shape()}
  {#if object}
    {const box = $derived(objectAt(object))}
    {const mid = $derived(middle(box))}
    {const percent = (v: number) => Math.round(v * 1000) / 10}
    {const typed = (text: string, now: number) => (text.trim() && Number.isFinite(Number(text)) ? Number(text) / 100 : now)}
    <div class="shape">
      <b>{object.label}</b>
      <label>{t("stage.width")} <span><DraftInput type="number" min="2" max="100" step="any" owner={object.id} value={percent(box.width)}
        save={(id, text) => editObject(id, (o) => sized(o, { width: typed(text, o.width) }))} /> %</span></label>
      <label>{t("stage.depth")} <span><DraftInput type="number" min="2" max="100" step="any" owner={object.id} value={percent(box.height)}
        save={(id, text) => editObject(id, (o) => sized(o, { height: typed(text, o.height) }))} /> %</span></label>
      <label title={t("stage.placeHint")}>{t("stage.across")} <span><DraftInput type="number" min="-50" max="50" step="any" owner={object.id} value={percent(mid.x - 0.5)}
        save={(id, text) => editObject(id, (o) => placed(o, { x: 0.5 + typed(text, middle(o).x - 0.5), y: middle(o).y }))} /> %</span></label>
      <label title={t("stage.placeHint")}>{t("stage.down")} <span><DraftInput type="number" min="-50" max="50" step="any" owner={object.id} value={percent(mid.y - 0.5)}
        save={(id, text) => editObject(id, (o) => placed(o, { x: middle(o).x, y: 0.5 + typed(text, middle(o).y - 0.5) }))} /> %</span></label>
      <p class="muted small">{t("stage.placeHint")} {t("stage.resizeHint")}</p>
      <div class="row">
        <button disabled={mid.x === 0.5} onclick={() => centre(false)}>{t("stage.centre")}</button>
        <button disabled={mid.y === 0.5} onclick={() => centre(true)}>{t("stage.centreDown")}</button>
        <button title={t("stage.mirrorHint")} disabled={mid.x === 0.5} onclick={() => object && mirrorObject(object)}>{t("stage.mirror")}</button>
      </div>
    </div>
  {/if}
{/snippet}

<div class="layout">
  <div class="left">
    <div class="row">
      <button aria-pressed={sameLights(show.fixtures.map((f) => f.id))} class={{ on: sameLights(show.fixtures.map((f) => f.id)) }} onclick={() => pickLights(show.fixtures.map((f) => f.id))}>{t("stage.all")}</button>
      {#each show.groups as g (g.id)}
        <span class="chip">
          <button aria-pressed={sameLights(g.fixtures)} class={{ on: sameLights(g.fixtures) }} onclick={() => pickLights([...g.fixtures])}>{g.name}</button>
          {#if arranging}<button class="quiet delete" aria-label={t("stage.deleteGroup", { name: g.name })} onclick={() => app.editSeen((s) => (s.groups = s.groups.filter((x) => x.id !== g.id)))}>✕</button>{/if}
        </span>
      {/each}
      <span class="tools">
      {#if show.fixtures.some((f) => f.description)}
        <button class={{ on: described }} aria-pressed={described} title={t("stage.descriptionsTitle")} onclick={() => (described = !described)}>{t("stage.descriptions")}</button>
      {/if}
      {#if !app.offStage}<button title={t("offStage.openHint")} disabled={!show.fixtures.length} onclick={() => app.prepare({ do: "start", scene: null })}>{t("offStage.open")}</button>{/if}
      <ViewSwitch disabled={landing} before={settle} />
      <button title={t("check.openHint")} disabled={!show.fixtures.length} onclick={() => (app.showCheck = true)}>{t("check.open")}</button>
      <button class={{ on: arranging }} aria-pressed={arranging} onclick={() => { settle(); arranging = !arranging; landing = false; if (arranging) app.editingPreset = null; }}>{arranging ? t("stage.doneArranging") : t("stage.arrange")}</button>
      <button class={{ on: landing }} aria-pressed={landing} title={t("landing.openHint")} disabled={!landing && (!show.fixtures.length || app.locked || app.view === "front")}
        onclick={() => { settle(); landing = !landing; arranging = false; landed = []; if (landing) { app.editingPreset = null; pickLights([]); } }}>{t(landing ? "landing.done" : "landing.open")}</button>
      <!-- Opens with none picked: picking one puts it on its lights, which is for the person to decide. -->
      {#if features.on("presets")}
      <button class={{ on: editingPreset }} aria-pressed={editingPreset} title={t("stage.editPresetsHint")} disabled={!editingPreset && !show.presets.length}
        onclick={() => { settle(); arranging = false; landing = false; app.editingPreset = editingPreset ? null : ""; }}>{editingPreset ? t("stage.donePresets") : t("stage.editPresets")}</button>
      {/if}
      </span>
    </div>

    {#if app.offStage}
      <div class="row aside" role="status">
        <b>{t("offStage.title")}</b><span class="grow">{t("offStage.says")}</span>
        <select aria-label={t("offStage.from")} value="" onchange={(e) => { const from = e.currentTarget.value; e.currentTarget.value = ""; void app.prepare({ do: "start", scene: from === "now" ? null : from.slice(6) }); }}>
          <option value="" disabled>{t("offStage.from")}</option>
          <option value="now">{t("offStage.now")}</option>
          {#each show.scenes as s (s.id)}<option value={`scene ${s.id}`}>{s.name}</option>{/each}
        </select>
        <button title={t("offStage.putHint")} onclick={() => app.prepare({ do: "put" })}>{t("offStage.put")}</button>
        <button title={t("offStage.closeHint")} onclick={() => app.prepare({ do: "close" })}>{t("offStage.close")}</button>
      </div>
    {/if}

    <div class="planbox" bind:clientHeight={boxHeight}>
    <div class={["plan", { arranging, offstage: app.offStage }]} bind:this={plan} role="application" aria-label={t("stage.plan")} style:height={docked ? `${fullHeight}px` : null}
      onpointerdown={pressPlan} onpointermove={move} onpointerup={drop} onpointercancel={() => (drag = undefined)}>
      {#if arranging || landing}
        <!-- Drawn, not a background: one made of tiles need not have a line exactly in the middle. -->
        <svg class="grid" aria-hidden="true" preserveAspectRatio="none" viewBox="0 0 100 100">
          {#each Array.from({ length: 19 }, (_, i) => (i + 1) * 5) as at (at)}
            <path class={{ middle: at === 50, strong: at % 10 === 0 }} d="M{at} 0V100M0 {at}H100" />
          {/each}
          {#if inLine.x !== undefined}<path class="line" d="M{inLine.x * 100} 0V100" />{/if}
          {#if inLine.y !== undefined}<path class="line" d="M0 {inLine.y * 100}H100" />{/if}
        </svg>
      {/if}
      {#if app.view === "front"}<span class="floor">{t("stage.floor")}</span>{/if}
      {#each show.stage as o (o.id)}
        {const at = $derived(objectAt(o))}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex (a button while arranging) -->
        <div class={["object", { picked: picked === o.id }]} in:fade={appearing()} role={arranging ? "button" : "presentation"} tabindex={arranging ? 0 : undefined} aria-pressed={arranging ? picked === o.id : undefined}
          onkeydown={(e) => { if (arranging && e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); settle(); picked = o.id; app.selected = []; } }} style:left="{at.x * 100}%" style:top="{at.y * 100}%" style:width="{at.width * 100}%" style:height="{at.height * 100}%"
          onpointerdown={(e) => pressObject(e, o.id, "object")}>
          <span>{o.label}</span>
          {#if arranging}<i role="presentation" onpointerdown={(e) => pressObject(e, o.id, "resize")}></i>{/if}
        </div>
      {/each}
      {#if app.view === "above"}<LandingPicture lights={app.offStage ?? undefined} />{/if}
      <LightsPicture {places} outline="#5b626c" glow={{ reach: 12, strength: 0.85 }} lights={app.offStage ?? undefined} />
      {#each show.fixtures as f (f.id)}
        {const at = $derived(placeAt(f, 0))}
        {const box = $derived(sizes.get(f.id)!)}
        <button data-light={f.id} class={["light", { selected: chosen.has(spotOf(f.id, 0)) }]} aria-pressed={chosen.has(spotOf(f.id, 0))} style:left="{at.x * 100}%" style:top="{at.y * 100}%"
          style:--w="{box.w}px" style:--h="{box.h}px" title={f.description ? t("stage.lightTitleWithDescription", { name: f.name, description: f.description, level: level(f.id) }) : t("stage.lightTitle", { name: f.name, level: level(f.id) })}
          onpointerenter={() => (hovered = f.id)}
          onpointerdown={(e) => pressLight(e, f, 0)}
          onclick={(e) => e.detail === 0 && keySelect(e, f, 0)}>
          <span class="symbol"></span><span class="caption"><span class="name">{f.name}</span>{#if described && f.description}<small>{f.description}</small>{/if}</span>
        </button>
        <!-- The same light drawn again elsewhere: one light, so selecting any copy selects all of them, except while arranging. -->
        {#each f.copies ?? [] as _, i (i)}
          {const place = $derived(placeAt(f, i + 1))}
          <button class={["light", "copy", { selected: chosen.has(spotOf(f.id, i + 1)) }]} aria-pressed={chosen.has(spotOf(f.id, i + 1))} style:left="{place.x * 100}%" style:top="{place.y * 100}%"
            style:--w="{box.w}px" style:--h="{box.h}px" title={t("stage.copyTitle", { name: f.name, level: level(f.id) })}
            onpointerenter={() => (hovered = f.id)}
            onpointerdown={(e) => pressLight(e, f, i + 1)}
            onclick={(e) => e.detail === 0 && keySelect(e, f, i + 1)}>
            <span class="symbol"></span><span class="caption"><span class="name">{f.name}</span></span>
          </button>
        {/each}
      {/each}
      {#if drag?.kind === "box"}
        <div class="box" style:left={`${Math.min(drag.from.x, drag.to.x) * 100}%`} style:top={`${Math.min(drag.from.y, drag.to.y) * 100}%`}
          style:width={`${Math.abs(drag.to.x - drag.from.x) * 100}%`} style:height={`${Math.abs(drag.to.y - drag.from.y) * 100}%`}></div>
      {/if}
      {#if !show.fixtures.length}<p class="empty">{t("stage.empty")}</p>{/if}
      {#if landing}<Landing bind:this={over} bind:picked={landed} />{/if}
    </div>
    </div>
    {#if editingPreset}<PresetEditor />{:else if adjusting}<Inspector under extra={grouping} />{/if}

    {#if landing}
      <div class="row">
        <span class="muted hint">{t("landing.hint")}</span>
        <!-- Always there: a row more or less would move the plan under the pointer. -->
        <label class="size muted">{t("landing.size")} <input type="range" min={LEAST_SIZE * 200} max="60" step="1" disabled={!spotsPicked.length} value={spotSize} oninput={(e) => (sizing = e.currentTarget.valueAsNumber)} onchange={(e) => { sizing = undefined; over?.resize(e.currentTarget.valueAsNumber / 200); }} />
          <input type="number" min={LEAST_SIZE * 200} max={MOST_SIZE * 200} step="any" aria-label={t("landing.sizeNumber")} title={t("landing.sizeNumber")} disabled={!spotsPicked.length} value={spotsPicked.length ? spotSize : ""}
            onchange={(e) => { if (e.currentTarget.valueAsNumber > 0) over?.resize(e.currentTarget.valueAsNumber / 200); else e.currentTarget.value = String(spotSize); }} /> %</label>
        <button class="delete" disabled={!spotsPicked.length} onclick={() => over?.takeAway()}>{tn("landing.takeAway", spotsPicked.length || 1)}</button>
      </div>
    {/if}

    {#if arranging}
      <!-- As high with a drawing picked as without: else the plan would jump under the pointer that picks it. -->
      <div class="row" bind:clientHeight={null, (h) => { if (!object && h) toolsHeight = h; }} style:min-height={object ? `${toolsHeight}px` : null}>
        {#if object}
          <DraftInput aria-label={t("stage.label")} owner={object.id} value={object.label} save={(id, label) => editObject(id, () => ({ label }))} />
          <button title={t("stage.forwardHint")} disabled={restack(show.stage, object.id, true) === show.stage} onclick={() => order(object.id, true)}>{t("stage.forward")}</button>
          <button title={t("stage.backwardHint")} disabled={restack(show.stage, object.id, false) === show.stage} onclick={() => order(object.id, false)}>{t("stage.backward")}</button>
          <button class="delete" onclick={() => app.editSeen((s) => (s.stage = s.stage.filter((o) => o.id !== picked)))}>{t("stage.delete")}</button>
        {:else}
          <span class="muted hint">{t(app.view === "front" ? "stage.dragHintFront" : "stage.dragHint")}</span>
          <button onclick={() => addObject(t("stage.platform"), 0.6, app.view === "front" ? 0.05 : 0.35)}>{t("stage.platform")}</button>
          <button onclick={() => addObject(t("stage.screen"), 0.25, 0.05)}>{t("stage.screen")}</button>
          <button onclick={() => addObject(t("stage.pulpit"), 0.06, 0.08)}>{t("stage.pulpit")}</button>
          <button onclick={() => addObject(t("stage.seating"), 0.35, 0.25)}>{t("stage.seating")}</button>
          {#if elsewhere.length}<button title={t("stage.bringOverHint")} onclick={() => app.editSeen((s) => layAll(s.stage, elsewhere))}>{tn("stage.bringOver", elsewhere.length)}</button>{/if}
          <!-- Last, where it fits beside the others: a row more or less would move the plan under the pointer. -->
          {@render grouping()}
        {/if}
      </div>
    {/if}
  </div>
  <Inspector {arranging} extra={arranging && object ? shape : undefined} drawings={marked.length ? { count: marked.length, removable: markedOf.reduce((sum, f) => sum + Math.min(f.marked, f.places - 1), 0),
    full: markedOf.some((f) => f.places + f.marked > MOST_PLACES), again: () => drawAgain(), remove: removeDrawings,
    mirror: between(marked).x === 0.5 ? undefined : () => drawAgain(true), centre } : undefined} />
</div>

<style>
  .layout { display: grid; grid-template-columns: 1fr 290px; gap: var(--sp-5); min-height: 0; }
  .left { display: flex; flex-direction: column; gap: 10px; min-height: 0; min-width: 0; }
  .hint { flex-basis: 100%; }
  .floor { position: absolute; inset: auto 0 0; padding: 1px 8px; border-top: 2px solid #454b54; color: #8c939c; font-size: 11px; pointer-events: none; }
  .size { display: flex; align-items: center; gap: 8px; }
  .chip { display: inline-flex; }
  .tools { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: inherit; margin-left: auto; }
  .left :global(input[type="number"]) { width: 60px; }
  /* While a preset is edited or lights are adjusted below it, the plan keeps its size and scrolls. */
  .planbox { flex: 1; min-height: 0; overflow-y: auto; border-radius: 9px; }
  .plan { position: relative; height: 100%; min-height: 0; border: 1px solid var(--line); border-radius: 9px; background: var(--stage-bg); overflow: hidden; touch-action: none; }
  /* Never to be taken for the stage as it is. */
  .offstage { outline: 2px dashed var(--accent); outline-offset: -2px; }
  .aside { padding: 8px 10px; border: 1px solid var(--accent); border-radius: 8px; background: color-mix(in srgb, var(--accent) 10%, transparent); }
  .aside b { color: var(--accent); }
  .aside select { max-width: 200px; }
  .arranging { border-color: var(--accent); }
  .grid { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  .grid path { fill: none; stroke: #ffffff0d; stroke-width: 1px; vector-effect: non-scaling-stroke; }
  .grid .strong { stroke: #ffffff17; }
  .grid .middle { stroke: #8fa3bd99; }
  .grid .line { stroke: var(--accent); stroke-width: 1.5px; }
  .shape { display: grid; gap: 6px; }
  .shape label { display: flex; align-items: center; justify-content: space-between; color: var(--muted); }
  .shape :global(input) { width: 70px; }
  .object { position: absolute; border: 1px solid #454b54; border-radius: 5px; background: #23272c99; color: #8c939c; font-size: 12px; display: grid; place-items: end center; padding: 4px; }
  .arranging .object { cursor: move; }
  .picked { border-color: var(--accent); }
  .object i { position: absolute; right: 0; bottom: 0; width: 14px; height: 14px; cursor: nwse-resize; border: solid var(--accent); border-width: 0 3px 3px 0; border-radius: 0 0 4px; }
  /* No size of its own: the margin keeps the whole drawing and its name in view when it is scrolled to. */
  .light { scroll-margin: 50px; position: absolute; width: 0; height: 0; min-height: 0; padding: 0; border: 0; background: none; overflow: visible; outline: none; }
  .light:hover:not(:disabled) { background: none; }
  /* Where the light is drawn (by LightsPicture, below it): to press it, and for the keyboard's outline. */
  .symbol { position: absolute; left: 0; top: 0; display: block; width: var(--w); height: var(--h); translate: -50% -50%; }
  .light:focus-visible .symbol { outline: 2px solid #fff; outline-offset: 3px; border-radius: 4px; }
  /* A bounded two-line caption avoids the overlapping description paragraphs in dense rigs.
     Inspecting a fixture reveals its complete text without moving the fixture itself. */
  .caption { position: absolute; top: calc(var(--h) / 2 + 2px); left: 0; transform: translateX(-50%); width: max-content;
    max-width: 64px; padding: 0 3px; text-align: center; border-radius: 4px; background: #10151ce8; }
  .light .name { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 11px; line-height: 13px; color: #e0e5ec; }
  .light small { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; pointer-events: none;
    overflow: hidden; overflow-wrap: anywhere; font-size: 9.5px; line-height: 11px; color: var(--muted); }
  .light.selected { z-index: 2; }
  .light:hover, .light:focus-visible { z-index: 4; }
  .light:hover .caption, .light:focus-visible .caption { width: max-content; max-width: 180px; padding: 4px 7px; background: #171d27; box-shadow: 0 0 0 1px #657185, 0 3px 12px #0008; }
  .light:hover .name, .light:focus-visible .name,
  .light:hover small, .light:focus-visible small { white-space: normal; overflow-wrap: anywhere; -webkit-line-clamp: unset; line-clamp: unset; }
  .box { position: absolute; border: 1px solid var(--accent); background: #ffb84d22; pointer-events: none; }
  .plan .empty { position: absolute; inset: 40% 0 auto; pointer-events: none; }
</style>
