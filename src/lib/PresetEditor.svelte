<script lang="ts">
  // Preset edit mode, across the bottom of Stage with the stage plan still in view above. Pick a
  // preset, see it on its lights, and change it with a fader, the colour box and, for moving
  // lights, a joystick. Clicking lights on the plan picks which of them the controls change, and
  // lights that are not in the preset yet can be added. Changes are saved as you go.
  import { untrack } from "svelte";
  import * as api from "./api";
  import type { Channel, Part, Preset, Values } from "./api";
  import { EMITTERS, app, channelsOf, stream } from "./app.svelte";
  import { t, tn, pieces } from "./i18n.svelte";
  import ColorPad from "./ColorPad.svelte";
  import DraftInput from "./DraftInput.svelte";
  import Fader from "./Fader.svelte";
  import Joystick from "./Joystick.svelte";
  import Swatches from "./Swatches.svelte";

  const PART_IDS: Part[] = ["intensity", "color", "position", "other"];
  const COLORS = ["#ffffff", "#ffd6a0", "#ff9329", "#ff0000", "#ff2a7f", "#ff00ff", "#7a00ff", "#0000ff", "#0096ff", "#00ffff", "#00ff00", "#ffff00"];

  let search = $state("");
  const preset = $derived(app.show.presets.find((p) => p.id === app.editingPreset));
  const list = $derived(app.show.presets.filter((p) => p.name.toLowerCase().includes(search.trim().toLowerCase())));
  const usedBy = (presetId: string) => app.show.scenes.filter((s) => s.presets.includes(presetId));

  /** Lights the preset sets, including ones just added or taken out. */
  let members = $state<string[]>([]);
  /** Kinds of channel the preset saves. */
  let parts = $state<Part[]>([]);
  let level = $state(0);
  let color = $state("#ffffff");
  let aimAt = $state({ x: 0.5, y: 0.5 });
  let confirming = $state(false);

  const lights = $derived(app.show.fixtures.filter((f) => members.includes(f.id)));
  /** Lights the controls change: the selected ones that are in the preset. */
  const chosen = $derived(app.selected.filter((id) => members.includes(id)));
  /** Selected lights that are not in the preset. */
  const outside = $derived(app.selected.filter((id) => !members.includes(id) && app.show.fixtures.some((f) => f.id === id)));
  const channels = $derived(app.show.fixtures.filter((f) => chosen.includes(f.id)).flatMap((f) => channelsOf(f.profile)));
  const dimmers = $derived([...new Set(channels.filter((c) => c.role === "dimmer" || c.role === "switch").map((c) => c.name))]);
  const hasColor = $derived(channels.some((c) => EMITTERS.has(c.role)));
  const pan = $derived(channels.find((c) => c.role === "pan" && !c.fineOf));
  const tilt = $derived(channels.find((c) => c.role === "tilt" && !c.fineOf));
  /** Kinds of channel these lights have, which the preset could save. */
  const offered = $derived.by(() => {
    const kinds = new Set(lights.flatMap((f) => channelsOf(f.profile).map((c) => app.partOf(f.id, c.name))));
    return PART_IDS.filter((p) => kinds.has(p));
  });

  // Opening a preset puts it on its lights and selects them, so that the stage shows it.
  let shown = "";
  $effect(() => {
    const p = preset;
    if (!p || p.id === shown) return;
    untrack(() => {
      save();
      shown = p.id;
      members = Object.keys(p.look);
      parts = app.partsOf(p.look);
      confirming = false;
      level = levelOf(p);
      color = app.lights[members[0]]?.color ?? "#ffffff";
      aimAt = { x: 0.5, y: 0.5 };
      putOn(p);
    });
  });
  $effect(() => {
    app.settle = save;
    return () => {
      app.settle = undefined;
      untrack(save);
    };
  });

  /** Brightness the preset sets, or the lights have now when it sets none. */
  function levelOf(p: Preset): number {
    const levels = Object.entries(p.look).flatMap(([fixture, values]) =>
      Object.entries(values).filter(([name]) => app.partOf(fixture, name) === "intensity").map(([, v]) => v / 255),
    );
    if (levels.length) return Math.max(...levels);
    const fixture = Object.keys(p.look)[0];
    return (fixture && app.lights[fixture]?.brightness) || 0;
  }

  async function putOn(p: Preset) {
    app.selected = Object.keys(p.look);
    const aside = app.aside;
    for (const [fixture, values] of Object.entries(p.look)) await app.attempt(() => api.setValues([fixture], values, aside));
  }

  // Saving: a moment after the last change, the preset takes its lights' values again.
  let waiting: { id: string; aside: number; timer: ReturnType<typeof setTimeout> } | undefined;
  function changed() {
    if (!preset) return;
    if (waiting) clearTimeout(waiting.timer);
    waiting = { id: preset.id, aside: app.aside, timer: setTimeout(save, 500) };
  }
  function save() {
    if (!waiting) return;
    clearTimeout(waiting.timer);
    const { id, aside } = waiting;
    const p = app.show.presets.find((x) => x.id === id);
    waiting = undefined;
    if (!p || !parts.length || !members.length) return;
    const recording = { id: p.id, name: p.name, color: p.color, fixtures: $state.snapshot(members), parts: $state.snapshot(parts) };
    return app.load(() => api.recordPreset(recording, aside));
  }

  const send = (key: string, values: Values) => {
    const targets = [...chosen];
    stream(`preset-${key}`, (aside) => api.setValues(targets, values, aside));
  };

  function setLevel(value: number) {
    level = value;
    send("level", Object.fromEntries(dimmers.map((name) => [name, Math.round(value * 255)])));
    if (parts.includes("intensity")) changed();
  }

  function setColor(value: string) {
    color = value;
    const targets = [...chosen];
    stream("preset-color", (aside) => api.setColor(targets, value, aside));
    if (parts.includes("color")) changed();
  }

  function aim(x: number, y: number) {
    aimAt = { x, y };
    const values: Values = {};
    for (const [channel, at] of [[pan, x], [tilt, y]] as [Channel | undefined, number][]) {
      if (!channel) continue;
      const wide = Math.round(at * 65535);
      values[channel.name] = wide >> 8;
      const fine = channels.find((c) => c.fineOf === channel.name);
      if (fine) values[fine.name] = wide & 255;
    }
    send("aim", values);
    if (parts.includes("position")) changed();
  }

  function togglePart(part: Part, on: boolean) {
    parts = on ? [...parts, part] : parts.filter((p) => p !== part);
    changed();
  }

  function toggleLight(id: string) {
    app.selected = app.selected.includes(id) ? app.selected.filter((x) => x !== id) : [...app.selected, id];
  }

  function addSelected() {
    members = [...members, ...outside];
    changed();
  }

  function takeOut() {
    const gone = new Set(chosen);
    members = members.filter((id) => !gone.has(id));
    app.selected = app.selected.filter((id) => !gone.has(id));
    changed();
  }

  function rename(presetId: string, name: string) {
    if (name.trim()) app.edit((s) => (s.presets.find((p) => p.id === presetId)!.name = name.trim()));
  }

  function recolor(value: string) {
    if (preset && value !== preset.color) {
      const presetId = preset.id;
      app.edit((s) => (s.presets.find((p) => p.id === presetId)!.color = value));
    }
  }

  async function remove() {
    if (!preset) return;
    if (!confirming) {
      confirming = true;
      return;
    }
    const gone = preset.id;
    const index = list.findIndex((p) => p.id === gone);
    if (waiting?.id === gone) {
      clearTimeout(waiting.timer);
      waiting = undefined;
    }
    const done = await app.edit((s) => {
      s.presets = s.presets.filter((p) => p.id !== gone);
      for (const scene of s.scenes) scene.presets = scene.presets.filter((x) => x !== gone);
    });
    if (done) {
      const rest = list.filter((p) => p.id !== gone);
      shown = "";
      app.editingPreset = rest[Math.min(index, rest.length - 1)]?.id ?? "";
    }
  }

  function close() {
    save();
    app.editingPreset = null;
  }
</script>

<section class="dock" aria-label={t("presetEditor.ariaLabel")}>
  <aside>
    <b>{t("presetEditor.presets")}</b>
    <input type="search" placeholder={t("presetEditor.find")} aria-label={t("presetEditor.find")} bind:value={search} />
    <div class="list">
      {#each list as p (p.id)}
        {const users = $derived(usedBy(p.id).length)}
        <button type="button" aria-current={p.id === app.editingPreset} class={["item", { on: p.id === app.editingPreset }]} style:--color={p.color} onclick={() => (app.editingPreset = p.id)}>
          <span class="name">{p.name}</span>
          <small class={{ unused: !users }}>{users ? tn("presetEditor.inScenes", users) : t("presetEditor.notUsed")}</small>
        </button>
      {:else}
        <p class="muted small">{app.show.presets.length ? t("presetEditor.noMatch") : t("presetEditor.noPresets")}</p>
      {/each}
    </div>
  </aside>

  <div class="main">
    <div class="row top">
      {#if preset}
        {const users = $derived(usedBy(preset.id).length)}
        <DraftInput class="title" aria-label={t("presetEditor.nameLabel")} owner={preset.id} value={preset.name} save={rename} />
        <button type="button" class={["delete", { confirming }]} onclick={remove}>
          {confirming ? (users ? tn("presetEditor.deleteAndRemove", users) : t("presetEditor.yesDelete")) : t("presetEditor.delete")}
        </button>
      {:else}
        <span class="grow muted">{t("presetEditor.pick")}</span>
      {/if}
      <button type="button" class="primary" onclick={close}>{t("presetEditor.done")}</button>
    </div>

    {#if preset}
      {const users = $derived(usedBy(preset.id))}
      <p class="edit-context">{tn("presetEditor.context", users.length, { name: preset.name })}</p>
      {#if confirming}
        <p class="warn small">{users.length ? t("presetEditor.partOf", { scenes: users.map((s) => s.name).join(", ") }) : t("presetEditor.noScene")} {t("presetEditor.undoBack")} <button type="button" class="quiet" onclick={() => (confirming = false)}>{t("presetEditor.keepIt")}</button></p>
      {/if}
      <div class="row setup">
        <span class="muted small">{t("presetEditor.saves")}</span>
        {#each offered as part (part)}
          <label class="row tick"><input type="checkbox" checked={parts.includes(part)} disabled={parts.length === 1 && parts.includes(part)}
            onchange={(e) => togglePart(part, e.currentTarget.checked)} /> {t(`parts.${part}`)}</label>
        {/each}
        <span class="grow"></span>
        <span class="swatches-small" title={t("presetEditor.colorOnScreen")}><Swatches bind:color={() => preset.color, recolor} /></span>
      </div>
      <div class="row lights">
        <span class="muted small">{t("presetEditor.lights")}</span>
        {#each lights as f (f.id)}
          <button type="button" aria-pressed={app.selected.includes(f.id)} class={["light", { on: app.selected.includes(f.id) }]} title={f.description || f.name} onclick={() => toggleLight(f.id)}>{f.name}</button>
        {/each}
        {#if outside.length}<button type="button" class="add" onclick={addSelected}>{t("presetEditor.addSelected", { count: outside.length })}</button>{/if}
        {#if chosen.length && chosen.length < members.length}<button type="button" class="quiet" onclick={takeOut}>{t("presetEditor.takeOut", { count: chosen.length })}</button>{/if}
      </div>

      <div class="controls">
        {#if !chosen.length}
          <p class="muted hint">{t("presetEditor.hint")}</p>
        {:else}
          {#if dimmers.length}
            <div class="control">
              <span>{#each pieces("presetEditor.brightness") as p}{#if p.slot === "value"}<b>{Math.round(level * 100)}%</b>{:else}{p.text}{/if}{/each}</span>
              <div class="fader-row">
                <Fader value={level} label={t("parts.intensity")} onchange={setLevel} />
                <div class="levels">
                  <button type="button" onclick={() => setLevel(1)}>{t("presetEditor.full")}</button>
                  <button type="button" onclick={() => setLevel(0.5)}>{t("presetEditor.half")}</button>
                  <button type="button" onclick={() => setLevel(0)}>{t("presetEditor.off")}</button>
                </div>
              </div>
              {#if !parts.includes("intensity")}<small class="muted">{t("presetEditor.onlyToSee", { part: t("parts.intensity") })}</small>{/if}
            </div>
          {/if}
          {#if hasColor}
            <div class="control wide">
              <span>{t("parts.color")}</span>
              <ColorPad {color} onpick={setColor} />
              <div class="swatches">
                {#each COLORS as c (c)}<button type="button" style:background={c} aria-label={t("presetEditor.colorName", { color: c })} onclick={() => setColor(c)}></button>{/each}
              </div>
              {#if !parts.includes("color")}<small class="muted">{t("presetEditor.notSaved", { part: t("parts.color") })}</small>{/if}
            </div>
          {/if}
          {#if pan || tilt}
            <div class="control stick">
              <span>{t("parts.position")}</span>
              <Joystick x={aimAt.x} y={aimAt.y} onmove={aim} />
              {#if !parts.includes("position")}<small class="muted">{t("presetEditor.notSaved", { part: t("parts.position") })}</small>{/if}
            </div>
          {/if}
        {/if}
      </div>
    {/if}
  </div>
</section>

<style>
  .dock { flex: 0 0 auto; height: 46%; min-height: 340px; display: grid; grid-template-columns: 200px 1fr; gap: 14px; padding: 12px; border: 1px solid var(--accent); border-radius: 9px; background: var(--panel); min-width: 0; }
  aside { display: grid; grid-template-rows: auto auto 1fr; gap: 6px; min-height: 0; }
  .list { display: flex; flex-direction: column; gap: 2px; overflow-y: auto; min-height: 0; }
  .item { flex: none; display: flex; flex-direction: column; align-items: flex-start; gap: 1px; text-align: left; padding: 5px 8px 5px 10px; border: 0; border-left: 4px solid var(--color); border-radius: 5px; background: none; }
  .item.on { background: var(--raised); }
  .item .name { font-size: 12.5px; overflow-wrap: anywhere; }
  .item small { font-size: 11px; color: var(--muted); }
  .item small.unused { color: #e5a14d; }
  .main { display: flex; flex-direction: column; gap: 8px; min-width: 0; min-height: 0; overflow-y: auto; }
  .top { flex-wrap: nowrap; }
  .main :global(.title) { flex: 1; font-size: 16px; font-weight: 600; }
  button.delete.confirming, button.delete.confirming:hover:not(:disabled) { background: var(--bad); border-color: var(--bad); color: #1b0b0a; }
  .warn { margin: 0; color: #e5a14d; }
  .edit-context { margin: 0; color: var(--accent); font-size: 13px; }
  .setup { gap: 10px; }
  .tick { gap: 5px; font-size: 13px; }
  .tick input { min-height: 0; accent-color: var(--accent); }
  .swatches-small :global(.row) { gap: 4px; flex-wrap: nowrap; }
  .swatches-small :global(button) { width: 16px; min-height: 16px; }
  .lights { gap: 4px; max-height: 62px; overflow-y: auto; }
  .light { min-height: 24px; padding: 1px 8px; font-size: 12px; opacity: 0.65; }
  .light.on { opacity: 1; border-color: var(--accent); color: var(--accent); }
  .add { min-height: 24px; padding: 1px 8px; font-size: 12px; border-color: var(--accent); }
  .controls { flex: 1 0 auto; display: flex; gap: 18px; align-items: stretch; min-height: 170px; padding: 8px 12px; border: 1px solid var(--line); border-radius: 9px; background: #15171a; }
  .control { display: grid; grid-template-rows: auto 1fr auto; gap: 6px; min-width: 0; }
  .control > span { color: var(--muted); font-size: 12px; }
  .control b { color: var(--text); }
  .control.wide { flex: 1; min-width: 220px; grid-template-rows: auto auto auto auto; align-content: start; }
  .control.stick { width: 170px; grid-template-rows: auto auto auto; align-content: start; }
  .control small { max-width: 200px; font-size: 11px; }
  .fader-row { display: flex; gap: 8px; min-height: 140px; }
  .control.wide :global(.pad) { height: 96px; }
  .levels { display: grid; align-content: space-between; }
  .levels button { min-height: 28px; padding: 2px 10px; }
  .swatches { display: grid; grid-template-columns: repeat(12, 1fr); gap: 4px; }
  .swatches button { min-height: 20px; padding: 0; border-color: #0006; }
  .hint { margin: auto; text-align: center; max-width: 380px; }
</style>
