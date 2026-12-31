<script lang="ts">
  import type { Snippet } from "svelte";
  import { features } from "./features.svelte";
  import HiddenHere from "./HiddenHere.svelte";
  import PresetList from "./PresetList.svelte";
  import * as api from "./api";
  import { DESCRIPTION_LENGTH } from "./api";
  import type { Channel, Preset, Shape, Values } from "./api";
  import { EMITTERS, app, channelsOf, numberOf, percent, stream } from "./app.svelte";
  import ColorPad from "./ColorPad.svelte";
  import DraftInput from "./DraftInput.svelte";
  import LightShape, { SHAPE_NAMES, TURNS } from "./LightShape.svelte";
  import PresetDialog from "./PresetDialog.svelte";
  import SceneDialog from "./SceneDialog.svelte";
  import IntoScenesDialog from "./IntoScenesDialog.svelte";
  import Modal from "./Modal.svelte";
  import { t, tn, message } from "./i18n.svelte";
  import { beside, moved, MOST_PLACES } from "./again";
  import { looksOf, spaceOf } from "./LightsPicture.svelte";

  /** `under`: the controls for the selected lights, in the space under the plan where presets are edited too. Else the
   *  column beside it: the presets and the scene buttons, and the lights' controls only while arranging. */
  let { under = false, arranging = false, extra, drawings }: {
    under?: boolean; arranging?: boolean; extra?: Snippet;
    /** While arranging: the drawings picked on the plan, which are drawn again or taken away together. `full`: too many of one light. */
    drawings?: { count: number; removable: number; full: boolean; again: () => void; remove: () => void;
      /** Undefined when they are in the middle already. */ mirror?: () => void; centre: (down: boolean) => void };
  } = $props();
  /** The controls open where the plan was: the second click of a double click on a light must not land on one of them. */
  let settled = $state(false);
  $effect(() => {
    const timer = setTimeout(() => (settled = true), 450);
    return () => clearTimeout(timer);
  });
  let setting = $state(localStorage.getItem("stage.setup") === "open");
  $effect(() => localStorage.setItem("stage.setup", setting ? "open" : "closed"));

  const COLORS = ["#ffffff", "#ffd6a0", "#ff9329", "#ff0000", "#ff2a7f", "#ff00ff", "#7a00ff", "#0000ff", "#0096ff", "#00ffff", "#00ff00", "#ffff00"];

  let recording = $state(false);
  let saving = $state(false);
  /** The window that puts these lights into several scenes. */
  let spreading = $state(false);
  let showAll = $state(false);
  let updating = $state<{ id: string; existing: string[]; added: string[]; lights: string[] }>();
  let updateBusy = $state(false);
  let updateError = $state("");
  let updateMessage = $state("");
  const updateScene = $derived(app.show.scenes.find((s) => s.id === updating?.id));
  const lightName = (id: string) => app.show.fixtures.find((f) => f.id === id)?.name ?? id;

  const fixtures = $derived(app.show.fixtures.filter((f) => app.selected.includes(f.id)));
  const ids = $derived(fixtures.map((f) => f.id));
  const view = $derived(app.lights[ids[0]]);
  /** Channels every selected fixture has, by name. */
  const channels = $derived.by(() => {
    const lists = fixtures.map((f) => channelsOf(f.profile));
    return (lists[0] ?? []).filter((c) => lists.every((l) => l.some((o) => o.name === c.name && o.role === c.role)));
  });
  const dimmers = $derived([...new Set(fixtures.flatMap((f) => channelsOf(f.profile)).filter((c) => c.role === "dimmer" || c.role === "switch").map((c) => c.name))]);
  const hasColor = $derived(fixtures.some((f) => channelsOf(f.profile).filter((c) => EMITTERS.has(c.role)).length > 1));
  const pan = $derived(channels.find((c) => c.role === "pan" && !c.fineOf));
  const tilt = $derived(channels.find((c) => c.role === "tilt" && !c.fineOf));
  const dimmerOfFirst = $derived(fixtures[0] && channelsOf(fixtures[0].profile).find((c) => c.role === "dimmer" || c.role === "switch")?.name);
  const intensity = $derived((dimmerOfFirst ? (view?.values[dimmerOfFirst] ?? 0) : 0) / 255);


  const set = (values: Values) => {
    const targets = [...ids];
    stream(Object.keys(values).join(), (aside) => api.setValues(targets, values, aside));
  };
  const setIntensity = (level: number) => set(Object.fromEntries(dimmers.map((name) => [name, Math.round(level * 255)])));
  const setColor = (color: string) => {
    const targets = [...ids];
    stream("color", (aside) => api.setColor(targets, color, aside));
    // A light whose brightness is at 0 (often a bar with no dimmer of its own, left off by a scene) would take the colour
    // and still look off: bring it up to full, so the colour picked is the colour seen. Lights already on keep theirs.
    const dark = targets.filter((id) => {
      const f = app.show.fixtures.find((x) => x.id === id);
      const own = f && channelsOf(f.profile).filter((c) => c.role === "dimmer").map((c) => c.name);
      return own?.length && own.every((name) => (app.lights[id]?.values[name] ?? 0) === 0);
    });
    if (dark.length && dimmers.length) {
      const full = Object.fromEntries(dimmers.map((name) => [name, 255]));
      stream("color-up", (aside) => api.setValues(dark, full, aside));
    }
  };

  function aim(e: PointerEvent) {
    const pad = e.currentTarget as HTMLElement;
    if (e.type === "pointerdown") pad.setPointerCapture(e.pointerId);
    else if (!pad.hasPointerCapture(e.pointerId)) return;
    const box = pad.getBoundingClientRect();
    const at = (v: number) => Math.min(1, Math.max(0, v)) * 65535;
    const x = at((e.clientX - box.left) / box.width);
    const y = at((e.clientY - box.top) / box.height);
    const values: Values = {};
    for (const [channel, value] of [[pan, x], [tilt, y]] as const) {
      if (!channel) continue;
      values[channel.name] = value >> 8;
      const fine = channels.find((c) => c.fineOf === channel.name);
      if (fine) values[fine.name] = value & 255;
    }
    set(values);
  }

  function update(select: HTMLSelectElement) {
    const scene = app.show.scenes.find((s) => s.id === select.value);
    select.value = "";
    if (!scene) return;
    // Keeps the lights it had, and adds the selected ones. A scene that has none yet gets them all.
    const lights = new Set([...app.lightsOf(scene), ...app.selected]);
    if (!lights.size) app.show.fixtures.forEach((f) => lights.add(f.id));
    const existing = app.lightsOf(scene);
    updating = { id: scene.id, existing, added: [...lights].filter((id) => !existing.includes(id)), lights: [...lights] };
    updateError = "";
    updateMessage = "";
  }

  async function confirmUpdate() {
    if (!updating || !updateScene || updateBusy) return;
    const { id, name, color, fade, fadeOut, solo } = updateScene;
    const targets = [...updating.lights];
    updateBusy = true;
    updateError = "";
    try {
      if (await app.load(() => api.recordScene({ id, name, color, fade, fadeOut, solo, fixtures: targets }, app.aside))) {
        updating = undefined;
        updateMessage = t("inspector.updated", { name });
      } else updateError = message(app.problem) || t("inspector.updateFailed");
    } catch (error) {
      updateError = message(String(error));
    } finally {
      updateBusy = false;
    }
  }

  const SHAPES = Object.keys(SHAPE_NAMES) as Shape[];
  /** The shape all selected lights share, if they do. */
  const shape = $derived(fixtures.every((f) => f.shape === fixtures[0]?.shape) ? fixtures[0]?.shape : undefined);
  const upright = $derived(fixtures.length > 0 && fixtures.every((f) => f.upright));

  const broken = $derived(fixtures.length > 0 && fixtures.every((f) => f.outOfOrder));
  function mark(outOfOrder: boolean) {
    const targets = new Set(ids);
    app.edit((s) => s.fixtures.filter((f) => targets.has(f.id)).forEach((f) => (f.outOfOrder = outOfOrder)));
  }

  /** Lights that can be dimmed, and the limit they share. */
  const dimmable = $derived(fixtures.filter((f) => channelsOf(f.profile).some((c) => c.role === "dimmer")));
  const limit = $derived(dimmable.length ? Math.max(...dimmable.map((f) => f.limit ?? 100)) : 100);
  const limits = $derived([...new Set([100, 90, 80, 70, 60, 50, 40, 30, 20, 10, limit])].sort((a, b) => b - a));
  function setLimit(value: number) {
    const targets = new Set(dimmable.map((f) => f.id));
    app.edit((s) => s.fixtures.filter((f) => targets.has(f.id)).forEach((f) => (f.limit = value)));
  }

  /** Across and down of the selected lights drawn as dots, when they all match. */
  const grid = $derived(fixtures[0]?.dots ?? { across: 4, down: 2 });
  function regrid(part: { across?: number; down?: number }) {
    const targets = new Set(ids);
    const clamp = (n: number | undefined) => (n === undefined || !Number.isFinite(n) ? undefined : Math.min(16, Math.max(1, Math.round(n))));
    app.edit((s) => s.fixtures.filter((f) => targets.has(f.id)).forEach((f) => {
      const now = f.dots ?? { across: 4, down: 2 };
      f.dots = { across: clamp(part.across) ?? now.across, down: clamp(part.down) ?? now.down };
    }));
  }

  /** Copies on the plan: the same light drawn in more places (still one light). */
  const copyCount = $derived(fixtures.length === 1 ? (fixtures[0].copies?.length ?? 0) : 0);
  function addCopy() {
    const targets = new Set(ids);
    app.editSeen((s) => s.fixtures.filter((f) => targets.has(f.id)).forEach((f) => {
      const copies = f.copies ?? [];
      if (copies.length + 1 >= MOST_PLACES) return;
      // Beside the last one drawn, staying on the plan, which is about 900 by 600.
      const space = spaceOf(looksOf(f));
      const room = { x: space.w / 900 + 0.01, y: space.h / 600 + 0.05 };
      // With what the other view knows of it (views.ts): as far back, or as high.
      const { x, y, high, depth } = f as typeof f & { depth?: number };
      const from = copies.at(-1) ?? { x, y, high, ...(depth === undefined ? {} : { depth }) };
      f.copies = [...copies, { ...from, ...moved(from, beside([from], s.fixtures.flatMap((f) => [f, ...(f.copies ?? [])]), room)) }];
    }));
  }
  function removeCopy() {
    const targets = new Set(ids);
    app.edit((s) => s.fixtures.filter((f) => targets.has(f.id)).forEach((f) => (f.copies = (f.copies ?? []).slice(0, -1))));
  }

  function reshape(change: { shape?: Shape; upright?: boolean }) {
    const targets = new Set(ids);
    app.edit((s) => s.fixtures.filter((f) => targets.has(f.id)).forEach((f) => Object.assign(f, change)));
  }

  function describe(id: string, text: string) {
    const description = text.trim();
    app.edit((s) => {
      const f = s.fixtures.find((x) => x.id === id);
      if (f) f.description = description;
    });
  }

  /** Puts a preset on its lights, and selects them to adjust. */
  async function use(preset: Preset) {
    app.selected = Object.keys(preset.look);
    const aside = app.aside;
    for (const [id, values] of Object.entries(preset.look)) await app.attempt(() => api.setValues([id], values, aside));
  }

</script>

{#snippet names()}
  <h2>{fixtures.length === 1 ? fixtures[0].name : tn("inspector.lights", fixtures.length)}</h2>
  {#if fixtures.length === 1}
    <DraftInput class="describe" aria-label={t("inspector.descriptionOf", { name: fixtures[0].name })} maxlength={DESCRIPTION_LENGTH} placeholder={t("inspector.descriptionHint")}
      owner={fixtures[0].id} value={fixtures[0].description} save={describe} />
  {/if}
  <p class="muted small">{[...new Set(fixtures.map((f) => app.profile(f.profile)?.name))].join(", ")}</p>
{/snippet}

{#snippet setup()}
      <div class="shapes" role="group" aria-label={t("inspector.shape")}>
        {#each SHAPES as s (s)}
          <button class={["quiet", { on: shape === s }]} aria-pressed={shape === s} title={t("inspector.drawAs", { shape: SHAPE_NAMES[s].toLowerCase() })} onclick={() => reshape({ shape: s })}>
            <span class="icon"><LightShape shape={s} /></span>{SHAPE_NAMES[s]}
          </button>
        {/each}
      </div>
      {#if shape === "dots"}
        <div class="row small muted grid-size">
          <label>{t("inspector.across")} <input type="number" min="1" max="16" value={grid.across} onchange={(e) => regrid({ across: e.currentTarget.valueAsNumber })} /></label>
          <label>{t("inspector.down")} <input type="number" min="1" max="16" value={grid.down} onchange={(e) => regrid({ down: e.currentTarget.valueAsNumber })} /></label>
          <span>{t("inspector.areaHint")}</span>
        </div>
      {/if}
      <div class="row small muted copies">
        {#if drawings}
          <button class="quiet" title="⌘D" disabled={drawings.full} onclick={drawings.again}>{drawings.count > 1 ? t("inspector.drawSetAgain", { count: drawings.count }) : t("inspector.drawAgain")}</button>
          {#if drawings.removable}<button class="quiet" onclick={drawings.remove}>{drawings.removable > 1 ? t("inspector.removeSet", { count: drawings.removable }) : t("inspector.removeCopy")}</button>{/if}
          <button class="quiet" onclick={() => drawings.centre(false)}>{t("stage.centre")}</button>
          <button class="quiet" onclick={() => drawings.centre(true)}>{t("stage.centreDown")}</button>
          {#if drawings.mirror}<button class="quiet" title={t("stage.mirrorHint")} disabled={drawings.full} onclick={drawings.mirror}>{t("stage.mirror")}</button>{/if}
          <span>{drawings.full ? t("inspector.drawLimit", { count: MOST_PLACES }) : drawings.count > 1 ? t("inspector.drawSetHint") : copyCount ? t("inspector.drawnIn", { count: copyCount + 1 }) : t("inspector.drawSame")}</span>
        {:else}
        <button class="quiet" onclick={addCopy}>{t("inspector.drawAgain")}</button>
        {#if fixtures.some((f) => f.copies?.length)}<button class="quiet" onclick={removeCopy}>{t("inspector.removeCopy")}</button>{/if}
        <span>{fixtures.length === 1 ? (copyCount ? t("inspector.drawnIn", { count: copyCount + 1 }) : t("inspector.drawSame")) : t("inspector.addsCopy")}</span>
        {/if}
      </div>
      {#if fixtures.some((f) => TURNS.includes(f.shape))}
        <label class="row small muted upright"><input type="checkbox" checked={upright} onchange={(e) => reshape({ upright: e.currentTarget.checked })} /> {t("inspector.standing")}</label>
      {/if}
      <label class="row small muted upright"><input type="checkbox" checked={broken} onchange={(e) => mark(e.currentTarget.checked)} /> {t("inspector.outOfOrder")}</label>
      {#if fixtures.some((f) => f.outOfOrder)}<p class="small broken" role="status">{t("inspector.outOfOrderHint")}</p>{/if}
      {#if dimmable.length}
        <label class="row small muted upright" title={t("inspector.limitHint")}>{t("inspector.limit")}
          <select class="limit" value={limit} onchange={(e) => setLimit(Number(e.currentTarget.value))}>
            {#each limits as l (l)}<option value={l}>{l}%</option>{/each}
          </select></label>
        {#if limit < 100}<p class="small broken" role="status">{t("inspector.limitHint")}</p>{/if}
      {/if}
{/snippet}

{#snippet brightness()}
      {#if dimmers.length}
        <div class="block">
          <label class="line">{t("inspector.brightness")} <b>{percent(intensity)}</b>
            <input class="big" type="range" min="0" max="1" step="0.001" value={intensity} style:--fill={percent(intensity)} oninput={(e) => setIntensity(numberOf(e) ?? 0)} />
          </label>
          <div class="three">
            <button onclick={() => setIntensity(0)}>{t("inspector.off")}</button><button onclick={() => setIntensity(0.5)}>50%</button><button onclick={() => setIntensity(1)}>{t("inspector.full")}</button>
          </div>
        </div>
      {/if}
{/snippet}
{#snippet colour()}
      {#if hasColor}
        <div class="block">
          <span>{t("inspector.colour")}</span>
          <ColorPad color={view?.color ?? "#ffffff"} onpick={setColor} />
          <div class="swatches">
            {#each COLORS as c (c)}<button style:background={c} aria-label={t("inspector.colourOf", { color: c })} onclick={() => setColor(c)}></button>{/each}
          </div>
        </div>
      {/if}
{/snippet}
{#snippet position()}
      {#if pan || tilt}
        <div class="block">
          <span>{t("inspector.position")}</span>
          <div class="aim" role="application" aria-label={t("inspector.panTilt")} onpointerdown={aim} onpointermove={aim}>
            <i style:left={percent((view?.values[pan?.name ?? ""] ?? 128) / 255)} style:top={percent((view?.values[tilt?.name ?? ""] ?? 128) / 255)}></i>
          </div>
        </div>
      {/if}
{/snippet}
{#snippet every()}
      <div class="block">
        <button class="quiet left" aria-expanded={showAll} onclick={() => (showAll = !showAll)}>{showAll ? "▾" : "▸"} {t("inspector.allChannels")}</button>
        {#if showAll}
          {#each channels as c (c.name)}
            {const value = $derived(view?.values[c.name] ?? 0)}
            <label class="line">{c.name} <b>{value}</b>
              <input type="range" min="0" max="255" {value} style:--fill={percent(value / 255)} oninput={(e) => set({ [c.name]: numberOf(e) ?? 0 })} />
            </label>
          {:else}
            <p class="muted">{t("inspector.noCommon")}</p>
          {/each}
        {/if}
      </div>
{/snippet}

{#if under}
  <section class={["dock", { settled }]} aria-label={t("inspector.adjust")}>
    <div class="row heading">{@render names()}
      <span class="grow"></span>
      {@render extra?.()}
      <button class="quiet" aria-expanded={setting} onclick={() => (setting = !setting)}>{setting ? "▾" : "▸"} {t("inspector.setup")}</button>
      <button onclick={() => (app.selected = [])}>{t("inspector.done")}</button>
    </div>
    <p class="muted small">{app.offStage ? t("offStage.inspector") : t("inspector.live")}</p>
    <div class="columns">
      <div class="column">{@render brightness()}{@render every()}</div>
      {#if hasColor}<div class="column">{@render colour()}</div>{/if}
      {#if pan || tilt}<div class="column">{@render position()}</div>{/if}
      {#if setting}<div class="column">{@render setup()}</div>{/if}
    </div>
  </section>
{:else}
<section class="panel scroll">
  {#if arranging && app.editingPreset === null && fixtures.length}
    <div>
      {@render names()}
      {@render setup()}
    </div>
    <p class="muted small">{app.offStage ? t("offStage.inspector") : t("inspector.live")}</p>
    {@render brightness()}
    {@render colour()}
    {@render position()}
    {@render every()}
  {:else if extra}
    {@render extra()}
  {:else}
    <!-- Always the same words, so that the presets below stay where they are whatever is selected. -->
    <p class="muted small">{app.editingPreset !== null ? t("inspector.presetMode") : t("inspector.empty")}</p>
  {/if}
  {#if !features.on("presets")}<div class="block"><HiddenHere which="presets" /></div>{:else}
  <div class="block presets">
    <div class="row"><h3 class="grow">{t("inspector.presets")}</h3>
      {#if app.show.presets.length}<button class={["quiet", { on: app.editingPreset !== null }]} onclick={() => (app.editingPreset = app.editingPreset ?? app.show.presets[0].id)}>{t("inspector.edit")}</button>{/if}
      <button class="quiet" disabled={!app.show.fixtures.length} onclick={() => (saving = true)}>{t("inspector.savePreset")}</button></div>
    {#if app.show.presets.length}
      <PresetList onuse={use} />
    {:else}
      <img class="empty-art" src="/art/empty-presets.png" alt="" width="150" height="100" />
      <p class="muted small">{t("inspector.presetHelp")}</p>
    {/if}
  </div>
  {/if}
  <div class="block record">
    {#if updateMessage}<p class="small" role="status">{updateMessage}</p>{/if}
    <button class="primary" disabled={!app.show.fixtures.length} onclick={() => (recording = true)}>{t("inspector.recordScene")}</button>
    {#if app.show.scenes.length}
      <select aria-label={t("inspector.updateScene")} value="" onchange={(e) => update(e.currentTarget)}>
        <option value="" disabled>{t("inspector.updateSceneMenu")}</option>
        {#each app.show.scenes as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
      </select>
      <button title={t("into.openHint")} disabled={!fixtures.length || app.editingPreset !== null} onclick={() => ((updateMessage = ""), (spreading = true))}>{t("into.open")}</button>
    {/if}
  </div>
</section>
{/if}

{#if recording}<SceneDialog onclose={() => (recording = false)} />{/if}
{#if spreading}<IntoScenesDialog onclose={() => (spreading = false)} ondone={(count) => (updateMessage = tn("into.done", count))} />{/if}
{#if saving}<PresetDialog onclose={() => (saving = false)} />{/if}
{#if updating}
  <Modal title={t("inspector.updateScene")} submit={updateBusy ? t("inspector.updating") : t("inspector.updateScene")} disabled={updateBusy || !updateScene} busy={updateBusy}
    onclose={() => { if (!updateBusy) updating = undefined; }} onsubmit={confirmUpdate}>
    <p>{t("inspector.updateQuestion", { name: updateScene?.name ?? t("inspector.unavailable") })}</p>
    <p>{tn("inspector.captures", updating.lights.length, { existing: updating.existing.length, added: updating.added.length })}</p>
    <details><summary>{t("inspector.lightsToCapture")}</summary>
      <p>{t("inspector.alreadyIn", { names: updating.existing.map(lightName).join(", ") || t("inspector.none") })}</p>
      <p>{t("inspector.newlyIncluded", { names: updating.added.map(lightName).join(", ") || t("inspector.none") })}</p>
    </details>
    {#if !updating.existing.length}<p class="muted small">{t("inspector.emptyScene")}</p>{/if}
    {#if updateError}<p role="alert">{updateError}</p>{/if}
  </Modal>
{/if}

<style>
  .dock { flex: 0 0 auto; max-height: 50%; gap: 8px; padding: 12px; border: 1px solid var(--accent); border-radius: 9px; background: var(--panel); overflow-y: auto; min-width: 0; }
  .dock:not(.settled) { pointer-events: none; }
  .heading { flex-wrap: wrap; gap: 6px 10px; }
  .heading h2, .heading p, .dock > p { margin: 0; }
  .heading :global(.describe) { width: 240px; margin: 0; }
  .columns { display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: 16px; align-items: start; }
  .column { display: grid; gap: 10px; min-width: 0; }
  .limit { width: auto; min-height: 0; padding: 3px 26px 3px 8px; }
  section { display: flex; flex-direction: column; gap: 16px; }
  .block { display: grid; gap: 8px; }
  .line { display: grid; grid-template-columns: 1fr auto; align-items: center; color: var(--muted); }
  .line b { color: var(--text); font-variant-numeric: tabular-nums; }
  .line input { grid-column: 1 / -1; }
  .three { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; }
  .swatches { display: grid; grid-template-columns: repeat(6, 1fr); gap: 6px; }
  .swatches button { min-height: 26px; padding: 0; border-color: #0006; }
  .aim { position: relative; height: 150px; border: 1px solid var(--line); border-radius: 7px; background: linear-gradient(var(--line), var(--line)) 50% 0 / 1px 100% no-repeat, linear-gradient(var(--line), var(--line)) 0 50% / 100% 1px no-repeat, #17191c; touch-action: none; overflow: hidden; }
  .aim i { position: absolute; width: 16px; height: 16px; margin: -8px; border-radius: 50%; background: var(--accent); pointer-events: none; }
  section :global(.describe) { width: 100%; margin: 4px 0 2px; }
  .shapes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 3px; margin-top: 6px; }
  .shapes button { display: grid; justify-items: center; gap: 3px; padding: 5px 2px 4px; font-size: 11px; border: 1px solid transparent; }
  .shapes button.on { color: var(--accent); background: var(--raised); border-color: var(--accent); }
  /* The plan's symbols, drawn small in the button's text colour. */
  .icon { display: grid; place-items: center; height: 22px; }
  .icon :global(svg) { height: auto; max-width: 40px; max-height: 22px; }
  .icon :global(.housing) { fill: none; stroke: currentColor; stroke-width: 2; }
  .icon :global(.lens) { fill: currentColor; opacity: 0.55; }
  .upright { margin-top: 4px; gap: 6px; }
  .broken { margin: 4px 0 0; color: #ffb84d; }
  .upright input { min-height: 0; accent-color: var(--accent); }
  h3 { margin: 0; font-size: 13px; color: var(--muted); font-weight: 600; }
  .left { justify-self: start; padding-left: 0; }
  .record { margin: auto -14px -14px; padding: 12px 14px 14px; position: sticky; bottom: -14px; background: var(--panel); }
  .record .primary { min-height: 40px; }
  .empty-art { display: block; margin: 4px auto 6px; }
  .grid-size { flex-wrap: wrap; gap: 8px; margin-top: 6px; }
  .grid-size input { width: 52px; }
  .grid-size span { flex-basis: 100%; }
  .copies { flex-wrap: wrap; gap: 6px; margin-top: 6px; }
  .copies span { flex-basis: 100%; }
</style>
