<script lang="ts">
  import { tick, untrack } from "svelte";
  import type { Fixture, StageObject } from "../api";
  import DraftInput from "../DraftInput.svelte";
  import PresetEditor from "../PresetEditor.svelte";
  import LightsPicture, { looksOf, spaceOf, type Place } from "../LightsPicture.svelte";
  import { app, newId, numberOf, percent, putFader, typing } from "../app.svelte";
  import Inspector from "../Inspector.svelte";
  import { t } from "../i18n.svelte";

  type Point = { x: number; y: number };
  type Drag =
    | { kind: "box"; from: Point; to: Point; keep: string[] }
    | { kind: "lights"; ids: string[]; from: Point; by: Point; copy?: { id: string; index: number }; group?: boolean }
    | { kind: "object" | "resize"; id: string; from: Point; by: Point };

  const show = $derived(app.show);
  const looks = $derived(new Map(show.fixtures.map((f) => [f.id, looksOf(f)])));
  const sizes = $derived(new Map([...looks].map(([id, look]) => [id, spaceOf(look)])));
  /** The lights as they are drawn, following a drag. Those selected on top. */
  const places = $derived.by(() => {
    const all = show.fixtures.flatMap((f): Place[] => {
      const look = { id: f.id, selected: app.selected.includes(f.id), ...looks.get(f.id)! };
      return [lightAt(f), ...(f.copies ?? []).map((_, i) => copyAt(f, i))].map(({ x, y }) => ({ x, y, ...look }));
    });
    return [...all.filter((p) => !p.selected), ...all.filter((p) => p.selected)];
  });
  /** The light under the pointer: only its title says how bright it is. */
  let hovered = $state("");
  const level = (id: string) => percent(hovered === id ? (app.lights[id]?.brightness ?? 0) : 0);
  let arranging = $state(false);
  let drag = $state<Drag>();
  const editingPreset = $derived(app.editingPreset !== null);
  let boxHeight = $state(0);
  /** The selected lights' controls are under the plan: not while arranging, which needs all of it. They come and go only when
   *  the mouse is up, so that the plan never moves under a press or a box being drawn. */
  let adjusting = $state(false);
  $effect.pre(() => {
    if (!drag || arranging || editingPreset) adjusting = !editingPreset && !arranging && show.fixtures.some((f) => app.selected.includes(f.id));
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
  const within = (v: number, max = 1) => Math.min(max, Math.max(0, v));
  const snap = (v: number) => Math.round(v * 100) / 100;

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
    const arrow = ARROWS[e.key];
    if (!arrow || !arranging || app.locked || e.metaKey || e.altKey || e.ctrlKey || typing() || document.querySelector("dialog[open]")) return;
    if (drag && !nudging) return;
    if (!drag && object) drag = { kind: "object", id: object.id, from: { x: 0, y: 0 }, by: { x: 0, y: 0 } };
    else if (!drag && app.selected.length) drag = { kind: "lights", ids: [...app.selected], from: { x: 0, y: 0 }, by: { x: 0, y: 0 }, group: together || app.selected.length > 1 };
    if (!drag || drag.kind === "box") return;
    e.preventDefault();
    const by = e.shiftKey ? 0.05 : 0.01;
    drag.by = { x: drag.by.x + arrow[0] * by, y: drag.by.y + arrow[1] * by };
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

  /** Lights picked several at a time (a box, Shift, All or a group): dragging any of them moves them all, with every
   *  copy of each. A light picked with a plain click: dragging moves just the light or copy under the pointer. */
  let together = $state(false);

  /** `copy`: one of the light's extra places on the plan. */
  function pressLight(e: PointerEvent, id: string, copy?: number) {
    const add = e.shiftKey || e.metaKey;
    const already = app.selected.includes(id);
    if (add) (app.selected = already ? app.selected.filter((s) => s !== id) : [...app.selected, id]), (together = true);
    else if (!arranging || !already) (app.selected = [id]), (together = false);
    picked = undefined;
    const group = together && app.selected.includes(id);
    if (arranging) begin(e, { kind: "lights", ids: [...app.selected], from: point(e), by: { x: 0, y: 0 }, group, copy: group || copy === undefined ? undefined : { id, index: copy } });
    else e.stopPropagation();
  }

  /** Chosen with Return or Space; with Shift or ⌘, one more. */
  function keySelect(e: MouseEvent, id: string) {
    settle();
    picked = undefined;
    const more = e.shiftKey || e.metaKey;
    app.selected = !more ? [id] : app.selected.includes(id) ? app.selected.filter((x) => x !== id) : [...app.selected, id];
    together = more;
  }

  function pressPlan(e: PointerEvent) {
    const keep = e.shiftKey || e.metaKey ? [...app.selected] : [];
    app.selected = keep;
    together = true;
    picked = undefined;
    begin(e, { kind: "box", from: point(e), to: point(e), keep });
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
      const inside = show.fixtures.filter((f) => within(f) || (f.copies ?? []).some(within)).map((f) => f.id);
      app.selected = [...new Set([...drag.keep, ...inside])];
    } else drag.by = { x: to.x - drag.from.x, y: to.y - drag.from.y };
  }

  async function drop() {
    const done = drag;
    if (done && done.kind !== "box" && (done.by.x || done.by.y)) {
      await app.edit((s) => {
        if (done.kind === "lights" && done.copy) {
          const copy = done.copy;
          const f = s.fixtures.find((x) => x.id === copy.id);
          if (f?.copies?.[copy.index]) f.copies[copy.index] = copyAt(f, copy.index, done);
        } else
          for (const f of s.fixtures) {
            if (done.kind !== "lights" || !done.ids.includes(f.id)) continue;
            const copies = done.group ? (f.copies ?? []).map((_, i) => copyAt(f, i, done)) : f.copies;
            Object.assign(f, lightAt(f, done), copies ? { copies } : {});
          }
        for (const o of s.stage) if (done.kind !== "lights" && o.id === done.id) Object.assign(o, objectAt(o, done));
      });
    }
    // Not one begun meanwhile.
    if (drag === done) drag = undefined;
  }

  function lightAt(f: Point & { id: string }, d = drag): Point {
    if (d?.kind !== "lights" || d.copy || !d.ids.includes(f.id)) return { x: f.x, y: f.y };
    return { x: snap(within(f.x + d.by.x)), y: snap(within(f.y + d.by.y)) };
  }

  /** Where a light's extra place is drawn, following the drag when that copy is the one being moved. */
  function copyAt(f: Fixture, index: number, d = drag): Point {
    const at = f.copies?.[index] ?? { x: f.x, y: f.y };
    const moving = d?.kind === "lights" && (d.group ? d.ids.includes(f.id) : d.copy?.id === f.id && d.copy.index === index);
    if (!moving || d?.kind !== "lights") return { x: at.x, y: at.y };
    return { x: snap(within(at.x + d.by.x)), y: snap(within(at.y + d.by.y)) };
  }

  function objectAt(o: StageObject, d = drag) {
    const { x, y, width, height } = o;
    if (!d || !("id" in d) || d.id !== o.id) return { x, y, width, height };
    if (d.kind === "resize") return { x, y, width: snap(within(width + d.by.x, 1 - x)) || 0.02, height: snap(within(height + d.by.y, 1 - y)) || 0.02 };
    return { x: snap(within(x + d.by.x, 1 - width)), y: snap(within(y + d.by.y, 1 - height)), width, height };
  }

  async function addObject(label: string, width: number, height: number) {
    const id = newId(label);
    await app.edit((s) => s.stage.push({ id, label, x: 0.5 - width / 2, y: 0.5 - height / 2, width, height }));
    picked = id;
  }

  async function saveGroup() {
    const name = groupName?.trim();
    if (!name) return;
    const id = newId(name);
    const made = await app.edit((s) => {
      s.groups.push({ id, name, fixtures: [...app.selected] });
      if (groupFader) putFader(s, id, true);
    });
    if (made) [groupName, groupFader] = [undefined, false];
  }

  const sameLights = (ids: string[]) => ids.length > 0 && ids.length === app.selected.length && ids.every((id) => app.selected.includes(id));
  function editObject(id: string, change: (o: StageObject) => Partial<StageObject>) {
    app.edit((s) => {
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

<div class="layout">
  <div class="left">
    <div class="row">
      <button aria-pressed={sameLights(show.fixtures.map((f) => f.id))} class={{ on: sameLights(show.fixtures.map((f) => f.id)) }} onclick={() => ((app.selected = show.fixtures.map((f) => f.id)), (together = true))}>{t("stage.all")}</button>
      {#each show.groups as g (g.id)}
        <span class="chip">
          <button aria-pressed={sameLights(g.fixtures)} class={{ on: sameLights(g.fixtures) }} onclick={() => ((app.selected = [...g.fixtures]), (together = true))}>{g.name}</button>
          {#if arranging}<button class="quiet delete" aria-label={t("stage.deleteGroup", { name: g.name })} onclick={() => app.edit((s) => (s.groups = s.groups.filter((x) => x.id !== g.id)))}>✕</button>{/if}
        </span>
      {/each}
      <span class="tools">
      {#if show.fixtures.some((f) => f.description)}
        <button class={{ on: described }} aria-pressed={described} title={t("stage.descriptionsTitle")} onclick={() => (described = !described)}>{t("stage.descriptions")}</button>
      {/if}
      {#if !app.offStage}<button title={t("offStage.openHint")} disabled={!show.fixtures.length} onclick={() => app.prepare({ do: "start", scene: null })}>{t("offStage.open")}</button>{/if}
      <button title={t("check.openHint")} disabled={!show.fixtures.length} onclick={() => (app.showCheck = true)}>{t("check.open")}</button>
      <button class={{ on: arranging }} aria-pressed={arranging} onclick={() => { settle(); arranging = !arranging; if (arranging) app.editingPreset = null; }}>{arranging ? t("stage.doneArranging") : t("stage.arrange")}</button>
      <!-- Opens with none picked: picking one puts it on its lights, which is for the person to decide. -->
      <button class={{ on: editingPreset }} aria-pressed={editingPreset} title={t("stage.editPresetsHint")} disabled={!editingPreset && !show.presets.length}
        onclick={() => { settle(); arranging = false; app.editingPreset = editingPreset ? null : ""; }}>{editingPreset ? t("stage.donePresets") : t("stage.editPresets")}</button>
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
      {#each show.stage as o (o.id)}
        {const at = $derived(objectAt(o))}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex (a button while arranging) -->
        <div class={["object", { picked: picked === o.id }]} role={arranging ? "button" : "presentation"} tabindex={arranging ? 0 : undefined} aria-pressed={arranging ? picked === o.id : undefined}
          onkeydown={(e) => { if (arranging && e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) { e.preventDefault(); settle(); picked = o.id; app.selected = []; } }} style:left="{at.x * 100}%" style:top="{at.y * 100}%" style:width="{at.width * 100}%" style:height="{at.height * 100}%"
          onpointerdown={(e) => pressObject(e, o.id, "object")}>
          <span>{o.label}</span>
          {#if arranging}<i role="presentation" onpointerdown={(e) => pressObject(e, o.id, "resize")}></i>{/if}
        </div>
      {/each}
      <LightsPicture {places} outline="#5b626c" glow={{ reach: 12, strength: 0.85 }} lights={app.offStage ?? undefined} />
      {#each show.fixtures as f (f.id)}
        {const at = $derived(lightAt(f))}
        {const box = $derived(sizes.get(f.id)!)}
        <button data-light={f.id} class={["light", { selected: app.selected.includes(f.id) }]} aria-pressed={app.selected.includes(f.id)} style:left="{at.x * 100}%" style:top="{at.y * 100}%"
          style:--w="{box.w}px" style:--h="{box.h}px" title={f.description ? t("stage.lightTitleWithDescription", { name: f.name, description: f.description, level: level(f.id) }) : t("stage.lightTitle", { name: f.name, level: level(f.id) })}
          onpointerenter={() => (hovered = f.id)}
          onpointerdown={(e) => pressLight(e, f.id)}
          onclick={(e) => e.detail === 0 && keySelect(e, f.id)}>
          <span class="symbol"></span><span class="caption"><span class="name">{f.name}</span>{#if described && f.description}<small>{f.description}</small>{/if}</span>
        </button>
        <!-- The same light drawn again elsewhere: one light, so selecting any copy selects all of them. -->
        {#each f.copies ?? [] as _, i (i)}
          {const place = $derived(copyAt(f, i))}
          <button class={["light", "copy", { selected: app.selected.includes(f.id) }]} aria-pressed={app.selected.includes(f.id)} style:left="{place.x * 100}%" style:top="{place.y * 100}%"
            style:--w="{box.w}px" style:--h="{box.h}px" title={t("stage.copyTitle", { name: f.name, level: level(f.id) })}
            onpointerenter={() => (hovered = f.id)}
            onpointerdown={(e) => pressLight(e, f.id, i)}
            onclick={(e) => e.detail === 0 && keySelect(e, f.id)}>
            <span class="symbol"></span><span class="caption"><span class="name">{f.name}</span></span>
          </button>
        {/each}
      {/each}
      {#if drag?.kind === "box"}
        <div class="box" style:left={`${Math.min(drag.from.x, drag.to.x) * 100}%`} style:top={`${Math.min(drag.from.y, drag.to.y) * 100}%`}
          style:width={`${Math.abs(drag.to.x - drag.from.x) * 100}%`} style:height={`${Math.abs(drag.to.y - drag.from.y) * 100}%`}></div>
      {/if}
      {#if !show.fixtures.length}<p class="empty">{t("stage.empty")}</p>{/if}
    </div>
    </div>
    {#if editingPreset}<PresetEditor />{:else if adjusting}<Inspector under extra={grouping} />{/if}

    {#if arranging}
      <div class="row">
        {#if object}
          <DraftInput aria-label={t("stage.label")} owner={object.id} value={object.label} save={(id, label) => editObject(id, () => ({ label }))} />
          <label class="row muted">{t("stage.width")} <DraftInput type="number" min="2" max="100" owner={object.id} value={Math.round(object.width * 100)}
            save={(id, text) => editObject(id, (o) => ({ width: within((Number(text) || 10) / 100, 1 - o.x) }))} />%</label>
          <label class="row muted">{t("stage.depth")} <DraftInput type="number" min="2" max="100" owner={object.id} value={Math.round(object.height * 100)}
            save={(id, text) => editObject(id, (o) => ({ height: within((Number(text) || 10) / 100, 1 - o.y) }))} />%</label>
          <button class="delete" onclick={() => app.edit((s) => (s.stage = s.stage.filter((o) => o.id !== picked)))}>{t("stage.delete")}</button>
        {:else}
          {@render grouping()}
          <span class="muted">{t("stage.dragHint")}</span>
          <button onclick={() => addObject(t("stage.platform"), 0.6, 0.35)}>{t("stage.platform")}</button>
          <button onclick={() => addObject(t("stage.screen"), 0.25, 0.05)}>{t("stage.screen")}</button>
          <button onclick={() => addObject(t("stage.pulpit"), 0.06, 0.08)}>{t("stage.pulpit")}</button>
          <button onclick={() => addObject(t("stage.seating"), 0.35, 0.25)}>{t("stage.seating")}</button>
        {/if}
      </div>
    {/if}
  </div>
  <Inspector {arranging} />
</div>

<style>
  .layout { display: grid; grid-template-columns: 1fr 290px; gap: var(--sp-5); min-height: 0; }
  .left { display: flex; flex-direction: column; gap: 10px; min-height: 0; min-width: 0; }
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
  .arranging { background-image: radial-gradient(#33383f 1px, #0000 1.5px); background-size: 5% 5%; border-color: var(--accent); }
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
